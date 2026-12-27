//! Pure deterministic authoritative rules. No filesystem, clock, network, UI or AI.
mod deck;
mod expansion;
#[cfg(test)]
mod expansion_tests;
#[cfg(test)]
mod mechanism_regression_tests;
mod paladin;
mod priest;
mod rogue;
#[cfg(test)]
mod rogue_tests;
mod shaman;
#[cfg(test)]
mod shaman_tests;
mod warlock;
mod workshop;
#[cfg(test)]
mod workshop_tests;
use priest::{priest_add_health_raw, priest_operation, PRIEST_MAX_HEALTH};
#[cfg(test)]
mod paladin_tests;
#[cfg(test)]
mod priest_tests;
mod replay_cursor;
mod rng;
pub use deck::{deck_rules, generated_hand_choices, generated_hand_choices_for_view, inspect_deck};
use game_model::*;
pub use replay_cursor::ReplayCursor;
#[cfg(test)]
mod antonidas_tests;
#[cfg(test)]
mod battle_log_tests;
#[cfg(test)]
mod choice_tests;
#[cfg(test)]
mod classic_v33_hunter_tests;
#[cfg(test)]
mod classic_v34_hunter_tests;
#[cfg(test)]
mod classic_v35_hunter_tests;
#[cfg(test)]
mod classic_v36_hunter_tests;
#[cfg(test)]
mod classic_v37_hunter_tests;
#[cfg(test)]
mod classic_v38_hunter_tests;
#[cfg(test)]
mod classic_v39_tracking_tests;
#[cfg(test)]
mod classic_v40_hunter_tests;
#[cfg(test)]
mod classic_v41_hunter_tests;
#[cfg(test)]
mod classic_v42_hunter_tests;
#[cfg(test)]
mod classic_v43_hunter_tests;
#[cfg(test)]
mod classic_v93_tests;
#[cfg(test)]
mod classic_v94_interactions_tests;
#[cfg(test)]
mod classic_v94_tests;
#[cfg(test)]
mod classic_v95_tests;
#[cfg(test)]
mod claw_war_tests;
#[cfg(test)]
mod commanding_tests;
#[cfg(test)]
mod generated_source_query_tests;
mod hypothesis;
#[cfg(test)]
mod power_mark_lore_tests;
#[cfg(test)]
mod savagery_tests;
#[cfg(test)]
mod secret_rules_tests;
#[cfg(test)]
mod starfall_keeper_tests;
#[cfg(test)]
mod swipe_tests;
pub use hypothesis::{ancestral_spirit_source_is_reachable, HiddenHypothesis};
use rng::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

pub const RULESET: &str = "classic-slice-rules-v1";
#[cfg(test)]
mod secret_foundation_tests {
    use super::*;
    #[test]
    fn existing_rules_reject_secret_metadata_until_zone_and_trigger_semantics_exist() {
        let base = game_content::tgt_antonidas().unwrap();
        assert!(semantics_for(&base).is_some());
        let mut manifest = base.manifest().clone();
        let mut cards = base.cards().clone();
        let mut secret = cards[&CardId::from("CS2_029")].clone();
        secret.id = "TEST_SECRET_SCHEMA".into();
        secret.effects.clear();
        secret.targeting = None;
        secret.secret = Some(SecretEffect::HeroAttackedArmor { amount: 8 });
        manifest.card_ids.push(secret.id.clone());
        cards.insert(secret.id.clone(), secret);
        let unsupported = ContentCatalog::checked_parts(manifest, cards, "test".into()).unwrap();
        assert!(semantics_for(&unsupported).is_none());
    }
    #[test]
    fn private_secret_zone_and_play_event_hide_identity_from_the_other_player() {
        // Isolate projection ahead of enabling a playable secret profile.
        // This injected synthetic catalog cannot be opened through Game::new.
        let base = Arc::new(game_content::tgt_antonidas().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|class| game_content::fixed_deck_for(&base.identity().release_id, class).unwrap());
        let mut g = Game::new(
            base.clone(),
            GameConfig {
                seed: 1,
                classes,
                decks,
            },
        )
        .unwrap();
        super::tests::begin(&mut g);
        super::tests::set_active(&mut g, PlayerId::One);
        assert!(!serde_json::to_string(&g.observe(PlayerId::One))
            .unwrap()
            .contains("\"secrets\""));
        let mut manifest = base.manifest().clone();
        let mut cards = base.cards().clone();
        for id in ["TEST_SECRET_A", "TEST_SECRET_B"] {
            let mut secret = cards[&CardId::from("CS2_029")].clone();
            secret.id = id.into();
            secret.effects.clear();
            secret.targeting = None;
            secret.secret = Some(SecretEffect::HeroAttackedArmor { amount: 8 });
            manifest.card_ids.push(secret.id.clone());
            cards.insert(secret.id.clone(), secret);
        }
        g.content =
            Arc::new(ContentCatalog::checked_parts(manifest, cards, "test".into()).unwrap());
        let mut card = g.pm(PlayerId::Two).deck.pop().unwrap();
        card.card = "TEST_SECRET_A".into();
        g.pm(PlayerId::Two).secrets.push(Secret {
            card,
            play_order: 1,
        });
        g.state.next_play_order = 1;
        let hidden = g.observe(PlayerId::One);
        let owner = g.observe(PlayerId::Two);
        assert_eq!(
            hidden.players[1].secrets,
            vec![SecretView {
                card_id: None,
                play_order: 1
            }]
        );
        assert_eq!(
            owner.players[1].secrets[0].card_id,
            Some("TEST_SECRET_A".into())
        );
        let project = |g: &Game, id: &str, viewer| {
            g.project_event(
                &Event::Played(PlayerId::Two, id.into(), None, None),
                viewer,
                &g.state.handles,
                &mut BTreeMap::new(),
                &mut 1_000_000,
            )
        };
        assert_eq!(
            project(&g, "TEST_SECRET_A", PlayerId::One),
            PlayerEvent::SecretPlayed {
                player: PlayerId::Two,
                card: None
            }
        );
        assert_eq!(
            project(&g, "TEST_SECRET_A", PlayerId::One),
            project(&g, "TEST_SECRET_B", PlayerId::One)
        );
        assert!(
            matches!(project(&g,"TEST_SECRET_A",PlayerId::Two),PlayerEvent::SecretPlayed{card:Some(id),..}if id.0=="TEST_SECRET_A")
        );
        g.pm(PlayerId::Two).secrets[0].card.card = "TEST_SECRET_B".into();
        assert_eq!(g.observe(PlayerId::One), hidden);
        assert_ne!(g.observe(PlayerId::Two), owner);
        assert!(!serde_json::to_string(&hidden)
            .unwrap()
            .contains("TEST_SECRET_A"));
    }
}
pub fn power_card_id(class: Class) -> Option<&'static str> {
    Some(match class {
        Class::Druid => "CS2_017",
        Class::Hunter => "DS1h_292",
        Class::Mage => "CS2_034",
        Class::Paladin => "CS2_101",
        Class::Priest => "CS1h_001",
        Class::Rogue => "CS2_083b",
        Class::Shaman => "CS2_049",
        Class::Warlock => "CS2_056",
        Class::Warrior => "CS2_102",
        Class::Neutral | Class::Dream => return None,
    })
}
pub const RNG_VERSION: &str = "splitmix64-v1";
pub const SEMANTICS_VERSION: &str = "engine-slice-v1";
pub const BATCH_RULESET: &str = "classic-slice-rules-v2";
pub const BATCH_SEMANTICS_VERSION: &str = "engine-slice-v2";
pub const SHIELD_RULESET: &str = "classic-slice-rules-v3";
pub const SHIELD_SEMANTICS_VERSION: &str = "engine-slice-v3";
pub const FREEZE_RULESET: &str = "classic-slice-rules-v4";
pub const FREEZE_SEMANTICS_VERSION: &str = "engine-slice-v4";
pub const SILENCE_RULESET: &str = "classic-slice-rules-v5";
pub const SILENCE_SEMANTICS_VERSION: &str = "engine-slice-v5";
pub const WINDFURY_RULESET: &str = "classic-slice-rules-v6";
pub const WINDFURY_SEMANTICS_VERSION: &str = "engine-slice-v6";
pub const STEALTH_RULESET: &str = "classic-slice-rules-v7";
pub const STEALTH_SEMANTICS_VERSION: &str = "engine-slice-v7";
pub const SPELL_DAMAGE_RULESET: &str = "classic-slice-rules-v8";
pub const SPELL_DAMAGE_SEMANTICS_VERSION: &str = "engine-slice-v8";
pub const RANDOM_DESTROY_RULESET: &str = "classic-slice-rules-v9";
pub const RANDOM_DESTROY_SEMANTICS_VERSION: &str = "engine-slice-v9";
pub const TGT_RULESET: &str = "tgt-slice-rules-v1";
pub const TGT_SEMANTICS_VERSION: &str = "engine-tgt-slice-v1";
pub const GVG_RULESET: &str = "gvg-slice-rules-v1";
pub const GVG_SEMANTICS_VERSION: &str = "engine-gvg-slice-v1";
// Level 22 semantics reuse the already verified random-deathrattle rules; the
// new release only adds GVG_096 to the frozen partial 7234 catalog.
pub const GVG_SHREDDER_RULESET: &str = "gvg-slice-rules-v2";
pub const GVG_SHREDDER_SEMANTICS_VERSION: &str = "engine-gvg-slice-v2";
pub const NAXX_RULESET: &str = "naxx-slice-rules-v1";
pub const NAXX_SEMANTICS_VERSION: &str = "engine-naxx-slice-v1";
pub const BRM_RULESET: &str = "brm-slice-rules-v1";
pub const BRM_SEMANTICS_VERSION: &str = "engine-brm-slice-v1";
pub const TGT_EXPANDED_RULESET: &str = "tgt-slice-rules-v2";
pub const TGT_EXPANDED_SEMANTICS_VERSION: &str = "engine-tgt-slice-v2";
pub const BATTLECRY_RULESET: &str = "classic-slice-rules-v10";
pub const BATTLECRY_SEMANTICS_VERSION: &str = "engine-slice-v10";
pub const TGT_BATTLECRY_RULESET: &str = "tgt-slice-rules-v3";
pub const TGT_BATTLECRY_SEMANTICS_VERSION: &str = "engine-tgt-slice-v3";
pub const POISONOUS_RULESET: &str = "classic-slice-rules-v11";
pub const POISONOUS_SEMANTICS_VERSION: &str = "engine-slice-v11";
pub const TGT_POISONOUS_RULESET: &str = "tgt-slice-rules-v4";
pub const TGT_POISONOUS_SEMANTICS_VERSION: &str = "engine-tgt-slice-v4";
pub const LEGENDARY_RULESET: &str = "classic-slice-rules-v12";
pub const LEGENDARY_SEMANTICS_VERSION: &str = "engine-slice-v12";
pub const TGT_LEGENDARY_RULESET: &str = "tgt-slice-rules-v5";
pub const TGT_LEGENDARY_SEMANTICS_VERSION: &str = "engine-tgt-slice-v5";
pub const WEAPON_BREAK_RULESET: &str = "classic-slice-rules-v13";
pub const WEAPON_BREAK_SEMANTICS_VERSION: &str = "engine-slice-v13";
pub const TGT_WEAPON_BREAK_RULESET: &str = "tgt-slice-rules-v6";
pub const TGT_WEAPON_BREAK_SEMANTICS_VERSION: &str = "engine-tgt-slice-v6";
pub const WEAPON_DRAW_RULESET: &str = "classic-slice-rules-v14";
pub const WEAPON_DRAW_SEMANTICS_VERSION: &str = "engine-slice-v14";
pub const TGT_WEAPON_DRAW_RULESET: &str = "tgt-slice-rules-v7";
pub const TGT_WEAPON_DRAW_SEMANTICS_VERSION: &str = "engine-tgt-slice-v7";
pub const DEATHRATTLE_RULESET: &str = "classic-slice-rules-v15";
pub const DEATHRATTLE_SEMANTICS_VERSION: &str = "engine-slice-v15";
pub const TGT_DEATHRATTLE_RULESET: &str = "tgt-slice-rules-v8";
pub const TGT_DEATHRATTLE_SEMANTICS_VERSION: &str = "engine-tgt-slice-v8";
pub const SUMMON_RULESET: &str = "classic-slice-rules-v16";
pub const SUMMON_SEMANTICS_VERSION: &str = "engine-slice-v16";
pub const TGT_SUMMON_RULESET: &str = "tgt-slice-rules-v9";
pub const TGT_SUMMON_SEMANTICS_VERSION: &str = "engine-tgt-slice-v9";
pub const TGT_AOE_RULESET: &str = "tgt-slice-rules-v10";
pub const TGT_AOE_SEMANTICS_VERSION: &str = "engine-tgt-slice-v10";
pub const TGT_WEAPON_DEATHRATTLE_RULESET: &str = "tgt-slice-rules-v11";
pub const TGT_WEAPON_DEATHRATTLE_SEMANTICS_VERSION: &str = "engine-tgt-slice-v11";
pub const POLYMORPH_RULESET: &str = "classic-slice-rules-v17";
pub const POLYMORPH_SEMANTICS_VERSION: &str = "engine-slice-v17";
pub const TGT_POLYMORPH_RULESET: &str = "tgt-slice-rules-v12";
pub const TGT_POLYMORPH_SEMANTICS_VERSION: &str = "engine-tgt-slice-v12";
pub const TGT_RANDOM_SUMMON_RULESET: &str = "tgt-slice-rules-v13";
pub const TGT_RANDOM_SUMMON_SEMANTICS_VERSION: &str = "engine-tgt-slice-v13";
pub const TGT_RANDOM_SUMMON2_RULESET: &str = "tgt-slice-rules-v14";
pub const TGT_RANDOM_SUMMON2_SEMANTICS_VERSION: &str = "engine-tgt-slice-v14";
pub const TGT_DRAWBACK_RULESET: &str = "tgt-slice-rules-v15";
pub const TGT_DRAWBACK_SEMANTICS_VERSION: &str = "engine-tgt-slice-v15";
pub const CONTROL_RULESET: &str = "classic-slice-rules-v18";
pub const CONTROL_SEMANTICS_VERSION: &str = "engine-slice-v18";
pub const TGT_CONTROL_RULESET: &str = "tgt-slice-rules-v16";
pub const TGT_CONTROL_SEMANTICS_VERSION: &str = "engine-tgt-slice-v16";
pub const TGT_PAIR_RULESET: &str = "tgt-slice-rules-v17";
pub const TGT_PAIR_SEMANTICS_VERSION: &str = "engine-tgt-slice-v17";
pub const TGT_RESURRECT_RULESET: &str = "tgt-slice-rules-v18";
pub const TGT_RESURRECT_SEMANTICS_VERSION: &str = "engine-tgt-slice-v18";
pub const EQUIP_RULESET: &str = "classic-slice-rules-v19";
pub const EQUIP_SEMANTICS_VERSION: &str = "engine-slice-v19";
pub const TGT_EQUIP_RULESET: &str = "tgt-slice-rules-v19";
pub const TGT_EQUIP_SEMANTICS_VERSION: &str = "engine-tgt-slice-v19";

#[cfg(test)]
fn effective_cost(
    def: &CardDef,
    deaths: u32,
    weapon_attack: u8,
    hero_damage: u8,
    board_count: u8,
    other_hand_count: u8,
) -> u8 {
    effective_cost_with_increase(
        def,
        0,
        deaths,
        weapon_attack,
        hero_damage,
        board_count,
        other_hand_count,
    )
}
fn effective_cost_with_increase(
    def: &CardDef,
    increase: u8,
    deaths: u32,
    weapon_attack: u8,
    hero_damage: u8,
    board_count: u8,
    other_hand_count: u8,
) -> u8 {
    let cost = def.cost.saturating_add(increase);
    match def.cost_reduction {
        Some(CostReduction::MinionsDiedThisTurn) => {
            cost.saturating_sub(deaths.min(u32::from(u8::MAX)) as u8)
        }
        Some(CostReduction::WeaponAttack) => cost.saturating_sub(weapon_attack),
        Some(CostReduction::HeroDamage) => cost.saturating_sub(hero_damage),
        Some(CostReduction::MinionsOnBattlefield) => cost.saturating_sub(board_count),
        Some(CostReduction::OtherCardsInHand) => cost.saturating_sub(other_hand_count),
        None => cost,
    }
}

// Explicit known profiles; never accept an unknown version by parsing its suffix.
/// Replay-authoritative ability level and engine semantic identity. No state is exposed.
pub fn rules_profile(rules: &str) -> Option<(u8, &'static str)> {
    Some(match rules {
        RULESET => (1, SEMANTICS_VERSION),
        BATCH_RULESET => (2, BATCH_SEMANTICS_VERSION),
        SHIELD_RULESET => (3, SHIELD_SEMANTICS_VERSION),
        FREEZE_RULESET => (4, FREEZE_SEMANTICS_VERSION),
        SILENCE_RULESET => (5, SILENCE_SEMANTICS_VERSION),
        WINDFURY_RULESET => (6, WINDFURY_SEMANTICS_VERSION),
        STEALTH_RULESET => (7, STEALTH_SEMANTICS_VERSION),
        SPELL_DAMAGE_RULESET => (8, SPELL_DAMAGE_SEMANTICS_VERSION),
        RANDOM_DESTROY_RULESET => (9, RANDOM_DESTROY_SEMANTICS_VERSION),
        TGT_RULESET => (9, TGT_SEMANTICS_VERSION),
        GVG_RULESET => (9, GVG_SEMANTICS_VERSION),
        GVG_SHREDDER_RULESET => (22, GVG_SHREDDER_SEMANTICS_VERSION),
        NAXX_RULESET => (10, NAXX_SEMANTICS_VERSION),
        BRM_RULESET => (11, BRM_SEMANTICS_VERSION),
        TGT_EXPANDED_RULESET => (11, TGT_EXPANDED_SEMANTICS_VERSION),
        BATTLECRY_RULESET => (12, BATTLECRY_SEMANTICS_VERSION),
        TGT_BATTLECRY_RULESET => (12, TGT_BATTLECRY_SEMANTICS_VERSION),
        POISONOUS_RULESET => (13, POISONOUS_SEMANTICS_VERSION),
        TGT_POISONOUS_RULESET => (13, TGT_POISONOUS_SEMANTICS_VERSION),
        LEGENDARY_RULESET => (14, LEGENDARY_SEMANTICS_VERSION),
        TGT_LEGENDARY_RULESET => (14, TGT_LEGENDARY_SEMANTICS_VERSION),
        WEAPON_BREAK_RULESET => (15, WEAPON_BREAK_SEMANTICS_VERSION),
        TGT_WEAPON_BREAK_RULESET => (15, TGT_WEAPON_BREAK_SEMANTICS_VERSION),
        WEAPON_DRAW_RULESET => (16, WEAPON_DRAW_SEMANTICS_VERSION),
        TGT_WEAPON_DRAW_RULESET => (16, TGT_WEAPON_DRAW_SEMANTICS_VERSION),
        DEATHRATTLE_RULESET => (17, DEATHRATTLE_SEMANTICS_VERSION),
        TGT_DEATHRATTLE_RULESET => (17, TGT_DEATHRATTLE_SEMANTICS_VERSION),
        SUMMON_RULESET => (18, SUMMON_SEMANTICS_VERSION),
        TGT_SUMMON_RULESET => (18, TGT_SUMMON_SEMANTICS_VERSION),
        TGT_AOE_RULESET => (19, TGT_AOE_SEMANTICS_VERSION),
        TGT_WEAPON_DEATHRATTLE_RULESET => (20, TGT_WEAPON_DEATHRATTLE_SEMANTICS_VERSION),
        POLYMORPH_RULESET => (21, POLYMORPH_SEMANTICS_VERSION),
        TGT_POLYMORPH_RULESET => (21, TGT_POLYMORPH_SEMANTICS_VERSION),
        TGT_RANDOM_SUMMON_RULESET => (22, TGT_RANDOM_SUMMON_SEMANTICS_VERSION),
        TGT_RANDOM_SUMMON2_RULESET => (23, TGT_RANDOM_SUMMON2_SEMANTICS_VERSION),
        TGT_DRAWBACK_RULESET => (24, TGT_DRAWBACK_SEMANTICS_VERSION),
        CONTROL_RULESET => (25, CONTROL_SEMANTICS_VERSION),
        TGT_CONTROL_RULESET => (25, TGT_CONTROL_SEMANTICS_VERSION),
        TGT_PAIR_RULESET => (26, TGT_PAIR_SEMANTICS_VERSION),
        TGT_RESURRECT_RULESET => (27, TGT_RESURRECT_SEMANTICS_VERSION),
        EQUIP_RULESET => (28, EQUIP_SEMANTICS_VERSION),
        TGT_EQUIP_RULESET => (28, TGT_EQUIP_SEMANTICS_VERSION),
        "classic-slice-rules-v20" => (29, "engine-slice-v20"),
        "tgt-slice-rules-v20" => (29, "engine-tgt-slice-v20"),
        "classic-slice-rules-v21" => (30, "engine-slice-v21"),
        "tgt-slice-rules-v21" => (30, "engine-tgt-slice-v21"),
        "classic-slice-rules-v60" => (69, "engine-slice-v60"),
        "tgt-slice-rules-v60" => (69, "engine-tgt-slice-v60"),
        "classic-slice-rules-v61" => (70, "engine-slice-v61"),
        "tgt-slice-rules-v61" => (70, "engine-tgt-slice-v61"),
        "classic-slice-rules-v62" => (71, "engine-slice-v62"),
        "tgt-slice-rules-v62" => (71, "engine-tgt-slice-v62"),
        "classic-slice-rules-v65" => (74, "engine-slice-v65"),
        "tgt-slice-rules-v65" => (74, "engine-tgt-slice-v65"),
        "classic-slice-rules-v66" => (75, "engine-slice-v66"),
        "tgt-slice-rules-v66" => (75, "engine-tgt-slice-v66"),
        "classic-slice-rules-v67" => (76, "engine-slice-v67"),
        "tgt-slice-rules-v67" => (76, "engine-tgt-slice-v67"),
        // Level 77 adds post-resolution spell triggers and end-of-turn random
        // enemy damage for the four verified Classic neutral cards.
        "classic-slice-rules-v68" => (77, "engine-slice-v68"),
        "classic-slice-rules-v69" => (78, "engine-slice-v69"),
        "classic-slice-rules-v70" => (79, "engine-slice-v70"),
        "classic-slice-rules-v71" => (80, "engine-slice-v71"),
        "classic-slice-rules-v72" => (81, "engine-slice-v72"),
        "classic-slice-rules-v73" => (82, "engine-slice-v73"),
        "classic-slice-rules-v74" => (83, "engine-slice-v74"),
        "classic-slice-rules-v75" => (84, "engine-slice-v75"),
        "classic-slice-rules-v76" => (85, "engine-slice-v76"),
        "classic-slice-rules-v77" => (86, "engine-slice-v77"),
        "classic-slice-rules-v78" => (87, "engine-slice-v78"),
        "classic-slice-rules-v79" => (88, "engine-slice-v79"),
        "classic-slice-rules-v80" => (89, "engine-slice-v80"),
        "classic-slice-rules-v81" => (90, "engine-slice-v81"),
        "classic-slice-rules-v82" => (91, "engine-slice-v82"),
        "classic-slice-rules-v89" => (98, "engine-slice-v89"),
        // Level 99 widens the closed Choose One branch contract: a branch may
        // now target any character and a minion card may carry branches.
        "classic-slice-rules-v91" => (100, "engine-slice-v91"),
        "classic-slice-rules-v92" => (101, "engine-slice-v92"),
        "classic-slice-rules-v93" => (102, "engine-slice-v93"),
        "classic-slice-rules-v94" => (103, "engine-slice-v94"),
        "classic-slice-rules-v95" => (104, "engine-slice-v95"),
        "classic-slice-rules-v96" => (105, "engine-slice-v96"),
        "classic-slice-rules-v97" => (106, "engine-slice-v97"),
        "classic-slice-rules-v98" => (107, "engine-slice-v98"),
        "classic-slice-rules-v99" => (108, "engine-slice-v99"),
        "classic-slice-rules-v100" => (109, "engine-slice-v100"),
        "classic-slice-rules-v101" => (110, "engine-slice-v101"),
        "classic-slice-rules-v104" => (113, "engine-slice-v104"),
        "classic-slice-rules-v105" => (114, "engine-slice-v105"),
        "classic-slice-rules-v106" => (115, "engine-slice-v106"),
        "classic-slice-rules-v107" => (116, "engine-slice-v107"),
        "classic-slice-rules-v109" => (118, "engine-slice-v109"),
        "classic-slice-rules-v110" => (119, "engine-slice-v110"),
        "classic-slice-rules-v111" => (119, "engine-slice-v111"),
        "naxx-6284-rules-v1" => (120, "engine-naxx-6284-v1"),
        "naxx-6284-rules-v2" => (121, "engine-naxx-6284-v2"),
        "naxx-6284-rules-v3" => (121, "engine-naxx-6284-v3"),
        "gvg-7234-rules-v1" => (122, "engine-gvg-7234-v1"),
        "gvg-7234-rules-v2" => (122, "engine-gvg-7234-v2"),
        "gvg-7234-rules-v3" => (122, "engine-gvg-7234-v3"),
        "classic-slice-rules-v108" => (117, "engine-slice-v108"),
        "classic-slice-rules-v103" => (112, "engine-slice-v103"),
        "classic-slice-rules-v102" => (111, "engine-slice-v102"),
        "classic-slice-rules-v90" => (99, "engine-slice-v90"),
        "classic-slice-rules-v88" => (97, "engine-slice-v88"),
        "classic-slice-rules-v87" => (96, "engine-slice-v87"),
        "classic-slice-rules-v86" => (95, "engine-slice-v86"),
        "classic-slice-rules-v85" => (94, "engine-slice-v85"),
        "classic-slice-rules-v84" => (93, "engine-slice-v84"),
        "classic-slice-rules-v83" => (92, "engine-slice-v83"),
        "classic-slice-rules-v64" => (73, "engine-slice-v64"),
        "tgt-slice-rules-v64" => (73, "engine-tgt-slice-v64"),
        "classic-slice-rules-v63" => (72, "engine-slice-v63"),
        "tgt-slice-rules-v63" => (72, "engine-tgt-slice-v63"),
        "classic-slice-rules-v59" => (68, "engine-slice-v59"),
        "tgt-slice-rules-v59" => (68, "engine-tgt-slice-v59"),
        "classic-slice-rules-v58" => (67, "engine-slice-v58"),
        "tgt-slice-rules-v58" => (67, "engine-tgt-slice-v58"),
        "classic-slice-rules-v57" => (66, "engine-slice-v57"),
        "tgt-slice-rules-v57" => (66, "engine-tgt-slice-v57"),
        "classic-slice-rules-v56" => (65, "engine-slice-v56"),
        "tgt-slice-rules-v56" => (65, "engine-tgt-slice-v56"),
        "classic-slice-rules-v55" => (64, "engine-slice-v55"),
        "tgt-slice-rules-v55" => (64, "engine-tgt-slice-v55"),
        "classic-slice-rules-v54" => (63, "engine-slice-v54"),
        "tgt-slice-rules-v54" => (63, "engine-tgt-slice-v54"),
        "classic-slice-rules-v53" => (62, "engine-slice-v53"),
        "tgt-slice-rules-v53" => (62, "engine-tgt-slice-v53"),
        "classic-slice-rules-v52" => (61, "engine-slice-v52"),
        "tgt-slice-rules-v52" => (61, "engine-tgt-slice-v52"),
        "classic-slice-rules-v51" => (60, "engine-slice-v51"),
        "tgt-slice-rules-v51" => (60, "engine-tgt-slice-v51"),
        "classic-slice-rules-v50" => (59, "engine-slice-v50"),
        "tgt-slice-rules-v50" => (59, "engine-tgt-slice-v50"),
        "classic-slice-rules-v49" => (58, "engine-slice-v49"),
        "tgt-slice-rules-v49" => (58, "engine-tgt-slice-v49"),
        "classic-slice-rules-v48" => (57, "engine-slice-v48"),
        "tgt-slice-rules-v48" => (57, "engine-tgt-slice-v48"),
        "classic-slice-rules-v47" => (56, "engine-slice-v47"),
        "tgt-slice-rules-v47" => (56, "engine-tgt-slice-v47"),
        "classic-slice-rules-v46" => (55, "engine-slice-v46"),
        "tgt-slice-rules-v46" => (55, "engine-tgt-slice-v46"),
        "classic-slice-rules-v45" => (54, "engine-slice-v45"),
        "tgt-slice-rules-v45" => (54, "engine-tgt-slice-v45"),
        "classic-slice-rules-v44" => (53, "engine-slice-v44"),
        "tgt-slice-rules-v44" => (53, "engine-tgt-slice-v44"),
        "classic-slice-rules-v43" => (52, "engine-slice-v43"),
        "tgt-slice-rules-v43" => (52, "engine-tgt-slice-v43"),
        "classic-slice-rules-v42" => (51, "engine-slice-v42"),
        "tgt-slice-rules-v42" => (51, "engine-tgt-slice-v42"),
        "classic-slice-rules-v41" => (50, "engine-slice-v41"),
        "tgt-slice-rules-v41" => (50, "engine-tgt-slice-v41"),
        "classic-slice-rules-v40" => (49, "engine-slice-v40"),
        "tgt-slice-rules-v40" => (49, "engine-tgt-slice-v40"),
        "classic-slice-rules-v39" => (48, "engine-slice-v39"),
        "tgt-slice-rules-v39" => (48, "engine-tgt-slice-v39"),
        "classic-slice-rules-v38" => (47, "engine-slice-v38"),
        "tgt-slice-rules-v38" => (47, "engine-tgt-slice-v38"),
        "classic-slice-rules-v37" => (46, "engine-slice-v37"),
        "tgt-slice-rules-v37" => (46, "engine-tgt-slice-v37"),
        "classic-slice-rules-v36" => (45, "engine-slice-v36"),
        "tgt-slice-rules-v36" => (45, "engine-tgt-slice-v36"),
        "classic-slice-rules-v35" => (44, "engine-slice-v35"),
        "tgt-slice-rules-v35" => (44, "engine-tgt-slice-v35"),
        "classic-slice-rules-v34" => (43, "engine-slice-v34"),
        "tgt-slice-rules-v34" => (43, "engine-tgt-slice-v34"),
        "classic-slice-rules-v33" => (42, "engine-slice-v33"),
        "tgt-slice-rules-v33" => (42, "engine-tgt-slice-v33"),
        "classic-slice-rules-v32" => (41, "engine-slice-v32"),
        "tgt-slice-rules-v32" => (41, "engine-tgt-slice-v32"),
        "classic-slice-rules-v31" => (40, "engine-slice-v31"),
        "tgt-slice-rules-v31" => (40, "engine-tgt-slice-v31"),
        "classic-slice-rules-v30" => (39, "engine-slice-v30"),
        "tgt-slice-rules-v30" => (39, "engine-tgt-slice-v30"),
        "classic-slice-rules-v29" => (38, "engine-slice-v29"),
        "tgt-slice-rules-v29" => (38, "engine-tgt-slice-v29"),
        "classic-slice-rules-v28" => (37, "engine-slice-v28"),
        "tgt-slice-rules-v28" => (37, "engine-tgt-slice-v28"),
        "classic-slice-rules-v27" => (36, "engine-slice-v27"),
        "tgt-slice-rules-v27" => (36, "engine-tgt-slice-v27"),
        "classic-slice-rules-v26" => (35, "engine-slice-v26"),
        "tgt-slice-rules-v26" => (35, "engine-tgt-slice-v26"),
        "classic-slice-rules-v25" => (34, "engine-slice-v25"),
        "tgt-slice-rules-v25" => (34, "engine-tgt-slice-v25"),
        "classic-slice-rules-v24" => (33, "engine-slice-v24"),
        "tgt-slice-rules-v24" => (33, "engine-tgt-slice-v24"),
        "classic-slice-rules-v23" => (32, "engine-slice-v23"),
        "tgt-slice-rules-v23" => (32, "engine-tgt-slice-v23"),
        "classic-slice-rules-v22" => (31, "engine-slice-v22"),
        "tgt-slice-rules-v22" => (31, "engine-tgt-slice-v22"),
        _ => return None,
    })
}
fn semantics_for(content: &ContentCatalog) -> Option<&'static str> {
    let (level, semantics) = rules_profile(&content.identity().ruleset_id)?;
    if content.identity().rng_version != RNG_VERSION
        || content.cards().values().any(|c| {
            if level < 118
                && (c.overload > 0
                    || c.overload_play_stats > 0
                    || c.race == Some(Race::Totem)
                    || c.effects
                        .iter()
                        .chain(&c.deathrattle)
                        .chain(&c.end_of_turn)
                        .any(shaman::operation))
            {
                return true;
            }
            if level < 117
                && (c.kind == CardKind::Hero
                    || c.race == Some(Race::Demon)
                    || c.friendly_minion_cost_discount > 0
                    || c.effects
                        .iter()
                        .chain(&c.deathrattle)
                        .chain(&c.end_of_turn)
                        .any(warlock::operation))
            {
                return true;
            }
            if level < 116
                && (c.healing_to_damage
                    || c.spell_and_power_double
                    || c.healed_minion_draw > 0
                    || c.attack_equals_health
                    || c.effects
                        .iter()
                        .chain(&c.deathrattle)
                        .chain(&c.end_of_turn)
                        .any(priest_operation)
                    || c.start_of_turn.iter().any(|e| {
                        matches!(
                            e,
                            StartTurnEffect::HealRandomDamagedFriendlyCharacter { .. }
                        )
                    }))
            {
                return true;
            }
            if (c.healed_character_attack > 0 || c.secret_play_stats > 0) && level < 81 {
                return true;
            }
            if (c.card_play_summon.is_some() || c.damaged_weapon_attack > 0) && level < 82 {
                return true;
            }
            if (c.minion_death_attack > 0
                || c.start_of_turn
                    .iter()
                    .any(|e| matches!(e, StartTurnEffect::SwapWithRandomHandMinion)))
                && level < 86
            {
                return true;
            }
            if (c.friendly_minion_death_draw > 0
                || c.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::SwapMinionAttackHealth
                            | EffectOp::GrantOpponentManaCrystal
                            | EffectOp::ReturnOtherFriendlyMinionToHand
                    )
                }))
                && level < 87
            {
                return true;
            }
            if (c.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::SummonRandomCompanion { .. }
                        | EffectOp::SummonHoundsForEnemyMinions { .. }
                )
            }) || (c.id.0 == "DS1_175" && c.race_other_attack_aura > 0)
                || (c.id.0 == "NEW1_033" && c.friendly_other_attack_aura > 0))
                && level < 106
            {
                return true;
            }
            if (c.race.is_some()
                || c.race_other_attack_aura > 0
                || c.race_other_health_aura > 0
                || c.murloc_summon_attack > 0
                || c.effects
                    .iter()
                    .any(|e| matches!(e, EffectOp::BuffOtherMurlocsHealth { .. })))
                && level < 88
            {
                return true;
            }
            if (c.id.0 == "DS1_188"
                || c.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::SetMinionHealthOne
                            | EffectOp::GiveBeastAttackAndImmuneThisTurn { .. }
                    )
                }))
                && level < 109
            {
                return true;
            }
            if (c.friendly_beast_death_stats > 0
                || c.friendly_beast_summon_draw > 0
                || c.friendly_beast_charge_aura)
                && level < 108
            {
                return true;
            }
            if (c.race == Some(Race::Beast)
                || c.murloc_other_attack_aura > 0
                || c.first_minion_cost_discount > 0
                || c.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::DrawRandomPirateFromDeck
                            | EffectOp::DestroyMurlocAndGainStats { .. }
                    )
                }))
                && level < 89
            {
                return true;
            }
            if (c.spell_cast_copy_to_opponent > 0
                || c.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::OpponentSpellsCostZeroNextTurn
                            | EffectOp::TransformRandomOtherMinion { .. }
                    )
                }))
                && level < 90
            {
                return true;
            }
            if (c.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::CopyChosenMinion | EffectOp::SummonRandomInvention { .. }
                )
            }) || c.end_of_turn.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::HealRandomDamagedCharacter { .. } | EffectOp::BuffRandomMinion { .. }
                )
            }) || c.start_of_turn.iter().any(|e| {
                matches!(
                    e,
                    StartTurnEffect::DestroySelfAndDraw { .. }
                        | StartTurnEffect::TransformRandomOtherMinion { .. }
                )
            })) && level < 91
            {
                return true;
            }
            if (c.class == Class::Dream
                || c.race == Some(Race::Dragon)
                || c.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::DamageAllCharactersExceptCard { .. }
                            | EffectOp::ReturnChosenMinionToOwnerHand
                            | EffectOp::NightmareChosenMinion { .. }
                            | EffectOp::GiveBothPlayersRandomPowerChord { .. }
                            | EffectOp::SummonRandomMurlocs { .. }
                            | EffectOp::DamageChosenAndDraw { .. }
                            | EffectOp::SummonRandomHordeChampion { .. }
                    )
                })
                || c.end_of_turn
                    .iter()
                    .any(|e| matches!(e, EffectOp::CreateRandomDreamCard { .. })))
                && level < 92
            {
                return true;
            }
            if c.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::BuffChosenMinionAndTaunt { .. }
                        | EffectOp::GainManaCrystal
                        | EffectOp::DestroyChosenMinionOpponentDraws { .. }
                )
            }) && level < 93
            {
                return true;
            }
            if c.effects
                .iter()
                .any(|e| matches!(e, EffectOp::BuffCharactersThisTurn { .. }))
                && level < 94
            {
                return true;
            }
            if c.secret.is_some() && level < 75 {
                return true;
            }
            if (c.friendly_other_attack_aura > 0
                || c.friendly_other_health_aura > 0
                || c.adjacent_attack_aura > 0
                || c.summon_damage_random_enemy > 0)
                && level < 75
            {
                return true;
            }
            if c.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::NextSecretCostsZero
                        | EffectOp::SummonRandomTotem
                        | EffectOp::BuffSelfHealthPerHand { .. }
                        | EffectOp::BuffWeapon { .. }
                        | EffectOp::BuffAttackThisTurn { .. }
                        | EffectOp::SummonTokenForOpponent { .. }
                        | EffectOp::FillBoardWithToken { .. }
                )
            }) && level < 75
            {
                return true;
            }
            if c.end_of_turn.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::BuffSelfIfSecret { .. }
                        | EffectOp::BuffSelf { .. }
                        | EffectOp::BuffRandomFriendlyMinion { .. }
                        | EffectOp::DamageAllOtherCharacters { .. }
                        | EffectOp::HealFriendlyMinionsAtOwnTurnEnd { .. }
                )
            }) && level < 75
            {
                return true;
            }
            if c.end_of_turn
                .iter()
                .any(|e| matches!(e, EffectOp::DamageRandomEnemyCharacter { .. }))
                && level < 77
            {
                return true;
            }
            if !c.start_of_turn.is_empty() && level < 78 {
                return true;
            }
            if (c.friendly_minion_cost_increase > 0 || c.global_minion_cost_increase > 0)
                && level < 79
            {
                return true;
            }
            if (c.spell_cast_damage_all_minions > 0
                || c.spell_cast_summon_card.is_some()
                || c.spell_cast_temporary_attack > 0)
                && level < 77
            {
                return true;
            }
            if c.friendly_summon_charge_max_attack > 0 && level < 72 {
                return true;
            }
            if c.keywords.contains(&Keyword::CantAttack) && level < 69 {
                return true;
            }
            if (c.friendly_minion_damage_armor > 0 || c.minion_damage_attack > 0) && level < 35 {
                return true;
            }
            if c.minion_attack_reduces_attack && level < 43 {
                return true;
            }
            if c.self_damage_attack > 0 && level < 53 {
                return true;
            }
            if c.self_damage_draw > 0 && level < 52 {
                return true;
            }
            if c.damaged_windfury && level < 51 {
                return true;
            }
            if c.damaged_attack > 0 && level < 39 {
                return true;
            }
            if c.cost_reduction == Some(CostReduction::WeaponAttack) && level < 62 {
                return true;
            }
            if c.cost_reduction == Some(CostReduction::OtherCardsInHand) && level < 66 {
                return true;
            }
            if matches!(
                c.cost_reduction,
                Some(CostReduction::HeroDamage | CostReduction::MinionsOnBattlefield)
            ) && level < 65
            {
                return true;
            }
            if c.spell_cost_discount > 0 && level < 31 {
                return true;
            }
            if c.card_play_stats > 0 && level < 63 {
                return true;
            }
            if c.spell_cast_add_card.is_some() && level < 74 {
                return true;
            }
            if c.spell_cast_draw > 0 && level < 55 {
                return true;
            }
            if c.spell_cast_attack > 0 && level < 30 {
                return true;
            }
            if level < 57
                && c.kind == CardKind::Minion
                && c.effects
                    .iter()
                    .any(|e| matches!(e, EffectOp::SummonToken { .. }))
            {
                return true;
            }
            if level < 29
                && c.effects
                    .iter()
                    .any(|e| matches!(e, EffectOp::SummonToken { .. }))
            {
                return true;
            }
            if level < 14 && c.rarity.is_some() {
                return true;
            }
            if !c.deathrattle.is_empty() && level < 17 {
                return true;
            }
            if level < 18
                && c.deathrattle
                    .iter()
                    .any(|e| matches!(e, EffectOp::SummonToken { .. }))
            {
                return true;
            }
            // Level 19 adds the first deathrattle that can kill other minions.
            if level < 19
                && c.deathrattle
                    .iter()
                    .any(|e| matches!(e, EffectOp::DamageMinions { .. }))
            {
                return true;
            }
            // Level 20 adds the first weapon that triggers a deathrattle.
            if level < 20 && c.kind == CardKind::Weapon && !c.deathrattle.is_empty() {
                return true;
            }
            // Level 21 adds the first in-place transformation.
            if level < 21
                && c.effects
                    .iter()
                    .any(|e| matches!(e, EffectOp::Transform { .. }))
            {
                return true;
            }
            // Level 22 adds the first deathrattle that summons a random body.
            if level < 22
                && c.deathrattle
                    .iter()
                    .any(|e| matches!(e, EffectOp::SummonRandomMinion { .. }))
            {
                return true;
            }
            // Level 24 adds the first deathrattles that benefit the opponent.
            if level < 24
                && c.deathrattle.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::OpponentDraws { .. }
                            | EffectOp::OpponentSummonsFromDeck
                            | EffectOp::Heal { .. }
                    )
                })
            {
                return true;
            }
            // Level 23 adds rarity-filtered random summons.
            if level < 23
                && c.deathrattle.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::SummonRandomMinion {
                            rarity: Some(_),
                            ..
                        }
                    )
                })
            {
                return true;
            }
            // Level 25 adds the first deathrattle that changes who controls a
            // minion without killing or summoning it.
            if level < 25
                && c.deathrattle
                    .iter()
                    .any(|e| matches!(e, EffectOp::TakeControl))
            {
                return true;
            }
            // Level 26 adds the first deathrattle that reads the death event
            // cache of the whole game.
            if level < 26
                && c.deathrattle
                    .iter()
                    .any(|e| matches!(e, EffectOp::SummonTokenIfDied { .. }))
            {
                return true;
            }
            // Level 27 adds the first trigger that revives this turn's deaths.
            if level < 28
                && c.effects
                    .iter()
                    .any(|e| matches!(e, EffectOp::EquipWeapon { .. }))
            {
                return true;
            }
            if level < 27 && !c.end_of_turn.is_empty() {
                return true;
            }
            // These source abilities currently support ordinary combat only.
            if c.keywords.contains(&Keyword::FreezeOnDamage)
                && c.deathrattle.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::DamageSelf { .. }
                            | EffectOp::Damage { .. }
                            | EffectOp::DamageMinions { .. }
                            | EffectOp::GainAttackAndDamage { .. }
                            | EffectOp::FreezeOrDamageIfFrozen { .. }
                            | EffectOp::DamageRandomMissiles { .. }
                            | EffectOp::DamageAndFreezeAdjacent { .. }
                    )
                })
            {
                return true;
            }
            // Form identity and self-buff choices require v92; old catalogs must
            // never interpret the new branches as ordinary minion battlecries.
            if level < 101
                && (matches!(c.id.0.as_str(), "EX1_165t1" | "EX1_165t2")
                    || c.choices
                        .iter()
                        .flat_map(|b| &b.effects)
                        .any(|e| matches!(e, EffectOp::ChooseOneSelfBuff { .. })))
            {
                return true;
            }
            // A Choose One branch that targets a character resolves damage on a
            // hero from a branch, and a minion that carries branches resolves
            // them as its own battlecry. Both are new at level 99.
            if level < 99
                && (!c.choices.is_empty()
                    && (c.kind == CardKind::Minion
                        || c.choices
                            .iter()
                            .any(|b| b.targeting.is_some_and(|t| t.kind == TargetKind::Character))))
            {
                return true;
            }
            ((c.keywords.contains(&Keyword::Poisonous)
                || c.keywords.contains(&Keyword::FreezeOnDamage))
                && c.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::DamageSelf { .. }
                            | EffectOp::Damage { .. }
                            | EffectOp::DamageMinions { .. }
                            | EffectOp::GainAttackAndDamage { .. }
                            | EffectOp::FreezeOrDamageIfFrozen { .. }
                            | EffectOp::DamageRandomMissiles { .. }
                            | EffectOp::DamageAndFreezeAdjacent { .. }
                    )
                }))
                || (level < 98 && !c.choices.is_empty())
                || (level < 98 && c.effects.contains(&EffectOp::GainTwoManaCrystals))
                || (level < 11 && c.cost_reduction.is_some())
                || (level < 8 && c.spell_damage > 0)
                || (level < 5 && c.targeting.is_some())
                || c.keywords.iter().any(|k| match k {
                    Keyword::DivineShield => level < 3,
                    Keyword::Windfury => level < 6,
                    Keyword::Stealth => level < 7,
                    Keyword::Elusive => level < 10,
                    Keyword::Poisonous => level < 13,
                    Keyword::FreezeOnDamage => level < 32,
                    Keyword::ChargeWhileWeapon => level < 60,
                    _ => false,
                })
                || ((c.hero_attack_heal > 0 || c.friendly_summon_stats > 0) && level < 115)
                || c.effects.iter().any(|e| match e {
                    EffectOp::BuffMinionStats { .. }
                    | EffectOp::GiveDivineShield { .. }
                    | EffectOp::SetMinionAttack { .. }
                    | EffectOp::DoubleMinionAttack
                    | EffectOp::DamageAllEnemies { .. }
                    | EffectOp::DrawToOpponentHandSize
                    | EffectOp::DrawAndDamageByCost
                    | EffectOp::BlessingOfWisdom
                    | EffectOp::SetAllMinionHealthOne => level < 115,
                    EffectOp::BuffOtherFriendlyMinions { .. } => level < 103,
                    EffectOp::GrantFriendlyDeathrattle { .. }
                    | EffectOp::SummonExpiringToken { .. } => level < 102,
                    EffectOp::CommandingShout => level < 73,
                    EffectOp::UpgradeWeapon { .. } => level < 71,
                    EffectOp::GainHeroAttackThisTurn { .. } => level < 70,
                    EffectOp::ReduceOpposingWeaponDurability => level < 61,
                    EffectOp::GainAttackFromWeapon => level < 59,
                    EffectOp::BuffSelfForOtherFriendlyMinions => level < 58,
                    EffectOp::DamageSelf { .. } => level < 56,
                    EffectOp::HealFriendlyCharacters { .. } => level < 54,
                    EffectOp::DestroyOpposingWeapon => level < 15,
                    EffectOp::DestroyOpposingWeaponAndDraw => level < 16,
                    EffectOp::Damage {
                        target: EffectTarget::OpposingHero,
                        ..
                    }
                    | EffectOp::Heal {
                        target: EffectTarget::OpposingHero,
                        ..
                    }
                    | EffectOp::Freeze {
                        target: EffectTarget::OpposingHero,
                    } => level < 12,
                    EffectOp::DamageEqualToHeroAttack => level < 96,
                    EffectOp::SwipeEnemyCharacters { .. } => level < 97,
                    EffectOp::DamageIfFriendlyBeast { .. }
                    | EffectOp::BuffFriendlyBeastAndTaunt { .. }
                    | EffectOp::DamageChosenAndAdjacent { .. } => level < 107,
                    EffectOp::DamageEqualToArmor | EffectOp::DamageByHeroHealth { .. } => {
                        level < 36
                    }
                    EffectOp::DamageAndFreezeAdjacent { .. } => level < 42,
                    EffectOp::DamageRandomMissiles { .. } => level < 41,
                    EffectOp::DamageRandomOtherCharacters { .. } => level < 84,
                    EffectOp::DiscardHandAndDestroyOtherMinions
                    | EffectOp::GiveOpponentCards { .. }
                    | EffectOp::BuffAnyMinion { .. } => level < 85,
                    EffectOp::FreezeOrDamageIfFrozen { .. } => level < 40,
                    EffectOp::DamageAndDrawIfSurvives { .. } => level < 37,
                    EffectOp::GainAttackAndDamage { .. } => level < 38,
                    EffectOp::DrawForDamagedFriendlyCharacters => level < 34,
                    EffectOp::DamageRandomEnemyMinions { .. } => level < 33,
                    EffectOp::DamageMinions { .. } => level < 2,
                    EffectOp::Freeze { .. } | EffectOp::FreezeMinions { .. } => level < 4,
                    EffectOp::Silence => level < 5,
                    EffectOp::DestroyRandomEnemyMinion { .. } => level < 9,
                    EffectOp::DestroyRandomEnemyMinionAny => level < 105,
                    EffectOp::DestroyDamagedEnemyMinion => level < 29,
                    EffectOp::DestroyAllMinionsExceptRandomOne => level < 44,
                    EffectOp::ConsumeAllDivineShields { .. } => level < 80,
                    EffectOp::GainAttackAndCharge { .. } => level < 45,
                    EffectOp::BuffDamagedMinion { .. } => level < 46,
                    EffectOp::DestroyEnemyTauntMinion => level < 50,
                    EffectOp::DestroyMinionWithAttackAtLeast { .. } => level < 49,
                    EffectOp::SetHeroHealth { .. } => level < 48,
                    EffectOp::BuffFriendlyMinion { .. } => level < 47,
                    EffectOp::GrantAdjacentTaunt { .. } => level < 67,
                    EffectOp::GrantAdjacentSpellDamage { .. }
                    | EffectOp::ControlRandomEnemyMinionIfAtLeast { .. } => level < 83,
                    EffectOp::DrawForBothPlayers { .. } => level < 68,
                    _ => false,
                })
        })
    {
        return None;
    }
    Some(semantics)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameConfig {
    #[serde(with = "decimal_u64")]
    pub seed: u64,
    pub classes: [Class; 2],
    pub decks: [Vec<CardId>; 2],
}

mod decimal_u64 {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(value: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&value.to_string())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleError {
    InvalidDeck,
    UnsupportedRules,
    InvalidAction,
    StaleRevision,
    Finished,
    InvalidReplay,
}
impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for RuleError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct EntityId(u32);
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct CardInstance {
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    cost_reduction: u8,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    cost_increase: u8,
    id: EntityId,
    card: CardId,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Minion {
    #[serde(default, skip_serializing_if = "is_false")]
    granted_windfury: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    copy_at_end: bool,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    ancestral_spirits: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    corruption_casters: Vec<PlayerId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    temporary_control: Vec<TemporaryControlView>,
    #[serde(default, skip_serializing_if = "is_false")]
    granted_divine_shield: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    wisdom_casters: Vec<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    original_owner: Option<PlayerId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    nightmare_casters: Vec<PlayerId>,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    forest_deathrattles: u8,
    #[serde(default, skip_serializing_if = "is_false")]
    expires_this_turn: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    minimum_health_one: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    control_changed_this_turn: bool,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    health_bonus: u32,
    /// Negative permanent stat adjustment for Crazed Alchemist; silence clears it.
    #[serde(default, skip_serializing_if = "is_zero_count")]
    health_reduction: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    granted_charge: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    granted_taunt: bool,
    card: CardInstance,
    damage: u32,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    attack_bonus: u32,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    attack_reduction: u32,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    temporary_attack_bonus: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    immune_this_turn: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    set_max_health: Option<u32>,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    aura_attack_bonus: u32,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    aura_health_bonus: u32,
    /// Ancient Mage enchantment: public +Spell Damage on this minion. Silence
    /// clears it, and it stacks only through separate adjacent sources.
    #[serde(default, skip_serializing_if = "is_zero_count")]
    spell_damage_bonus: u32,
    attacks: u8,
    summoned_turn: u32,
    // Public entering order, only advanced under deathrattle-era semantics.
    #[serde(default, skip_serializing_if = "is_zero_count")]
    play_order: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    divine_shield: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    frozen: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    silenced: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    stealth: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    concealed_until: Option<PlayerId>,
}
fn is_false(value: &bool) -> bool {
    !value
}
fn is_zero_u8(value: &u8) -> bool {
    *value == 0
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Weapon {
    #[serde(default, skip_serializing_if = "is_zero_count")]
    upgrades: u32,
    card: CardInstance,
    durability: u8,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    attack_loss: u32,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    play_order: u32,
}
/// A deathrattle queued by something other than a dying minion (a weapon that
/// just left play). It joins the next Death Phase ordered by play order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PendingRattle {
    order: u32,
    owner: PlayerId,
    effects: Vec<EffectOp>,
    /// The card that owns the queued deathrattle, captured when it was queued
    /// so the log can blame it instead of saying "an unknown effect". The queue
    /// is empty in every state that can be digested or saved (a Death Phase
    /// drains it inside the action that filled it), so this field never appears
    /// in serialized state and old digests keep their exact bytes; a queued
    /// entry written before the field existed still parses as `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    card: Option<CardId>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Player {
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    overload_pending: u8,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    overload_locked: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hero_card_id: Option<CardId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hero_power_override: Option<CardId>,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    shadowform_rank: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    secrets: Vec<Secret>,
    #[serde(default, skip_serializing_if = "is_false")]
    commanding_shout: bool,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    hero_attack_bonus: u32,
    class: Class,
    health: i32,
    armor: u32,
    mana: u8,
    max_mana: u8,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    minions_played_this_turn: u8,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    cards_played_this_turn: u32,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    spell_tax: u8,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    next_spell_discount: u8,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pending_head_cracks: u8,
    fatigue: u32,
    power_used: bool,
    hero_attacks: u8,
    mulligan_done: bool,
    deck: Vec<CardInstance>,
    hand: Vec<CardInstance>,
    board: Vec<Minion>,
    weapon: Option<Weapon>,
    graveyard: Vec<CardInstance>,
    #[serde(default, skip_serializing_if = "is_false")]
    frozen: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    next_secret_free: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    spells_free_this_turn: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    spells_free_next_turn: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    immune: bool,
}
impl Player {
    fn new(class: Class, deck: Vec<CardInstance>) -> Self {
        Self {
            overload_pending: 0,
            overload_locked: 0,
            hero_card_id: None,
            hero_power_override: None,
            shadowform_rank: 0,
            secrets: Vec::new(),
            commanding_shout: false,
            hero_attack_bonus: 0,
            class,
            health: 30,
            armor: 0,
            mana: 0,
            max_mana: 0,
            minions_played_this_turn: 0,
            cards_played_this_turn: 0,
            spell_tax: 0,
            next_spell_discount: 0,
            pending_head_cracks: 0,
            fatigue: 0,
            power_used: false,
            hero_attacks: 0,
            mulligan_done: false,
            deck,
            hand: vec![],
            board: vec![],
            weapon: None,
            graveyard: vec![],
            frozen: false,
            next_secret_free: false,
            spells_free_this_turn: false,
            spells_free_next_turn: false,
            immune: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Secret {
    card: CardInstance,
    play_order: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    shrink: BTreeMap<EntityId, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    bolvar: BTreeMap<EntityId, u32>,
    revision: u64,
    phase: Phase,
    active: PlayerId,
    first: PlayerId,
    turn: u32,
    players: [Player; 2],
    rng: Rng,
    next_entity: u32,
    outcome: Option<Outcome>,
    handles: [BTreeMap<EntityId, EntityHandle>; 2],
    next_handle: [u32; 2],
    #[serde(default, skip_serializing_if = "is_zero_count")]
    minions_died_this_turn: u32,
    #[serde(default, skip_serializing_if = "is_zero_count")]
    next_play_order: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending_rattles: Vec<PendingRattle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending_shout_summons: Vec<EntityId>,
    /// v73: "whenever you play a card, summon" waits until the played card has
    /// entered its zone, so a full board counts the played minion itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending_play_summons: Vec<(PlayerId, CardId)>,
    /// Only the deck owner may see or choose these detached cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending_tracking: Option<(PlayerId, Vec<CardInstance>)>,
    /// Transient combat window: never persisted or exposed as an all-turn status.
    #[serde(skip)]
    longbow_attack_window: Option<PlayerId>,
    /// Death Event Cache (advanced rulebook DEC1): the card each dying minion
    /// was when it died, for the whole match. Entries are never removed, and a
    /// card that reached the graveyard without dying is never added. Only the
    /// level that can read it (26+) records it, so older states stay identical.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    death_event_cache: BTreeSet<CardId>,
    /// Death events in creation order (advanced rulebook DEC1/DEC2): the card
    /// that died, whose it was, and the turn it died on. Only the level that
    /// can revive this turn's deaths (27+) records it, so older states stay
    /// identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    death_log: Vec<DeathRecord>,
}
/// A recorded death. Unlike the cache set this keeps duplicates and order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct DeathRecord {
    turn: u32,
    owner: PlayerId,
    card: CardId,
}
fn is_zero_count(count: &u32) -> bool {
    *count == 0
}
/// Remaining health for the log. It never reads below zero: a lethal hit
/// reports exactly zero rather than the amount of overkill.
fn remaining_health(max: u32, damage: u32) -> i32 {
    max.saturating_sub(damage) as i32
}
/// One deathrattle waiting for the Death Phase: public play order, owner, the
/// captured effects, the board slot it resolves from, and the card that owns it
/// when that card is still known locally (a weapon that left play is not).
type QueuedRattle = (u32, PlayerId, Vec<EffectOp>, usize, Option<CardId>);
#[derive(Clone)]
pub struct Game {
    content: Arc<ContentCatalog>,
    state: State,
}

// Avoid accidental secret-state dumps in ordinary application logs.
impl std::fmt::Debug for Game {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Game")
            .field("release", self.content.identity())
            .field("revision", &self.state.revision)
            .field("phase", &self.state.phase)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InternalTarget {
    Hero(PlayerId),
    Minion(EntityId),
}
#[derive(Clone, Debug)]
enum Event {
    Discarded(PlayerId, CardId, u32),
    HeroReplaced(PlayerId, CardId, CardId),
    HeroDestroyed(PlayerId, CardId),
    SecretRevealed(PlayerId, CardId),
    SecretDestroyed(PlayerId, CardId),
    // Keyword events name the body they hit with its card, resolved while the
    // body is still in play: projection happens after the action fully
    // resolves, when a body that died is already gone.
    TauntGained(InternalTarget, Option<CardId>),
    ChargeGained(InternalTarget, Option<CardId>),
    AttackGained(InternalTarget, u8, Option<CardId>),
    Revealed(InternalTarget, Option<CardId>),
    Transformed(PlayerId, CardId, CardId),
    ControlChanged(PlayerId, PlayerId, CardId),
    Silenced(InternalTarget, Option<CardId>),
    Frozen(InternalTarget, Option<CardId>),
    Thawed(InternalTarget, Option<CardId>),
    // The second field is the card, the third the hit the shield swallowed.
    // A shield removed without a hit (Blood Knight) carries `None`: nothing was
    // absorbed, so there is no number to show.
    ShieldLost(InternalTarget, Option<CardId>, Option<u32>),
    Created(PlayerId, CardId),
    CopiedSpell(PlayerId, CardId),
    CreationFailed(PlayerId),
    Returned(PlayerId, CardId),
    // The draw family carries the hand and deck size at the moment of the
    // draw. They are public counts, and a later snapshot would show wrong
    // numbers for an early line.
    Drawn(PlayerId, CardId, u32, u32),
    Burned(PlayerId, CardId, u32, u32),
    Mulligan(PlayerId, usize),
    /// A card played from hand. A minion carries the stats printed on the card
    /// (its body reports no `Summoned` when it is played from hand), captured
    /// at play time so a later buff or damage cannot be read back as the entry
    /// value. Spells, weapons and secrets carry `None`.
    Played(PlayerId, CardId, Option<u32>, Option<i32>),
    AttackRedirected {
        attacker: InternalTarget,
        original_defender: InternalTarget,
        defender: InternalTarget,
        attacker_card: Option<CardId>,
        defender_card: Option<CardId>,
        attacker_owner: PlayerId,
        defender_owner: PlayerId,
    },
    Attack {
        player: PlayerId,
        attacker: InternalTarget,
        defender: InternalTarget,
        attacker_card: Option<CardId>,
        defender_card: Option<CardId>,
    },
    /// The single damage emission point. Life numbers are captured here, where
    /// both the pre-hit total and the armor split are still known.
    Damage {
        source: Option<LogSource>,
        target: InternalTarget,
        target_card: Option<CardId>,
        target_owner: Option<PlayerId>,
        amount: u32,
        life_before: i32,
        life_after: i32,
        armor_absorbed: u32,
    },
    /// A hit that was stopped before it changed any life total: an immune hero
    /// or an Ice Block. It carries the original amount, so the log names what
    /// was stopped instead of dropping the source's hit entirely.
    Prevented {
        source: Option<LogSource>,
        target: InternalTarget,
        target_card: Option<CardId>,
        target_owner: Option<PlayerId>,
        amount: u32,
        cause: PreventCause,
    },
    HeroHealthSet(PlayerId, u8),
    Heal {
        source: Option<LogSource>,
        target: InternalTarget,
        target_card: Option<CardId>,
        target_owner: Option<PlayerId>,
        amount: u32,
        life_before: i32,
        life_after: i32,
    },
    Armor(PlayerId, u8),
    Died(PlayerId, CardId),
    // Stats as the body entered play, for the summon line.
    Summoned(PlayerId, CardId, Option<u32>, Option<i32>),
    WeaponBroken(PlayerId),
    WeaponEquipped(PlayerId, CardId),
    WeaponUpgraded(PlayerId),
    Power(PlayerId),
    Turn(PlayerId, u32),
    Finished(Outcome),
}

impl Game {
    pub fn new(content: Arc<ContentCatalog>, config: GameConfig) -> Result<Self, RuleError> {
        if semantics_for(&content).is_none() {
            return Err(RuleError::UnsupportedRules);
        }
        // Required generated card and class powers must be present and have matching kinds.
        if !content.card(&"GAME_005".into()).is_some_and(|c| {
            c.kind == CardKind::Spell && c.class == Class::Neutral && !c.collectible
        }) {
            return Err(RuleError::UnsupportedRules);
        }
        for class in config.classes {
            let Some(id) = power_card_id(class) else {
                return Err(RuleError::UnsupportedRules);
            };
            if !content.card(&id.into()).is_some_and(|c| {
                c.kind == CardKind::HeroPower && c.class == class && !c.collectible
            }) {
                return Err(RuleError::UnsupportedRules);
            }
        }
        for p in PlayerId::ALL {
            let i = p.index();
            if !inspect_deck(&content, config.classes[i], &config.decks[i]).is_empty() {
                return Err(RuleError::InvalidDeck);
            }
        }
        let mut rng = Rng::new(config.seed);
        let first = PlayerId::ALL[rng.below(2)];
        let mut next_entity = 1;
        let players = std::array::from_fn(|i| {
            let mut deck: Vec<_> = config.decks[i]
                .iter()
                .map(|card| {
                    let id = EntityId(next_entity);
                    next_entity += 1;
                    CardInstance {
                        cost_reduction: 0,
                        cost_increase: 0,
                        id,
                        card: card.clone(),
                    }
                })
                .collect();
            rng.shuffle(&mut deck);
            Player::new(config.classes[i], deck)
        });
        let mut game = Self {
            content,
            state: State {
                shrink: BTreeMap::new(),
                bolvar: BTreeMap::new(),
                revision: 0,
                phase: Phase::Mulligan,
                active: first,
                first,
                turn: 0,
                players,
                rng,
                next_entity,
                outcome: None,
                handles: std::array::from_fn(|_| BTreeMap::new()),
                next_handle: [1, 1],
                minions_died_this_turn: 0,
                next_play_order: 0,
                pending_rattles: Vec::new(),
                pending_shout_summons: vec![],
                pending_play_summons: Vec::new(),
                pending_tracking: None,
                longbow_attack_window: None,
                death_event_cache: BTreeSet::new(),
                death_log: Vec::new(),
            },
        };
        let mut events = vec![];
        for p in PlayerId::ALL {
            for _ in 0..if p == first { 3 } else { 4 } {
                game.draw(p, &mut events);
            }
        }
        game.refresh_handles();
        Ok(game)
    }
    fn p(&self, p: PlayerId) -> &Player {
        &self.state.players[p.index()]
    }
    fn pm(&mut self, p: PlayerId) -> &mut Player {
        &mut self.state.players[p.index()]
    }
    fn def(&self, id: &CardId) -> &CardDef {
        self.content.card(id).expect("validated immutable catalog")
    }
    fn power(&self, p: PlayerId) -> &CardDef {
        if self.warlock_rules() {
            if let Some(id) = &self.p(p).hero_power_override {
                return self.def(id);
            }
        }
        let id = match if self.priest_rules() {
            self.p(p).shadowform_rank
        } else {
            0
        } {
            1 => "EX1_625t",
            2 => "EX1_625t2",
            _ => power_card_id(self.p(p).class).expect("playable class has a power"),
        };
        self.def(&CardId::from(id))
    }
    pub fn revision(&self) -> String {
        self.state.revision.to_string()
    }
    pub fn outcome(&self) -> Option<Outcome> {
        self.state.outcome
    }
    pub fn phase(&self) -> Phase {
        self.state.phase
    }
    pub fn active_player(&self) -> PlayerId {
        self.state.active
    }
    fn handle(&self, viewer: PlayerId, id: EntityId) -> EntityHandle {
        self.state.handles[viewer.index()][&id]
    }
    fn resolve(&self, viewer: PlayerId, handle: EntityHandle) -> Option<EntityId> {
        self.state.handles[viewer.index()]
            .iter()
            .find_map(|(id, h)| (*h == handle).then_some(*id))
    }
    fn internal_target(&self, viewer: PlayerId, target: Target) -> Option<InternalTarget> {
        match target {
            Target::Hero(p) => Some(InternalTarget::Hero(p)),
            Target::Minion(h) => self
                .resolve(viewer, h)
                .filter(|id| self.locate(*id).is_some())
                .map(InternalTarget::Minion),
        }
    }
    fn locate(&self, id: EntityId) -> Option<(PlayerId, usize)> {
        PlayerId::ALL.into_iter().find_map(|p| {
            self.p(p)
                .board
                .iter()
                .position(|m| m.card.id == id)
                .map(|i| (p, i))
        })
    }
    /// Attack and health a body shows once the board's auras are applied.
    /// The Summoned event reports these rather than the raw numbers written
    /// when the body entered play, so a body that enters under an active aura
    /// (Raid Leader, Stormwind Champion, Dire Wolf Alpha) does not read as its
    /// bare card stats. Recomputing here is invisible outside the event: auras
    /// are pure functions of the public boards, and the checkpoint that follows
    /// the summon recomputes them anyway.
    fn summon_stats_with_auras(&mut self, id: EntityId) -> (Option<u32>, Option<i32>) {
        self.recompute_auras();
        self.summon_stats(id)
    }
    /// Attack and remaining health of a body that just entered play.
    fn summon_stats(&self, id: EntityId) -> (Option<u32>, Option<i32>) {
        self.locate(id).map_or((None, None), |(p, i)| {
            let m = &self.p(p).board[i];
            (
                Some(self.minion_attack(m)),
                Some(self.minion_max_health(m) as i32),
            )
        })
    }
    /// The card standing behind a target, captured while the body is still in
    /// play. Log projection runs after the whole action has resolved, so this
    /// must be read at emission time, not later.
    fn card_of_target(&self, target: InternalTarget) -> Option<CardId> {
        match target {
            InternalTarget::Hero(_) => None,
            InternalTarget::Minion(id) => self
                .locate(id)
                .map(|(p, i)| self.p(p).board[i].card.card.clone()),
        }
    }
    /// Who controls the target at the moment of the event: a hero is its own
    /// player, a body is whoever currently holds it. Captured at emission, like
    /// `card_of_target`, because a body that dies later has no controller.
    fn owner_of_target(&self, target: InternalTarget) -> Option<PlayerId> {
        match target {
            InternalTarget::Hero(p) => Some(p),
            InternalTarget::Minion(id) => self.locate(id).map(|(p, _)| p),
        }
    }
    fn refresh_handles(&mut self) {
        for viewer in PlayerId::ALL {
            // Only visible zones, in player-visible order; never walk hidden decks.
            let visible: Vec<_> = self
                .state
                .pending_tracking
                .as_ref()
                .filter(|(owner, _)| *owner == viewer)
                .into_iter()
                .flat_map(|(_, cards)| cards.iter().map(|c| c.id))
                .chain(self.p(viewer).hand.iter().map(|c| c.id))
                .chain(
                    PlayerId::ALL
                        .into_iter()
                        .flat_map(|p| self.p(p).board.iter().map(|m| m.card.id)),
                )
                .collect();
            let i = viewer.index();
            self.state.handles[i].retain(|id, _| visible.contains(id));
            for id in visible {
                if !self.state.handles[i].contains_key(&id) {
                    let h = EntityHandle(self.state.next_handle[i]);
                    self.state.next_handle[i] += 1;
                    self.state.handles[i].insert(id, h);
                }
            }
        }
    }
    fn targets(&self, viewer: PlayerId) -> Vec<Target> {
        let mut targets = vec![Target::Hero(PlayerId::One), Target::Hero(PlayerId::Two)];
        if self.machine_count(viewer.other(), Workshop::DemonShield) > 0 {
            targets.retain(|t| *t != Target::Hero(viewer.other()));
        }
        for p in PlayerId::ALL {
            targets.extend(
                self.p(p)
                    .board
                    .iter()
                    .filter(|m| p == viewer || !m.stealth)
                    .map(|m| Target::Minion(self.handle(viewer, m.card.id))),
            );
        }
        targets
    }
    /// Target legality for one Choose One branch, computed from that branch
    /// alone. Content validation admits exactly three shapes: a minion-targeted
    /// branch (Wrath, Starfall's five damage, Keeper's silence), an untargeted
    /// one (Nourish, Starfall's sweep) and a character-targeted one that may
    /// name a hero (Keeper's two damage). Anything else stays unplayable instead
    /// of silently borrowing the parent card's targeting.
    fn effect_target_choices_for_branch(
        &self,
        branch: &game_model::ChoiceBranch,
        actor: PlayerId,
    ) -> Vec<Option<Target>> {
        let Some(targeting) = branch.targeting else {
            return vec![None];
        };
        self.targets(actor)
            .into_iter()
            .filter_map(|target| match target {
                // A hero is only ever a legal branch target for the
                // character-targeted shape; both heroes are always legal.
                Target::Hero(_) => {
                    (targeting.kind == TargetKind::Character).then_some(Some(target))
                }
                Target::Minion(handle) => {
                    let id = self.resolve(actor, handle)?;
                    let (owner, index) = self.locate(id)?;
                    if self.protected_neighbor(owner, index) {
                        return None;
                    }
                    let minion = &self.p(owner).board[index];

                    if minion.silenced
                        || !self
                            .def(&minion.card.card)
                            .keywords
                            .contains(&Keyword::Elusive)
                    {
                        Some(Some(target))
                    } else {
                        None
                    }
                }
            })
            .collect()
    }
    fn effect_target_choices(&self, def: &CardDef, actor: PlayerId) -> Vec<Option<Target>> {
        if self.rogue_rules() {
            if self.p(actor).weapon.is_none()
                && def.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::WeaponBurst | EffectOp::BuffWeapon { durability: 0, .. }
                    )
                })
            {
                return vec![];
            }
            if self.p(actor).cards_played_this_turn == 0
                && def.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::ComboReturnMinion | EffectOp::ComboDamage { base: 0, .. }
                    )
                })
            {
                return vec![None];
            }
        }
        if def.effects.contains(&EffectOp::DestroyRandomEnemyMinionAny)
            && self.p(actor.other()).board.is_empty()
        {
            return Vec::new();
        }
        if def.kind == CardKind::Spell
            && def.effects.iter().any(|e| {
                matches!(e, EffectOp::DamageRandomEnemyMinions {count,..}
            if self.p(actor.other()).board.len() < usize::from(*count))
            })
        {
            return Vec::new();
        }
        if def
            .effects
            .contains(&EffectOp::DestroyAllMinionsExceptRandomOne)
            && PlayerId::ALL
                .iter()
                .map(|p| self.p(*p).board.len())
                .sum::<usize>()
                < 2
        {
            return Vec::new();
        }
        if self.priest_rules()
            && def
                .effects
                .iter()
                .any(|e| matches!(e, EffectOp::SummonCopyEnemyDeckMinion { .. }))
            && self.p(actor).board.len() >= 7
        {
            return Vec::new();
        }
        let sniper = def.id.0 == "DS1h_292" && self.machine_count(actor, Workshop::Sniper) > 0;
        if self.workshop()
            && ((workshop::has(def, Workshop::Sabotage) && self.p(actor.other()).board.is_empty())
                || (workshop::has(def, Workshop::BouncingBlade)
                    && PlayerId::ALL.iter().all(|&p| self.p(p).board.is_empty())))
        {
            return vec![];
        }
        if !sniper && !def.needs_target() {
            return vec![None];
        }
        let mut targets = self.targets(actor);
        if self.workshop() {
            targets.retain(|t| self.workshop_target(actor, def, *t));
        }
        if self.rogue_rules() {
            self.rogue_targets(def, actor, &mut targets);
        }
        if self.priest_rules() {
            self.priest_targets(def, actor, &mut targets);
        }
        if self.warlock_rules() {
            self.warlock_targets(def, actor, &mut targets);
            if self.shaman_rules() {
                self.shaman_targets(def, actor, &mut targets);
            }
        }
        if def.effects.iter().any(|e| {
            matches!(
                e,
                EffectOp::GiveDivineShield {
                    friendly_only: true
                }
            )
        }) {
            targets.retain(|t| matches!(t, Target::Minion(h) if self.resolve(actor,*h).and_then(|id|self.locate(id)).is_some_and(|(p,_)|p==actor)));
        }
        if def.effects.iter().any(|e| {
            matches!(
                e,
                EffectOp::SetMinionAttack {
                    enemy_only: true,
                    ..
                }
            )
        }) {
            targets.retain(|t| matches!(t, Target::Minion(h) if self.resolve(actor,*h).and_then(|id|self.locate(id)).is_some_and(|(p,_)|p==actor.other())));
        }
        if def.effects.iter().any(|e| {
            matches!(
                e,
                EffectOp::GainAttackAndCharge { .. }
                    | EffectOp::BuffFriendlyMinion { .. }
                    | EffectOp::ReturnOtherFriendlyMinionToHand
            )
        }) {
            targets.retain(|t| match t {
                Target::Minion(h) => self
                    .resolve(actor, *h)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(p, _)| p == actor),
                Target::Hero(_) => false,
            });
        }
        if def
            .effects
            .iter()
            .any(|e| matches!(e, EffectOp::BuffDamagedMinion { .. }))
        {
            targets.retain(|t| match t {
                Target::Minion(h) => self
                    .resolve(actor, *h)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(p, i)| self.p(p).board[i].damage > 0),
                Target::Hero(_) => false,
            });
        }
        if let Some(attack) = def.effects.iter().find_map(|e| {
            if let EffectOp::DestroyMinionWithAttackAtLeast { attack } = e {
                Some(*attack)
            } else {
                None
            }
        }) {
            targets.retain(|t| match t {
                Target::Minion(h) => self
                    .resolve(actor, *h)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(p, i)| {
                        self.minion_attack(&self.p(p).board[i]) >= u32::from(attack)
                    }),
                Target::Hero(_) => false,
            });
        }
        if def
            .effects
            .iter()
            .any(|e| matches!(e, EffectOp::DestroyMurlocAndGainStats { .. }))
        {
            targets.retain(|t| match t {
                Target::Minion(h) => self
                    .resolve(actor, *h)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(p, i)| {
                        self.def(&self.p(p).board[i].card.card).race == Some(Race::Murloc)
                    }),
                Target::Hero(_) => false,
            });
        }
        if def
            .effects
            .iter()
            .any(|e| matches!(e, EffectOp::SwipeEnemyCharacters { .. }))
        {
            targets.retain(|t| match t {
                Target::Hero(owner) => *owner == actor.other(),
                Target::Minion(handle) => self
                    .resolve(actor, *handle)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(owner, _)| owner == actor.other()),
            });
        }
        if def
            .effects
            .iter()
            .any(|e| matches!(e, EffectOp::GiveBeastAttackAndImmuneThisTurn { .. }))
        {
            targets.retain(|t| match t {
                Target::Minion(h) => self
                    .resolve(actor, *h)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(owner, index)| {
                        self.def(&self.p(owner).board[index].card.card).race == Some(Race::Beast)
                    }),
                Target::Hero(_) => false,
            });
        }
        if def
            .effects
            .iter()
            .any(|e| matches!(e, EffectOp::BuffFriendlyBeastAndTaunt { .. }))
        {
            targets.retain(|t| match t {
                Target::Minion(h) => self
                    .resolve(actor, *h)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(owner, index)| {
                        owner == actor
                            && self.def(&self.p(owner).board[index].card.card).race
                                == Some(Race::Beast)
                    }),
                Target::Hero(_) => false,
            });
        }
        if def.effects.contains(&EffectOp::DestroyEnemyTauntMinion) {
            targets.retain(|t| match t {
                Target::Minion(h) => self
                    .resolve(actor, *h)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(p, i)| {
                        p == actor.other() && self.minion_taunt(&self.p(p).board[i])
                    }),
                Target::Hero(_) => false,
            });
        }
        if def.effects.contains(&EffectOp::DestroyDamagedEnemyMinion) {
            targets.retain(|target| match target {
                Target::Minion(handle) => self
                    .resolve(actor, *handle)
                    .and_then(|id| self.locate(id))
                    .is_some_and(|(owner, index)| {
                        owner == actor.other() && self.p(owner).board[index].damage > 0
                    }),
                Target::Hero(_) => false,
            });
        }
        if matches!(def.kind, CardKind::Spell | CardKind::HeroPower) {
            targets.retain(|t| match t {
                Target::Hero(_) => true,
                Target::Minion(handle) => {
                    let id = self.resolve(actor, *handle).expect("visible target");
                    let (owner, index) = self.locate(id).expect("board target");
                    let minion = &self.p(owner).board[index];
                    minion.silenced
                        || !self
                            .def(&minion.card.card)
                            .keywords
                            .contains(&Keyword::Elusive)
                }
            });
        }
        if sniper {
            return targets
                .into_iter()
                .filter(|t| *t != Target::Hero(actor))
                .map(Some)
                .collect();
        }
        Self::target_choices(def, &targets)
    }
    fn minion_max_health(&self, m: &Minion) -> u32 {
        if self.priest_rules() {
            let base = m.set_max_health.map(u64::from).unwrap_or_else(|| {
                (u64::from(self.def(&m.card.card).health) + u64::from(m.health_bonus))
                    .saturating_sub(u64::from(m.health_reduction))
            });
            return (base + u64::from(m.aura_health_bonus)).min(u64::from(PRIEST_MAX_HEALTH))
                as u32;
        }
        m.set_max_health.unwrap_or_else(|| {
            (u32::from(self.def(&m.card.card).health) + m.health_bonus)
                .saturating_sub(m.health_reduction)
        }) + m.aura_health_bonus
    }
    /// Recomputes static auras from the current public boards. Auras are not
    /// stored enchantments: they disappear when the source dies, is silenced,
    /// or loses adjacency, and they do not apply to a silenced recipient.
    fn recompute_auras(&mut self) {
        for p in PlayerId::ALL {
            let sources: Vec<(usize, u8, u8, u8, bool)> = self
                .p(p)
                .board
                .iter()
                .enumerate()
                .map(|(index, m)| {
                    let def = self.def(&m.card.card);
                    (
                        index,
                        def.friendly_other_attack_aura,
                        def.friendly_other_health_aura,
                        def.adjacent_attack_aura,
                        m.silenced,
                    )
                })
                .collect();
            let len = self.p(p).board.len();
            for index in 0..len {
                let silenced = self.p(p).board[index].silenced;
                let mut attack = 0u32;
                let mut health = 0u32;
                if !silenced {
                    for (source, other_attack, other_health, adjacent_attack, source_silenced) in
                        &sources
                    {
                        if *source == index || *source_silenced {
                            continue;
                        }
                        attack += u32::from(*other_attack);
                        health += u32::from(*other_health);
                        if *adjacent_attack > 0 && (*source + 1 == index || index + 1 == *source) {
                            attack += u32::from(*adjacent_attack);
                        }
                    }
                }
                let m = &mut self.pm(p).board[index];
                m.aura_attack_bonus = attack;
                m.aura_health_bonus = health;
            }
        }
        if !rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 88)
        {
            return;
        }
        let sources: Vec<_> = PlayerId::ALL
            .iter()
            .flat_map(|owner| {
                self.p(*owner).board.iter().filter_map(|minion| {
                    let def = self.def(&minion.card.card);
                    if minion.silenced
                        || minion.damage >= self.minion_max_health(minion)
                        || (def.race_other_attack_aura == 0 && def.race_other_health_aura == 0)
                    {
                        None
                    } else {
                        Some((
                            *owner,
                            minion.card.id,
                            def.race,
                            def.race_other_attack_aura,
                            def.race_other_health_aura,
                            def.race_other_friendly_only,
                        ))
                    }
                })
            })
            .collect();
        for owner in PlayerId::ALL {
            let bonuses: Vec<_> = self
                .p(owner)
                .board
                .iter()
                .map(|target| {
                    let tribe = self.def(&target.card.card).race;
                    if target.silenced
                        && tribe == Some(Race::Beast)
                        && rules_profile(&self.content.identity().ruleset_id)
                            .is_some_and(|(level, _)| level >= 106)
                    {
                        return (0, 0);
                    }
                    sources
                        .iter()
                        .filter(|(source_owner, id, race, _, _, friendly_only)| {
                            *id != target.card.id
                                && *race == tribe
                                && tribe.is_some()
                                && (!*friendly_only || *source_owner == owner)
                        })
                        .fold((0u32, 0u32), |(attack, health), (_, _, _, a, h, _)| {
                            (attack + u32::from(*a), health + u32::from(*h))
                        })
                })
                .collect();
            for (body, (attack, health)) in self.pm(owner).board.iter_mut().zip(bonuses) {
                body.aura_attack_bonus += attack;
                body.aura_health_bonus += health;
            }
        }
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 89)
        {
            let murlocs: Vec<_> = PlayerId::ALL
                .iter()
                .flat_map(|p| {
                    self.p(*p)
                        .board
                        .iter()
                        .filter(|m| self.def(&m.card.card).race == Some(Race::Murloc))
                        .map(|m| m.card.id)
                })
                .collect();
            for owner in PlayerId::ALL {
                let bonuses: Vec<_> = self
                    .p(owner)
                    .board
                    .iter()
                    .map(|m| {
                        let def = self.def(&m.card.card);
                        if m.silenced {
                            0
                        } else {
                            u32::from(def.murloc_other_attack_aura)
                                * murlocs.iter().filter(|id| **id != m.card.id).count() as u32
                        }
                    })
                    .collect();
                for (m, attack) in self.pm(owner).board.iter_mut().zip(bonuses) {
                    m.aura_attack_bonus += attack;
                }
            }
        }
    }
    fn minion_windfury(&self, m: &Minion) -> bool {
        let def = self.def(&m.card.card);
        m.granted_windfury
            || (!m.silenced
                && (def.keywords.contains(&Keyword::Windfury)
                    || (def.damaged_windfury && m.damage > 0)))
    }
    fn minion_taunt(&self, m: &Minion) -> bool {
        m.granted_taunt
            || (!m.silenced && self.def(&m.card.card).keywords.contains(&Keyword::Taunt))
    }
    fn minion_charge(&self, owner: PlayerId, m: &Minion) -> bool {
        let keywords = &self.def(&m.card.card).keywords;
        m.granted_charge
            || (self.priest_rules() && !m.temporary_control.is_empty())
            || (rules_profile(&self.content.identity().ruleset_id)
                .is_some_and(|(level, _)| level >= 108)
                && !m.silenced
                && self.def(&m.card.card).race == Some(Race::Beast)
                && self.p(owner).board.iter().any(|source| {
                    !source.silenced
                        && source.damage < self.minion_max_health(source)
                        && self.def(&source.card.card).friendly_beast_charge_aura
                }))
            || (!m.silenced
                && (keywords.contains(&Keyword::Charge)
                    || (keywords.contains(&Keyword::ChargeWhileWeapon)
                        && self.p(owner).weapon.is_some())))
    }
    fn ready(&self, owner: PlayerId, m: &Minion) -> bool {
        self.state.phase == Phase::Playing
            && (m.silenced
                || !self
                    .def(&m.card.card)
                    .keywords
                    .contains(&Keyword::CantAttack))
            && self.state.active == owner
            && m.attacks
                < if self.workshop() && self.live_ability(m, Workshop::MegaWindfury) {
                    4
                } else if self.minion_windfury(m) {
                    2
                } else {
                    1
                }
            && !m.frozen
            && self.minion_attack(m) > 0
            && ((m.summoned_turn < self.state.turn && !m.control_changed_this_turn)
                || self.minion_charge(owner, m))
    }
    fn target_choices(def: &CardDef, targets: &[Target]) -> Vec<Option<Target>> {
        if !def.needs_target() {
            return vec![None];
        }
        let targeting = def.targeting.unwrap_or(Targeting {
            kind: TargetKind::Character,
            requirement: TargetRequirement::Required,
        });
        let choices: Vec<_> = targets
            .iter()
            .copied()
            .filter(|t| match targeting.kind {
                TargetKind::Character | TargetKind::DemonCharacter => true,
                TargetKind::Hero => matches!(t, Target::Hero(_)),
                TargetKind::Minion => matches!(t, Target::Minion(_)),
            })
            .map(Some)
            .collect();
        if choices.is_empty() && targeting.requirement == TargetRequirement::IfAvailable {
            vec![None]
        } else {
            choices
        }
    }
    fn candidates(&self, actor: PlayerId) -> Vec<Action> {
        if self.state.phase == Phase::Finished {
            return vec![];
        }
        let mut actions = vec![Action::Concede];
        if let Some((owner, cards)) = &self.state.pending_tracking {
            if *owner == actor {
                actions.extend(cards.iter().map(|c| Action::ChooseTracking {
                    card: self.handle(actor, c.id),
                }));
            }
            return actions;
        }
        let p = self.p(actor);
        if self.state.phase == Phase::Mulligan {
            if !p.mulligan_done {
                for mask in 0..(1usize << p.hand.len()) {
                    actions.push(Action::Mulligan {
                        cards: p
                            .hand
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| mask & (1 << i) != 0)
                            .map(|(_, c)| self.handle(actor, c.id))
                            .collect(),
                    });
                }
            }
            return actions;
        }
        if self.state.active != actor {
            return actions;
        }
        for c in &p.hand {
            let def = self.def(&c.card);
            if matches!(def.kind, CardKind::Hero | CardKind::HeroPower) {
                continue;
            }
            if self.instance_cost(actor, c) > p.mana
                || (def.secret.is_some()
                    && (p.secrets.len() >= 5 || p.secrets.iter().any(|s| s.card.card == c.card)))
                || (def.kind == CardKind::Minion && p.board.len() >= 7)
                || (p.board.len() >= 7
                    && def.effects.iter().any(|e| {
                        matches!(
                            e,
                            EffectOp::SummonToken { .. }
                                | EffectOp::SummonExpiringToken { .. }
                                | EffectOp::SummonRandomCompanion { .. }
                        )
                    }))
            {
                continue;
            }
            // Enumerate each public branch before payment, with its own targeting.
            // A minion that carries branches still needs a board slot, so it
            // enumerates placements exactly like a branch-less minion.
            if !def.choices.is_empty() {
                let positions = if def.kind == CardKind::Minion {
                    (0..=p.board.len()).map(|i| Some(i as u8)).collect()
                } else {
                    vec![None]
                };
                for branch in &def.choices {
                    // A full board excludes only a summon branch; the buff branch
                    // remains legal (and an empty board still permits both).
                    if p.board.len() >= 7
                        && branch
                            .effects
                            .iter()
                            .any(|effect| matches!(effect, EffectOp::SummonToken { .. }))
                    {
                        continue;
                    }
                    let ts = self.effect_target_choices_for_branch(branch, actor);
                    for target in ts {
                        for position in &positions {
                            actions.push(Action::PlayCard {
                                card: self.handle(actor, c.id),
                                target,
                                position: *position,
                                choice: Some(branch.id.clone()),
                            });
                        }
                    }
                }
                continue;
            }
            // Enumerate before placing the battlecry source: it cannot target itself.
            let ts = self.effect_target_choices(def, actor);
            let positions = if def.kind == CardKind::Minion {
                (0..=p.board.len()).map(|i| Some(i as u8)).collect()
            } else {
                vec![None]
            };
            for target in ts {
                for position in &positions {
                    actions.push(Action::PlayCard {
                        card: self.handle(actor, c.id),
                        target,
                        position: *position,
                        choice: None,
                    });
                }
            }
        }
        let power = self.power(actor);
        if !p.power_used
            && p.mana >= power.cost
            && !(self.warlock_rules() && power.id.0 == "EX1_tk33" && p.board.len() >= 7)
        {
            for target in self.effect_target_choices(power, actor) {
                actions.push(Action::UseHeroPower { target });
            }
        }
        let taunts: Vec<_> = self
            .p(actor.other())
            .board
            .iter()
            .filter(|m| !m.stealth && self.minion_taunt(m))
            .map(|m| Target::Minion(self.handle(actor, m.card.id)))
            .collect();
        let defenders = if taunts.is_empty() {
            std::iter::once(Target::Hero(actor.other()))
                .filter(|_| self.machine_count(actor.other(), Workshop::DemonShield) == 0)
                .chain(
                    self.p(actor.other())
                        .board
                        .iter()
                        .filter(|m| !m.stealth)
                        .map(|m| Target::Minion(self.handle(actor, m.card.id))),
                )
                .collect()
        } else {
            taunts
        };
        let mut attackers: Vec<_> = p
            .board
            .iter()
            .filter(|m| self.ready(actor, m))
            .map(|m| Target::Minion(self.handle(actor, m.card.id)))
            .collect();
        if p.hero_attacks < self.hero_attack_limit(actor)
            && !p.frozen
            && self.attack_value(InternalTarget::Hero(actor)) > 0
        {
            attackers.push(Target::Hero(actor));
        }
        for attacker in attackers {
            for defender in &defenders {
                actions.push(Action::Attack {
                    attacker,
                    defender: *defender,
                });
            }
        }
        actions.push(Action::EndTurn);
        actions
    }
    pub fn legal_actions(&self, actor: PlayerId) -> Vec<LegalAction> {
        self.candidates(actor)
            .into_iter()
            .enumerate()
            .map(|(i, action)| LegalAction {
                action_id: i as u32,
                action,
            })
            .collect()
    }
    pub fn validate_action(&self, actor: PlayerId, action: &Action) -> Result<(), RuleError> {
        if self.state.phase == Phase::Finished {
            return Err(RuleError::Finished);
        }
        // The authoritative timer is outside the engine, so the timeout action
        // is not offered as a choice; only the session may submit it for the
        // currently active player during play.
        if matches!(action, Action::TurnTimeout) {
            return if self.state.phase == Phase::Playing && self.state.active == actor {
                Ok(())
            } else {
                Err(RuleError::InvalidAction)
            };
        }
        if self.candidates(actor).contains(action) {
            Ok(())
        } else {
            Err(RuleError::InvalidAction)
        }
    }
    /// Own deck multiset only. Never expose shuffled order or instance identifiers.
    pub fn deck_counts(&self, viewer: PlayerId) -> BTreeMap<CardId, usize> {
        let mut counts = BTreeMap::new();
        for card in &self.p(viewer).deck {
            *counts.entry(card.card.clone()).or_default() += 1;
        }
        counts
    }

    pub fn observe(&self, viewer: PlayerId) -> PlayerObservation {
        PlayerObservation {
            temporary_reductions: self
                .state
                .shrink
                .iter()
                .filter(|(id, _)| self.locate(**id).is_some())
                .map(|(&id, &n)| (self.handle(viewer, id), n))
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .collect(),
            hand_attack_bonuses: self
                .p(viewer)
                .hand
                .iter()
                .filter_map(|c| {
                    self.state
                        .bolvar
                        .get(&c.id)
                        .map(|&n| (self.handle(viewer, c.id), n))
                })
                .collect(),
            minions_died_this_turn: self.state.minions_died_this_turn,
            died_this_game: self.state.death_event_cache.iter().cloned().collect(),
            death_log: self
                .state
                .death_log
                .iter()
                .map(|record| DeathRecordView {
                    card: record.card.clone(),
                    owner: record.owner,
                    turn: record.turn,
                })
                .collect(),
            revision: self.revision(),
            viewer,
            release: self.content.identity().clone(),
            phase: self.state.phase,
            active_player: self.state.active,
            turn: self.state.turn,
            outcome: self.state.outcome,
            hand: self
                .p(viewer)
                .hand
                .iter()
                .map(|c| {
                    let d = self.def(&c.card);
                    CardView {
                        cost_reduction: c.cost_reduction,
                        cost_increase: c.cost_increase,
                        handle: self.handle(viewer, c.id),
                        card_id: c.card.clone(),
                        name: d.name.clone(),
                        cost: self.instance_cost(viewer, c),
                    }
                })
                .collect(),
            tracking_candidates: self
                .state
                .pending_tracking
                .as_ref()
                .filter(|(owner, _)| *owner == viewer)
                .map_or_else(Vec::new, |(_, cards)| {
                    cards
                        .iter()
                        .map(|c| {
                            let d = self.def(&c.card);
                            CardView {
                                cost_reduction: c.cost_reduction,
                                cost_increase: c.cost_increase,
                                handle: self.handle(viewer, c.id),
                                card_id: c.card.clone(),
                                name: d.name.clone(),
                                cost: self.instance_cost(viewer, c),
                            }
                        })
                        .collect()
                }),
            players: std::array::from_fn(|i| {
                let owner = PlayerId::ALL[i];
                let p = &self.state.players[i];
                PlayerView {
                    overload_pending: p.overload_pending,
                    overload_locked: p.overload_locked,
                    hero_card_id: self
                        .warlock_rules()
                        .then(|| p.hero_card_id.clone())
                        .flatten(),
                    hero_max_health: self.warlock_rules().then(|| self.hero_max_health(owner)),
                    hero_race: self.hero_race(owner),
                    hero_power_card_id: self.priest_rules().then(|| self.power(owner).id.clone()),
                    secrets: p
                        .secrets
                        .iter()
                        .map(|s| SecretView {
                            play_order: s.play_order,
                            card_id: (owner == viewer).then(|| s.card.card.clone()),
                        })
                        .collect(),
                    commanding_shout: p.commanding_shout,
                    hero_attack_bonus: p.hero_attack_bonus,
                    fatigue: p.fatigue,
                    spell_damage: self.spell_damage(owner),
                    class: p.class,
                    health: p.health,
                    armor: p.armor,
                    // An inactive player's unspent mana (including Coin/Innervate)
                    // cannot be used. Keep legacy replay state unchanged while
                    // projecting the actual available mana to UI and AI.
                    mana: if self.state.phase == Phase::Playing && owner != self.state.active {
                        0
                    } else {
                        p.mana
                    },
                    max_mana: p.max_mana,
                    minions_played_this_turn: p.minions_played_this_turn,
                    cards_played_this_turn: p.cards_played_this_turn,
                    spell_tax: p.spell_tax,
                    next_spell_discount: p.next_spell_discount,
                    pending_head_cracks: p.pending_head_cracks,
                    hand_count: p.hand.len(),
                    deck_count: p.deck.len(),
                    power_used: p.power_used,
                    next_secret_free: p.next_secret_free,
                    spells_free_this_turn: p.spells_free_this_turn,
                    spells_free_next_turn: p.spells_free_next_turn,
                    immune: p.immune || self.machine_count(owner, Workshop::DemonShield) > 0,
                    frozen: p.frozen,
                    hero_attacks_used: p.hero_attacks,
                    weapon: p.weapon.as_ref().map(|w| WeaponView {
                        upgrades: w.upgrades,
                        attack_deficit: w
                            .attack_loss
                            .saturating_sub(u32::from(self.def(&w.card.card).attack) + w.upgrades),
                        card_id: w.card.card.clone(),
                        attack: self.weapon_attack(owner, w),
                        durability: w.durability,
                        play_order: w.play_order,
                    }),
                    board: p
                        .board
                        .iter()
                        .map(|m| {
                            let d = self.def(&m.card.card);
                            MinionView {
                                temporary_control: m.temporary_control.clone(),
                                granted_divine_shield: m.granted_divine_shield,
                                wisdom_casters: m.wisdom_casters.clone(),
                                marked_attack_bonus: self.paladin_rules().then_some(m.attack_bonus),
                                marked_attack_reduction: self
                                    .paladin_rules()
                                    .then_some(m.attack_reduction),
                                cost_reduction: m.card.cost_reduction,
                                cost_increase: m.card.cost_increase,
                                original_owner: m.original_owner,
                                corruption_casters: m.corruption_casters.clone(),
                                nightmare_casters: m.nightmare_casters.clone(),
                                granted_windfury: m.granted_windfury,
                                copy_at_end: m.copy_at_end,
                                ancestral_spirits: m.ancestral_spirits,
                                forest_deathrattles: m.forest_deathrattles,
                                expires_this_turn: m.expires_this_turn,
                                poisonous: !m.silenced && d.keywords.contains(&Keyword::Poisonous),
                                play_order: m.play_order,
                                handle: self.handle(viewer, m.card.id),
                                card_id: m.card.card.clone(),
                                name: d.name.clone(),
                                attack: self.minion_attack(m),
                                temporary_attack_bonus: m.temporary_attack_bonus,
                                immune_this_turn: m.immune_this_turn,
                                set_max_health: m.set_max_health,
                                marked_health_bonus: (self.priest_rules()
                                    || m.set_max_health.is_some())
                                .then_some(m.health_bonus),
                                marked_health_reduction: (self.priest_rules()
                                    || m.set_max_health.is_some())
                                .then_some(m.health_reduction),
                                aura_attack_bonus: m.aura_attack_bonus,
                                aura_health_bonus: m.aura_health_bonus,
                                health: if self.priest_rules() {
                                    (i64::from(self.minion_max_health(m)) - i64::from(m.damage))
                                        .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                                        as i32
                                } else {
                                    self.minion_max_health(m) as i32 - m.damage as i32
                                },
                                max_health: self.minion_max_health(m),
                                minimum_health_one: m.minimum_health_one,
                                granted_charge: m.granted_charge,
                                granted_taunt: m.granted_taunt,
                                control_changed_this_turn: m.control_changed_this_turn,
                                taunt: self.minion_taunt(m),
                                windfury: self.minion_windfury(m),
                                stealth: m.stealth,
                                concealed_until: m.concealed_until,
                                elusive: !m.silenced && d.keywords.contains(&Keyword::Elusive),
                                spell_damage: if m.silenced {
                                    0
                                } else {
                                    (u32::from(d.spell_damage) + m.spell_damage_bonus).min(255)
                                        as u8
                                },
                                divine_shield: m.divine_shield,
                                frozen: m.frozen,
                                silenced: m.silenced,
                                attacks_used: m.attacks,
                                summoned_this_turn: m.summoned_turn == self.state.turn,
                                summoning_sick: (m.summoned_turn == self.state.turn
                                    || m.control_changed_this_turn)
                                    && !self.minion_charge(owner, m),
                                can_attack: self.ready(owner, m),
                            }
                        })
                        .collect(),
                }
            }),
            legal_actions: self.legal_actions(viewer),
        }
    }
    pub fn apply(
        &mut self,
        actor: PlayerId,
        request: ActionRequest,
    ) -> Result<Transition, RuleError> {
        Ok(self.apply_for_both(actor, request)?[actor.index()].clone())
    }

    /// Project the same committed facts independently for each player.
    /// Callers must deliver only the bound player's result.
    pub fn apply_for_both(
        &mut self,
        actor: PlayerId,
        request: ActionRequest,
    ) -> Result<[Transition; 2], RuleError> {
        if request.expected_revision != self.revision() {
            return Err(RuleError::StaleRevision);
        }
        self.validate_action(actor, &request.action)?;
        // Clone/commit gives transactional errors now; optimize only with evidence.
        let mut staged = self.clone();
        let old_handles = staged.state.handles.clone();
        let mut events = vec![];
        staged.execute(actor, request.action, &mut events);
        // Every action drains the deathrattle queue it fills: a checkpoint runs
        // inside each effect and at the end of each branch. A queued element
        // that survived an action would enter the serialized state and change
        // the summary of an otherwise identical match, so this is an invariant,
        // not a suggestion. Debug builds (every engine test) enforce it.
        debug_assert!(
            staged.state.pending_rattles.is_empty(),
            "an action ended with a pending deathrattle queue: {:?}",
            staged.state.pending_rattles
        );
        staged.state.revision += 1;
        staged.refresh_handles();
        let transitions = PlayerId::ALL.map(|viewer| {
            // A minion that enters and leaves play inside one action exists in no
            // observation, so its events get a viewer-local synthetic handle from
            // a reserved range instead of leaking its internal entity id.
            let mut synthetic = BTreeMap::new();
            let mut next_synthetic = 1_000_000u32;
            Transition {
                revision: staged.revision(),
                events: events
                    .iter()
                    .map(|e| {
                        staged.project_event(
                            e,
                            viewer,
                            &old_handles,
                            &mut synthetic,
                            &mut next_synthetic,
                        )
                    })
                    .collect(),
                observation: staged.observe(viewer),
            }
        });
        *self = staged;
        Ok(transitions)
    }
    fn execute(&mut self, actor: PlayerId, action: Action, events: &mut Vec<Event>) {
        match action {
            Action::Concede => self.finish(Outcome::Winner(actor.other()), events),
            Action::ChooseTracking { card } => {
                let (owner, mut cards) = self
                    .state
                    .pending_tracking
                    .take()
                    .expect("validated pending tracking");
                debug_assert_eq!(owner, actor);
                let index = cards
                    .iter()
                    .position(|c| self.handle(actor, c.id) == card)
                    .expect("validated candidate");
                let chosen = cards.remove(index);
                self.pm(actor).graveyard.extend(cards);
                if self.p(actor).hand.len() >= 10 {
                    // Private inspected cards must not appear in the opponent burn log.
                    self.pm(actor).graveyard.push(chosen);
                } else {
                    events.push(self.drawn_event(actor, chosen.card.clone()));
                    self.pm(actor).hand.push(chosen);
                }
            }
            Action::Mulligan { cards } => {
                let ids: Vec<_> = cards
                    .iter()
                    .map(|h| self.resolve(actor, *h).unwrap())
                    .collect();
                let mut rejected = vec![];
                // Preserve hand slots; replacement draws happen before returned cards reenter deck.
                for id in &ids {
                    let index = self.p(actor).hand.iter().position(|c| c.id == *id).unwrap();
                    let replacement = self
                        .pm(actor)
                        .deck
                        .pop()
                        .expect("initial deck has replacements");
                    let old = std::mem::replace(&mut self.pm(actor).hand[index], replacement);
                    rejected.push(old);
                }
                self.pm(actor).deck.extend(rejected);
                if !ids.is_empty() {
                    // Borrow separate state fields without exposing the RNG outside engine.
                    let i = actor.index();
                    self.state.rng.shuffle(&mut self.state.players[i].deck);
                }
                self.pm(actor).mulligan_done = true;
                events.push(Event::Mulligan(actor, ids.len()));
                if self.state.players.iter().all(|p| p.mulligan_done) {
                    let second = self.state.first.other();
                    let id = EntityId(self.state.next_entity);
                    self.state.next_entity += 1;
                    self.pm(second).hand.push(CardInstance {
                        cost_reduction: 0,
                        cost_increase: 0,
                        id,
                        card: "GAME_005".into(),
                    });
                    self.state.phase = Phase::Playing;
                    self.start_turn(self.state.first, events);
                }
            }
            Action::PlayCard {
                card,
                target,
                position,
                choice,
            } => {
                let id = self.resolve(actor, card).unwrap();
                let index = self.p(actor).hand.iter().position(|c| c.id == id).unwrap();
                let def = self.def(&self.p(actor).hand[index].card).clone();
                // Snapshot payment while the played card is still in hand.
                // Existing reductions do not depend on hand size.
                let paid = self.instance_cost(actor, &self.p(actor).hand[index]);
                let mut card = self.pm(actor).hand.remove(index);
                // The 4944 Claw archive has two actual minion form IDs. Adopt the
                // selected form on this same hand entity before board insertion:
                // no second summon, transform event, or new turn age. The played
                // card log remains the collectible mother.
                if def.id.0 == "EX1_165"
                    && (self.content.identity().ruleset_id == "classic-slice-rules-v92"
                        || game_model::classic_rules_level(&self.content.identity().ruleset_id)
                            >= 95)
                {
                    card.card = match choice.as_ref().expect("validated choice").0.as_str() {
                        "EX1_165a" => "EX1_165t1".into(),
                        "EX1_165b" => "EX1_165t2".into(),
                        _ => unreachable!("validated branch"),
                    };
                }
                let mut chosen = target.map(|t| self.internal_target(actor, t).unwrap());
                self.pm(actor).mana -= paid;
                if self.rogue_rules() {
                    let p = self.pm(actor);
                    p.cards_played_this_turn = p.cards_played_this_turn.saturating_add(1);
                    if def.kind == CardKind::Spell {
                        p.next_spell_discount = 0
                    }
                }
                if def.kind == CardKind::Minion
                    && rules_profile(&self.content.identity().ruleset_id)
                        .is_some_and(|(level, _)| level >= 89)
                {
                    self.pm(actor).minions_played_this_turn =
                        self.p(actor).minions_played_this_turn.saturating_add(1);
                }
                let (attack, health) = match def.kind {
                    CardKind::Minion => (Some(u32::from(def.attack)), Some(i32::from(def.health))),
                    _ => (None, None),
                };
                events.push(Event::Played(actor, def.id.clone(), attack, health));
                if def.secret.is_some() {
                    self.public_stat_triggers(false, events);
                }
                self.card_play_triggers(actor, def.kind == CardKind::Spell, events);
                if self.workshop() {
                    self.workshop_play(actor, &def, paid, events);
                }
                if self.shaman_rules() && def.overload > 0 {
                    self.shaman_overload_play(actor, events);
                }
                if def.kind == CardKind::Spell
                    && rules_profile(&self.content.identity().ruleset_id)
                        .is_some_and(|(level, _)| level >= 90)
                {
                    let mut sources: Vec<_> = PlayerId::ALL
                        .iter()
                        .flat_map(|owner| {
                            self.p(*owner)
                                .board
                                .iter()
                                .filter(|m| !m.silenced && m.damage < self.minion_max_health(m))
                                .filter_map(|m| {
                                    let count = self.def(&m.card.card).spell_cast_copy_to_opponent;
                                    (count > 0).then_some((m.play_order, m.card.id, count))
                                })
                        })
                        .collect();
                    sources.sort_by_key(|(order, id, _)| (*order, id.0));
                    for (_, _, count) in sources {
                        for _ in 0..count {
                            self.create_hand_card_copied(actor.other(), def.id.clone(), events);
                        }
                    }
                }
                if def.kind == CardKind::Spell {
                    if self.consume_counterspell(actor, events) {
                        if def.secret.is_some() {
                            self.pm(actor).next_secret_free = false;
                        }
                        self.pm(actor).graveyard.push(card);
                        self.checkpoint(events);
                        return;
                    }
                    if let Some(target) = self.consume_spellbender(actor, chosen, events) {
                        chosen = Some(target);
                    }
                }
                if self.shaman_rules() {
                    self.pm(actor).overload_pending =
                        self.p(actor).overload_pending.saturating_add(def.overload);
                }
                match def.kind {
                    CardKind::Minion => {
                        let turn = self.state.turn;
                        let play_order = if self.deathrattle_era() {
                            self.state.next_play_order += 1;
                            self.state.next_play_order
                        } else {
                            0
                        };
                        self.pm(actor).board.insert(
                            position.unwrap() as usize,
                            Minion {
                                temporary_control: Vec::new(),
                                granted_divine_shield: false,
                                wisdom_casters: Vec::new(),
                                original_owner: None,
                                corruption_casters: Vec::new(),
                                nightmare_casters: Vec::new(),
                                granted_windfury: false,
                                copy_at_end: false,
                                ancestral_spirits: 0,
                                forest_deathrattles: 0,
                                expires_this_turn: false,
                                card,
                                damage: 0,
                                attack_bonus: 0,
                                attack_reduction: 0,
                                temporary_attack_bonus: 0,
                                immune_this_turn: false,
                                set_max_health: None,
                                aura_attack_bonus: 0,
                                spell_damage_bonus: 0,
                                aura_health_bonus: 0,
                                health_bonus: 0,
                                health_reduction: 0,
                                minimum_health_one: false,
                                granted_charge: false,
                                granted_taunt: false,
                                control_changed_this_turn: false,
                                attacks: 0,
                                summoned_turn: turn,
                                play_order,
                                divine_shield: def.keywords.contains(&Keyword::DivineShield),
                                frozen: false,
                                silenced: false,
                                stealth: def.keywords.contains(&Keyword::Stealth),
                                concealed_until: None,
                            },
                        );
                    }
                    CardKind::Weapon => {
                        self.equip_weapon(actor, card, events);
                    }
                    CardKind::Spell => {
                        if def.secret.is_some() {
                            self.state.next_play_order += 1;
                            let play_order = self.state.next_play_order;
                            self.pm(actor).secrets.push(Secret { card, play_order });
                            self.pm(actor).next_secret_free = false;
                        } else {
                            self.pm(actor).graveyard.push(card);
                        }
                    }
                    CardKind::HeroPower | CardKind::Hero => unreachable!("not playable from hand"),
                }
                for (owner, card) in std::mem::take(&mut self.state.pending_play_summons) {
                    // Illidan summons on the right edge; a full board refuses
                    // without spending an entity or emitting a summon event.
                    let position = self.p(owner).board.len();
                    self.summon_token(owner, &card, position, events);
                }
                if def.kind == CardKind::Minion {
                    self.apply_shout_to_summon(id);
                    if self.workshop() {
                        self.workshop_enter(actor, id, &def);
                    }
                }
                // Every card's own effects blame that card, spells included:
                // the spell was played in public, so its identity is not a
                // hidden-information leak.
                let origin = LogSource::Card {
                    owner: actor,
                    card: def.id.clone(),
                };
                self.effects_from(
                    actor,
                    choice.as_ref().map_or(def.effects.as_slice(), |id| {
                        &def.choices
                            .iter()
                            .find(|branch| &branch.id == id)
                            .expect("validated branch")
                            .effects
                    }),
                    chosen,
                    def.kind == CardKind::Spell,
                    (def.kind == CardKind::Minion).then_some(id),
                    Some(origin),
                    events,
                );
                if def.kind == CardKind::Minion {
                    self.after_summon(actor, id, events);
                    self.activate_minion_played_secrets(actor, id, events);
                }
                // A card without effects never reaches the per-effect checkpoint,
                // yet equipping a weapon can queue a deathrattle (and a minion
                // card can be played while something is already mortally wounded).
                self.checkpoint(events);
                if def.kind == CardKind::Spell && self.state.outcome.is_none() {
                    self.spell_resolved_triggers(actor, events);
                }
            }
            Action::UseHeroPower { target } => {
                let mut power = self.power(actor).clone();
                if power.id.0 == "DS1h_292"
                    && target.is_some()
                    && self.machine_count(actor, Workshop::Sniper) > 0
                {
                    power.effects = vec![EffectOp::Damage {
                        amount: 2,
                        target: EffectTarget::Chosen,
                    }];
                }
                let chosen = target.map(|t| self.internal_target(actor, t).unwrap());
                self.pm(actor).mana -= power.cost;
                self.pm(actor).power_used = true;
                events.push(Event::Power(actor));
                self.effects(
                    actor,
                    &power.effects,
                    chosen,
                    false,
                    Some(LogSource::HeroPower { owner: actor }),
                    events,
                );
            }
            Action::Attack { attacker, defender } => {
                let a = self.internal_target(actor, attacker).unwrap();
                let mut d = self.internal_target(actor, defender).unwrap();
                if self.workshop() {
                    d = self.misdirect_ogre(actor, a, d);
                }
                let attack = self.attack_value(a);
                let retaliation = self.attack_value(d);
                match a {
                    InternalTarget::Hero(p) => self.pm(p).hero_attacks += 1,
                    InternalTarget::Minion(id) => {
                        let (p, i) = self.locate(id).unwrap();
                        self.pm(p).board[i].attacks += 1;
                    }
                }
                if matches!(a, InternalTarget::Hero(_))
                    && self
                        .p(actor)
                        .weapon
                        .as_ref()
                        .is_some_and(|w| w.card.card.0 == "DS1_188")
                    && rules_profile(&self.content.identity().ruleset_id)
                        .is_some_and(|(level, _)| level >= 109)
                {
                    self.state.longbow_attack_window = Some(actor);
                }
                events.push(Event::Attack {
                    player: actor,
                    attacker: a,
                    defender: d,
                    attacker_card: self.card_of_target(a),
                    defender_card: self.card_of_target(d),
                });
                self.paladin_attack_triggers(actor, a, events);
                if self.state.outcome.is_some() {
                    return;
                }
                if let InternalTarget::Minion(id) = a {
                    let Some((p, i)) = self.locate(id) else {
                        return;
                    };
                    if self.p(p).board[i].stealth {
                        self.pm(p).board[i].stealth = false;
                        self.pm(p).board[i].concealed_until = None;
                        events.push(Event::Revealed(a, self.card_of_target(a)));
                    }
                }
                if let (InternalTarget::Minion(attacker_id), InternalTarget::Hero(owner)) = (a, d) {
                    if rules_profile(&self.content.identity().ruleset_id)
                        .is_none_or(|(level, _)| level < 111)
                        && self.consume_vaporize(actor, owner, events)
                    {
                        self.checkpoint_with_destroyed(events, &[attacker_id]);
                        return;
                    }
                }
                // Snapshot source abilities before either hit. A dying defender still
                // retaliates; a shielded/zero hit never causes poisonous destruction.
                let attacker_poisonous = self.poisonous(a);
                let defender_poisonous = self.poisonous(d);
                let attacker_freezes = self.freezes_on_damage(a);
                let defender_freezes = self.freezes_on_damage(d);
                if rules_profile(&self.content.identity().ruleset_id)
                    .is_some_and(|(level, _)| level >= 114)
                {
                    d = self.resolve_attack_secrets(actor, actor.other(), Some(a), d, events);
                    if self.state.outcome.is_some()
                        || !self.attack_character_alive(a)
                        || matches!(a, InternalTarget::Minion(id) if self.locate(id).is_none_or(|(p, _)| p != actor))
                        || !self.attack_character_alive(d)
                    {
                        self.state.longbow_attack_window = None;
                        return;
                    }
                } else if rules_profile(&self.content.identity().ruleset_id)
                    .is_some_and(|(level, _)| level >= 112)
                {
                    self.activate_attack_secrets_with_attacker(
                        actor,
                        actor.other(),
                        Some(a),
                        d,
                        events,
                    );
                    if self.state.outcome.is_some()
                        || matches!(a, InternalTarget::Minion(id) if self.locate(id).is_none_or(|(p, _)| p != actor))
                        || matches!(d, InternalTarget::Minion(id) if self.locate(id).is_none_or(|(p, _)| p != actor.other()))
                    {
                        self.state.longbow_attack_window = None;
                        return;
                    }
                } else if let InternalTarget::Hero(owner) = d {
                    self.activate_attack_secrets_with_attacker(actor, owner, Some(a), d, events);
                    if rules_profile(&self.content.identity().ruleset_id)
                        .is_some_and(|(level, _)| level >= 111)
                        && (self.state.outcome.is_some()
                            || matches!(a, InternalTarget::Minion(id) if self.locate(id).is_none()))
                    {
                        self.state.longbow_attack_window = None;
                        return;
                    }
                }
                // v102 attack secrets finish their damage/death checkpoints before combat.
                // Enrage, weapon bonuses and auras may now differ from declaration time.
                // Keep the declaration-time snapshot for every frozen older ruleset.
                let (
                    attack,
                    retaliation,
                    attacker_poisonous,
                    defender_poisonous,
                    attacker_freezes,
                    defender_freezes,
                ) = if rules_profile(&self.content.identity().ruleset_id)
                    .is_some_and(|(level, _)| level >= 111)
                {
                    (
                        self.attack_value(a),
                        self.attack_value(d),
                        self.poisonous(a),
                        self.poisonous(d),
                        self.freezes_on_damage(a),
                        self.freezes_on_damage(d),
                    )
                } else {
                    (
                        attack,
                        retaliation,
                        attacker_poisonous,
                        defender_poisonous,
                        attacker_freezes,
                        defender_freezes,
                    )
                };
                // The defender is hit by the attacker (weapon or body) and the
                // attacker is hit back by the defender.
                let attacker_source = self.attack_source(a);
                let defender_source = self.attack_source(d);
                let hit_defender = self.damage_raw(d, attack, attacker_source.as_ref(), events);
                let hit_attacker =
                    self.damage_raw(a, retaliation, defender_source.as_ref(), events);
                self.minion_damage_triggers(&[(d, hit_defender), (a, hit_attacker)], events);
                if self.workshop() {
                    self.workshop_combat(
                        actor,
                        (a, attack, hit_defender),
                        (d, retaliation, hit_attacker),
                        events,
                    );
                }
                if attacker_freezes && hit_defender {
                    self.freeze(d, events);
                }
                if defender_freezes && hit_attacker {
                    self.freeze(a, events);
                }
                let mut destroyed = Vec::new();
                for (target, poisoned) in [
                    (d, attacker_poisonous && hit_defender),
                    (a, defender_poisonous && hit_attacker),
                ] {
                    if let InternalTarget::Minion(id) = target {
                        if poisoned {
                            destroyed.push(id);
                        }
                    }
                }
                if let InternalTarget::Hero(p) = a {
                    let lose_attack =
                        matches!(d, InternalTarget::Minion(_))
                            && self.p(p).weapon.as_ref().is_some_and(|w| {
                                self.def(&w.card.card).minion_attack_reduces_attack
                            });
                    if let Some(w) = self.pm(p).weapon.as_mut() {
                        if lose_attack {
                            w.attack_loss += 1;
                        } else {
                            w.durability -= 1;
                            if w.durability == 0 {
                                self.destroy_weapon(p, events);
                            }
                        }
                    }
                }
                self.checkpoint_with_destroyed(events, &destroyed);
                self.state.longbow_attack_window = None;
            }
            // Timeout cannot choose a private deck card on behalf of the owner.
            Action::TurnTimeout if self.state.pending_tracking.is_some() => {
                self.finish(Outcome::Winner(actor.other()), events);
            }
            Action::EndTurn | Action::TurnTimeout => {
                self.thaw_end_turn(actor, events);
                self.end_of_turn_triggers(actor, events);
                if self.priest_rules() && self.state.outcome.is_none() {
                    self.priest_expire_control(events);
                    self.checkpoint(events);
                }
                if rules_profile(&self.content.identity().ruleset_id)
                    .is_some_and(|(level, _)| level >= 102)
                {
                    let expiring: Vec<_> = PlayerId::ALL
                        .iter()
                        .flat_map(|p| {
                            self.p(*p)
                                .board
                                .iter()
                                .filter(|m| m.expires_this_turn)
                                .map(|m| m.card.id)
                        })
                        .collect();
                    if !expiring.is_empty() {
                        self.checkpoint_with_destroyed(events, &expiring);
                    }
                }
                self.resolve_shout_summons();
                for p in PlayerId::ALL {
                    self.pm(p).commanding_shout = false;
                    self.pm(p).next_secret_free = false;
                    self.pm(p).immune = false;
                    self.state.longbow_attack_window = None;
                    for m in &mut self.pm(p).board {
                        m.minimum_health_one = false;
                        m.immune_this_turn = false;
                    }
                }
                self.pm(actor).hero_attack_bonus = 0;
                self.pm(actor).spell_tax = 0;
                self.state.shrink.clear();
                self.start_turn(actor.other(), events);
            }
        }
    }
    fn freezes_on_damage(&self, target: InternalTarget) -> bool {
        match target {
            InternalTarget::Hero(_) => false,
            InternalTarget::Minion(id) => self.locate(id).is_some_and(|(owner, index)| {
                let m = &self.p(owner).board[index];
                !m.silenced
                    && self
                        .def(&m.card.card)
                        .keywords
                        .contains(&Keyword::FreezeOnDamage)
            }),
        }
    }
    /// Legacy test entrypoint; production routes attacker identity into the ordered v102 contract.
    #[cfg(test)]
    fn activate_attack_secrets(
        &mut self,
        actor: PlayerId,
        owner: PlayerId,
        events: &mut Vec<Event>,
    ) {
        self.activate_attack_secrets_with_attacker(
            actor,
            owner,
            None,
            InternalTarget::Hero(owner),
            events,
        );
    }
    fn activate_attack_secrets_with_attacker(
        &mut self,
        actor: PlayerId,
        owner: PlayerId,
        attacker: Option<InternalTarget>,
        defender: InternalTarget,
        events: &mut Vec<Event>,
    ) {
        self.resolve_attack_secrets(actor, owner, attacker, defender, events);
    }
    fn attack_character_alive(&self, target: InternalTarget) -> bool {
        match target {
            InternalTarget::Hero(p) => self.p(p).health > 0,
            InternalTarget::Minion(id) => self.locate(id).is_some_and(|(p, i)| {
                self.p(p).board[i].damage < self.minion_max_health(&self.p(p).board[i])
            }),
        }
    }
    fn resolve_attack_secrets(
        &mut self,
        actor: PlayerId,
        owner: PlayerId,
        attacker: Option<InternalTarget>,
        mut defender: InternalTarget,
        events: &mut Vec<Event>,
    ) -> InternalTarget {
        if actor == owner || self.state.active != actor {
            return defender;
        }
        let redirect_rules = rules_profile(&self.content.identity().ruleset_id)
            .is_some_and(|(level, _)| level >= 114);
        let original_defender = defender;
        let mut pending: Vec<_> = self
            .p(owner)
            .secrets
            .iter()
            .map(|s| (s.play_order, s.card.id))
            .collect();
        pending.sort_by_key(|(order, id)| (*order, id.0));
        for (_, id) in pending {
            if redirect_rules
                && (self.state.outcome.is_some()
                    || !self.attack_character_alive(defender)
                    || attacker.is_some_and(|a| !self.attack_character_alive(a) || matches!(a, InternalTarget::Minion(id) if self.locate(id).is_none_or(|(p, _)| p != actor))))
            {
                break;
            }
            let Some(index) = self.p(owner).secrets.iter().position(|s| s.card.id == id) else {
                continue;
            };
            let effect = self
                .def(&self.p(owner).secrets[index].card.card)
                .secret
                .clone();
            if rules_profile(&self.content.identity().ruleset_id)
                .is_some_and(|(level, _)| level >= 111)
                && matches!(attacker, Some(InternalTarget::Minion(id)) if self.locate(id).is_none())
            {
                break;
            }
            if rules_profile(&self.content.identity().ruleset_id)
                .is_some_and(|(level, _)| level >= 112)
                && (self.state.outcome.is_some()
                    || (!redirect_rules
                        && matches!(defender, InternalTarget::Minion(id) if self.locate(id).is_none_or(|(p, _)| p != owner))))
            {
                break;
            }
            match effect {
                Some(SecretEffect::SummonDefenderAndRedirect { token })
                    if self.paladin_rules()
                        && attacker.is_some()
                        && self.p(owner).board.len() < 7 =>
                {
                    let secret = self.reveal_secret(owner, index, events);
                    self.pm(owner).graveyard.push(secret.card);
                    if let Some(id) =
                        self.summon_token(owner, &token, self.p(owner).board.len(), events)
                    {
                        let target = InternalTarget::Minion(id);
                        if let Some(a) = attacker {
                            events.push(Event::AttackRedirected {
                                attacker: a,
                                original_defender: defender,
                                defender: target,
                                attacker_card: self.card_of_target(a),
                                defender_card: self.card_of_target(target),
                                attacker_owner: actor,
                                defender_owner: owner,
                            });
                        }
                        defender = target;
                    }
                    self.checkpoint(events);
                }
                Some(SecretEffect::RedirectHeroAttack {})
                    if redirect_rules && defender == InternalTarget::Hero(owner) =>
                {
                    let Some(a) = attacker else { continue };
                    let pool: Vec<_> = PlayerId::ALL
                        .into_iter()
                        .flat_map(|p| {
                            std::iter::once(InternalTarget::Hero(p)).chain(
                                self.p(p)
                                    .board
                                    .iter()
                                    .map(|m| InternalTarget::Minion(m.card.id)),
                            )
                        })
                        .filter(|t| {
                            *t != a && *t != original_defender && self.attack_character_alive(*t)
                        })
                        .collect();
                    if pool.is_empty() {
                        continue;
                    }
                    let final_target = pool[self.state.rng.below(pool.len())];
                    let secret = self.reveal_secret(owner, index, events);
                    self.pm(owner).graveyard.push(secret.card);
                    events.push(Event::AttackRedirected {
                        attacker: a,
                        original_defender: defender,
                        defender: final_target,
                        attacker_card: self.card_of_target(a),
                        defender_card: self.card_of_target(final_target),
                        attacker_owner: actor,
                        defender_owner: match final_target {
                            InternalTarget::Hero(p) => p,
                            InternalTarget::Minion(id) => self.locate(id).unwrap().0,
                        },
                    });
                    defender = final_target;
                }
                Some(SecretEffect::SummonSnakesOnMinionAttacked)
                    if matches!(defender, InternalTarget::Minion(id) if !redirect_rules || self.locate(id).is_some_and(|(p, _)| p == owner))
                        && self.p(owner).board.len() < 7
                        && rules_profile(&self.content.identity().ruleset_id)
                            .is_some_and(|(level, _)| level >= 112) =>
                {
                    let secret = self.reveal_secret(owner, index, events);
                    self.pm(owner).graveyard.push(secret.card);
                    for _ in 0..3 {
                        if self
                            .summon_token(
                                owner,
                                &"EX1_554t".into(),
                                self.p(owner).board.len(),
                                events,
                            )
                            .is_none()
                        {
                            break;
                        }
                        self.checkpoint(events);
                        if self.state.outcome.is_some() {
                            break;
                        }
                    }
                }
                Some(SecretEffect::ReturnAttackingMinion)
                    if rules_profile(&self.content.identity().ruleset_id)
                        .is_some_and(|(level, _)| level >= 112) =>
                {
                    if let Some(InternalTarget::Minion(id)) = attacker {
                        if self.locate(id).is_some_and(|(p, _)| p == actor) {
                            let secret = self.reveal_secret(owner, index, events);
                            self.pm(owner).graveyard.push(secret.card);
                            self.return_minion_to_owner_hand(id, 2, events);
                            self.checkpoint(events);
                            break;
                        }
                    }
                }
                Some(SecretEffect::HeroAttackedArmor { amount }) if matches!(defender, InternalTarget::Hero(p) if !redirect_rules || p == owner) =>
                {
                    self.pm(owner).armor += u32::from(amount);
                    events.push(Event::Armor(owner, amount));
                    self.workshop_armor(owner);
                    let secret = self.reveal_secret(owner, index, events);
                    self.pm(owner).graveyard.push(secret.card);
                }
                Some(SecretEffect::DestroyAttackingMinion)
                    if matches!(defender, InternalTarget::Hero(p) if !redirect_rules || p == owner)
                        && rules_profile(&self.content.identity().ruleset_id)
                            .is_some_and(|(level, _)| level >= 111) =>
                {
                    if let Some(InternalTarget::Minion(attacker_id)) = attacker {
                        let secret = self.reveal_secret(owner, index, events);
                        self.pm(owner).graveyard.push(secret.card);
                        self.checkpoint_with_destroyed(events, &[attacker_id]);
                        break;
                    }
                }
                Some(SecretEffect::DamageAllEnemiesOnHeroAttacked { amount })
                    if matches!(defender, InternalTarget::Hero(p) if !redirect_rules || p == owner)
                        && rules_profile(&self.content.identity().ruleset_id)
                            .is_some_and(|(level, _)| level >= 111) =>
                {
                    let secret = self.reveal_secret(owner, index, events);
                    let source = LogSource::Card {
                        owner,
                        card: secret.card.card.clone(),
                    };
                    self.pm(owner).graveyard.push(secret.card);
                    let targets: Vec<_> = std::iter::once(InternalTarget::Hero(actor))
                        .chain(
                            self.p(actor)
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id)),
                        )
                        .collect();
                    self.damage_batch(
                        &targets,
                        u32::from(amount) + u32::from(self.spell_damage(owner)),
                        Some(&source),
                        events,
                    );
                    self.checkpoint(events);
                    if self.state.outcome.is_some() {
                        break;
                    }
                }
                _ => {}
            }
        }
        defender
    }
    fn return_minion_to_owner_hand(&mut self, id: EntityId, increase: u8, events: &mut Vec<Event>) {
        let Some((controller, index)) = self.locate(id) else {
            return;
        };
        let mut returned = self.pm(controller).board.remove(index);
        let owner = returned.original_owner.unwrap_or(controller);
        returned.card.cost_increase = returned.card.cost_increase.saturating_add(increase);
        let card = returned.card.card.clone();
        if self.p(owner).hand.len() >= 10 {
            self.pm(owner).graveyard.push(returned.card);
            let e = self.burned_event(owner, card);
            events.push(e);
        } else {
            self.pm(owner).hand.push(returned.card);
            events.push(Event::Returned(owner, card));
        }
        self.recompute_auras();
        self.refresh_handles();
    }
    fn reveal_secret(&mut self, owner: PlayerId, index: usize, events: &mut Vec<Event>) -> Secret {
        let secret = self.pm(owner).secrets.remove(index);
        events.push(Event::SecretRevealed(owner, secret.card.card.clone()));
        // Authoritative trigger hook, not a consumer of UI/log events. Destruction never enters here.
        if let Some((level, _)) =
            rules_profile(&self.content.identity().ruleset_id).filter(|(level, _)| *level >= 113)
        {
            for holder in PlayerId::ALL {
                // Patch 6284 restricts the durability trigger to the owner's secrets.
                if level >= 120 && holder != owner {
                    continue;
                }
                if let Some(weapon) = self.pm(holder).weapon.as_mut() {
                    if weapon.card.card.0 == "EX1_536" {
                        weapon.durability = weapon.durability.saturating_add(1);
                    }
                }
            }
        }
        secret
    }
    fn secret_index(&self, owner: PlayerId, wanted: fn(&SecretEffect) -> bool) -> Option<usize> {
        self.p(owner)
            .secrets
            .iter()
            .enumerate()
            .filter(|(_, s)| self.def(&s.card.card).secret.as_ref().is_some_and(wanted))
            .min_by_key(|(_, s)| (s.play_order, s.card.id))
            .map(|(i, _)| i)
    }
    fn consume_counterspell(&mut self, actor: PlayerId, events: &mut Vec<Event>) -> bool {
        let owner = actor.other();
        let Some(index) = self.secret_index(owner, |s| matches!(s, SecretEffect::CounterSpell))
        else {
            return false;
        };
        let secret = self.reveal_secret(owner, index, events);
        self.pm(owner).graveyard.push(secret.card);
        self.checkpoint(events);
        true
    }
    fn consume_spellbender(
        &mut self,
        actor: PlayerId,
        chosen: Option<InternalTarget>,
        events: &mut Vec<Event>,
    ) -> Option<InternalTarget> {
        if !matches!(chosen, Some(InternalTarget::Minion(_))) {
            return None;
        }
        let owner = actor.other();
        let index = self.secret_index(owner, |s| {
            matches!(s, SecretEffect::RedirectSpellToToken { .. })
        })?;
        if self.p(owner).board.len() >= 7 {
            return None;
        }
        let token = match self
            .def(&self.p(owner).secrets[index].card.card)
            .secret
            .as_ref()
        {
            Some(SecretEffect::RedirectSpellToToken { token }) => token.clone(),
            _ => return None,
        };
        let secret = self.reveal_secret(owner, index, events);
        self.pm(owner).graveyard.push(secret.card);
        let id = self.summon_token(owner, &token, self.p(owner).board.len(), events)?;
        Some(InternalTarget::Minion(id))
    }
    fn activate_minion_played_secrets(
        &mut self,
        actor: PlayerId,
        id: EntityId,
        events: &mut Vec<Event>,
    ) {
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 111)
        {
            let owner = actor.other();
            let mut pending: Vec<_> = self
                .p(owner)
                .secrets
                .iter()
                .map(|s| (s.play_order, s.card.id))
                .collect();
            pending.sort_by_key(|(order, id)| (*order, id.0));
            for (_, secret_id) in pending {
                let Some(index) = self
                    .p(owner)
                    .secrets
                    .iter()
                    .position(|s| s.card.id == secret_id)
                else {
                    continue;
                };
                let effect = self
                    .def(&self.p(owner).secrets[index].card.card)
                    .secret
                    .clone();
                match effect {
                    Some(SecretEffect::SetPlayedMinionHealthOne)
                        if self.paladin_rules() && self.state.active == actor =>
                    {
                        if self.locate(id).is_none() {
                            continue;
                        }
                        let secret = self.reveal_secret(owner, index, events);
                        self.pm(owner).graveyard.push(secret.card);
                        self.paladin_set_health_one(id);
                        self.checkpoint(events);
                    }
                    Some(SecretEffect::DamagePlayedMinion { amount }) => {
                        if self.locate(id).is_none() {
                            continue;
                        }
                        let secret = self.reveal_secret(owner, index, events);
                        let source = LogSource::Card {
                            owner,
                            card: secret.card.card.clone(),
                        };
                        self.pm(owner).graveyard.push(secret.card);
                        self.damage(
                            InternalTarget::Minion(id),
                            u32::from(amount) + u32::from(self.spell_damage(owner)),
                            Some(&source),
                            events,
                        );
                        self.checkpoint(events);
                    }
                    Some(SecretEffect::SummonCopyOfPlayedMinion) => {
                        self.activate_mirror_entity(actor, id, events)
                    }
                    _ => {}
                }
                if self.state.outcome.is_some() {
                    break;
                }
            }
            return;
        }
        self.activate_mirror_entity(actor, id, events);
    }
    fn activate_mirror_entity(&mut self, actor: PlayerId, id: EntityId, events: &mut Vec<Event>) {
        let owner = actor.other();
        let Some(index) = self.secret_index(owner, |s| {
            matches!(s, SecretEffect::SummonCopyOfPlayedMinion)
        }) else {
            return;
        };
        if self.p(owner).board.len() >= 7 {
            return;
        }
        let Some(source) = self
            .p(actor)
            .board
            .iter()
            .find(|m| m.card.id == id)
            .cloned()
        else {
            return;
        };
        let secret = self.reveal_secret(owner, index, events);
        self.pm(owner).graveyard.push(secret.card);
        let copy_id = EntityId(self.state.next_entity);
        self.state.next_entity += 1;
        self.state.next_play_order += 1;
        let play_order = self.state.next_play_order;
        let turn = self.state.turn;
        let mut copy = source;
        copy.card.id = copy_id;
        // A newly generated Mirror Entity copy is a different physical card.
        if self.shaman_rules() {
            copy.card.cost_reduction = 0;
        }
        copy.play_order = play_order;
        copy.summoned_turn = turn;
        copy.attacks = 0;
        copy.control_changed_this_turn = false;
        copy.original_owner = None;
        let card = copy.card.card.clone();
        let entity = copy.card.id;
        self.pm(owner).board.push(copy);
        let (attack, health) = self.summon_stats_with_auras(entity);
        events.push(Event::Summoned(owner, card, attack, health));
    }
    fn consume_vaporize(
        &mut self,
        actor: PlayerId,
        owner: PlayerId,
        events: &mut Vec<Event>,
    ) -> bool {
        if actor == owner {
            return false;
        }
        let Some(index) =
            self.secret_index(owner, |s| matches!(s, SecretEffect::DestroyAttackingMinion))
        else {
            return false;
        };
        let secret = self.reveal_secret(owner, index, events);
        self.pm(owner).graveyard.push(secret.card);
        true
    }
    fn consume_ice_block(&mut self, owner: PlayerId, events: &mut Vec<Event>) -> bool {
        let Some(index) =
            self.secret_index(owner, |s| matches!(s, SecretEffect::PreventFatalDamage))
        else {
            return false;
        };
        let secret = self.reveal_secret(owner, index, events);
        self.pm(owner).graveyard.push(secret.card);
        self.pm(owner).immune = true;
        true
    }

    fn poisonous(&self, target: InternalTarget) -> bool {
        match target {
            InternalTarget::Hero(_) => false,
            InternalTarget::Minion(id) => self.locate(id).is_some_and(|(p, i)| {
                let minion = &self.p(p).board[i];
                !minion.silenced
                    && self
                        .def(&minion.card.card)
                        .keywords
                        .contains(&Keyword::Poisonous)
            }),
        }
    }
    fn instance_cost(&self, owner: PlayerId, card: &CardInstance) -> u8 {
        self.card_cost_with_increase(owner, self.def(&card.card), card.cost_increase)
            .saturating_sub(
                if self.rogue_rules() && self.def(&card.card).kind == CardKind::Spell {
                    self.p(owner).next_spell_discount
                } else {
                    0
                },
            )
            .saturating_sub(if self.shaman_rules() {
                card.cost_reduction
            } else {
                0
            })
    }
    #[cfg(test)]
    fn card_cost(&self, owner: PlayerId, def: &CardDef) -> u8 {
        self.card_cost_with_increase(owner, def, 0)
    }
    fn card_cost_with_increase(&self, owner: PlayerId, def: &CardDef, increase: u8) -> u8 {
        let weapon_attack = self
            .p(owner)
            .weapon
            .as_ref()
            .map_or(0, |w| self.weapon_attack(owner, w));
        // Heroes currently have a fixed maximum of 30; armor is independent.
        let max = i32::from(self.hero_max_health(owner));
        let hero_damage = (max - self.p(owner).health.clamp(0, max)) as u8;
        let board_count = PlayerId::ALL
            .iter()
            .map(|p| self.p(*p).board.len())
            .sum::<usize>() as u8;
        let adjusted;
        let (def, increase) = if self.warlock_rules() && def.kind == CardKind::Minion {
            let mut c = def.clone();
            c.cost = c.cost.saturating_add(increase);
            for m in &self.p(owner).board {
                if !m.silenced && m.damage < self.minion_max_health(m) {
                    let n = self.def(&m.card.card).friendly_minion_cost_discount;
                    if n > 0 {
                        c.cost = c.cost.min(c.cost.saturating_sub(n).max(1));
                    }
                }
            }
            adjusted = c;
            (&adjusted, 0)
        } else {
            (def, increase)
        };
        let base = effective_cost_with_increase(
            def,
            increase,
            self.state.minions_died_this_turn,
            weapon_attack,
            hero_damage,
            board_count,
            self.p(owner).hand.len().saturating_sub(1) as u8,
        );
        let base = base.saturating_sub(self.workshop_discount(owner, def));
        if (def.secret.is_some() && self.p(owner).next_secret_free)
            || (def.kind == CardKind::Spell && self.p(owner).spells_free_this_turn)
        {
            return 0;
        }
        if def.kind == CardKind::Minion {
            let mut tax = 0u8;
            let battlecry = self
                .content
                .manifest()
                .battlecry_ids
                .binary_search(&def.id)
                .is_ok();
            for source_owner in PlayerId::ALL {
                for minion in &self.p(source_owner).board {
                    if minion.silenced || minion.damage >= self.minion_max_health(minion) {
                        continue;
                    }
                    let source = self.def(&minion.card.card);
                    tax = tax.saturating_add(source.global_minion_cost_increase);
                    if battlecry && source.effects.contains(&EffectOp::BattlecryTax) {
                        tax = tax.saturating_add(2);
                    }
                    if source_owner == owner {
                        tax = tax.saturating_add(source.friendly_minion_cost_increase);
                    }
                }
            }
            // v80: only the first minion played this turn receives each
            // unsilenced Pint-Sized Summoner's discount; taxes apply last.
            let discount = if self.p(owner).minions_played_this_turn == 0 {
                self.p(owner)
                    .board
                    .iter()
                    .filter(|m| !m.silenced && m.damage < self.minion_max_health(m))
                    .fold(0u8, |sum, m| {
                        sum.saturating_add(self.def(&m.card.card).first_minion_cost_discount)
                    })
            } else {
                0
            };
            return base.saturating_sub(discount).saturating_add(tax);
        }
        if def.kind != CardKind::Spell {
            return base;
        }
        let discount: u8 = self
            .p(owner)
            .board
            .iter()
            .filter(|m| !m.silenced && m.damage < self.minion_max_health(m))
            .map(|m| self.def(&m.card.card).spell_cost_discount)
            .sum();
        base.saturating_add(self.p(owner).spell_tax)
            .saturating_sub(discount)
    }
    fn minion_attack(&self, minion: &Minion) -> u32 {
        let def = self.def(&minion.card.card);
        if self.priest_rules() && !minion.silenced && def.attack_equals_health {
            return self.minion_max_health(minion).saturating_sub(minion.damage);
        }
        let permanent = if minion.silenced
            && !rules_profile(&self.content.identity().ruleset_id)
                .is_some_and(|(level, _)| level >= 38)
        {
            0
        } else {
            minion.attack_bonus
        };
        let damaged = if !minion.silenced && minion.damage > 0 {
            u32::from(def.damaged_attack)
        } else {
            0
        };
        if self.priest_rules() {
            return (u64::from(def.attack)
                + u64::from(permanent)
                + u64::from(minion.temporary_attack_bonus)
                + u64::from(minion.aura_attack_bonus)
                + u64::from(damaged)
                + u64::from(self.workshop_bonus(minion)))
            .saturating_sub(u64::from(
                self.state.shrink.get(&minion.card.id).copied().unwrap_or(0),
            ))
            .saturating_sub(u64::from(minion.attack_reduction))
            .min(u64::from(u32::MAX)) as u32;
        }
        (u32::from(def.attack)
            + permanent
            + minion.temporary_attack_bonus
            + minion.aura_attack_bonus
            + damaged)
            .saturating_sub(minion.attack_reduction)
    }
    /// v72: both players observe actual healing and Secret play. Snapshot by
    /// public play order, then recheck the living, unsilenced source.
    fn public_stat_triggers(&mut self, healed: bool, events: &mut Vec<Event>) {
        let priest_wide_stats = self.priest_rules();
        let mut sources = Vec::new();
        for owner in PlayerId::ALL {
            for m in &self.p(owner).board {
                if m.silenced || m.damage >= self.minion_max_health(m) {
                    continue;
                }
                let def = self.def(&m.card.card);
                let amount = if healed {
                    def.healed_character_attack
                } else {
                    def.secret_play_stats
                };
                if amount > 0 {
                    sources.push((m.play_order, m.card.id, amount));
                }
            }
        }
        sources.sort_by_key(|(order, id, _)| (*order, id.0));
        for (_, id, amount) in sources {
            let Some((owner, index)) = self.locate(id) else {
                continue;
            };
            let m = &self.p(owner).board[index];
            if m.silenced || m.damage >= self.minion_max_health(m) {
                continue;
            }
            if priest_wide_stats {
                self.pm(owner).board[index].attack_bonus = self.pm(owner).board[index]
                    .attack_bonus
                    .saturating_add(u32::from(amount));
            } else {
                self.pm(owner).board[index].attack_bonus += u32::from(amount);
            }
            if !healed {
                if priest_wide_stats {
                    priest_add_health_raw(&mut self.pm(owner).board[index], u32::from(amount));
                } else {
                    self.pm(owner).board[index].health_bonus += u32::from(amount);
                }
            }
            events.push(Event::AttackGained(
                InternalTarget::Minion(id),
                amount,
                self.card_of_target(InternalTarget::Minion(id)),
            ));
        }
    }

    fn card_play_triggers(&mut self, actor: PlayerId, is_spell: bool, events: &mut Vec<Event>) {
        let priest_wide_stats = self.priest_rules();
        // The incoming card is still outside the battlefield, so a Questing
        // Adventurer never triggers itself. Existing spell sources keep order.
        let mut sources: Vec<_> = self
            .p(actor)
            .board
            .iter()
            .filter(|m| !m.silenced && m.damage < self.minion_max_health(m))
            .filter_map(|m| {
                let def = self.def(&m.card.card);
                let stats = def.card_play_stats;
                let attack = stats + if is_spell { def.spell_cast_attack } else { 0 };
                let draw = if is_spell { def.spell_cast_draw } else { 0 };
                let generated = if is_spell {
                    def.spell_cast_add_card.clone()
                } else {
                    None
                };
                let summon = def.card_play_summon.clone();
                (attack > 0 || stats > 0 || draw > 0 || generated.is_some() || summon.is_some())
                    .then_some((
                        m.play_order,
                        m.card.id,
                        attack,
                        stats,
                        draw,
                        generated,
                        summon,
                    ))
            })
            .collect();
        sources.sort_by_key(|(order, ..)| *order);
        for (_, id, attack, health, draw, generated, summon) in sources {
            if let Some((owner, index)) = self.locate(id) {
                if priest_wide_stats {
                    priest_add_health_raw(&mut self.pm(owner).board[index], u32::from(health));
                } else {
                    self.pm(owner).board[index].health_bonus += u32::from(health);
                }
                if attack > 0 {
                    if priest_wide_stats {
                        self.pm(owner).board[index].attack_bonus = self.pm(owner).board[index]
                            .attack_bonus
                            .saturating_add(u32::from(attack));
                    } else {
                        self.pm(owner).board[index].attack_bonus += u32::from(attack);
                    }
                    events.push(Event::AttackGained(
                        InternalTarget::Minion(id),
                        attack,
                        self.card_of_target(InternalTarget::Minion(id)),
                    ));
                }
                for _ in 0..draw {
                    self.draw(owner, events);
                }
                if let Some(card) = generated {
                    self.create_hand_card(owner, card, events);
                }
                if let Some(card) = summon {
                    // Queue until the played card is in its zone; see PlayCard.
                    self.state.pending_play_summons.push((owner, card));
                }
            }
        }
    }
    fn weapon_attack(&self, owner: PlayerId, weapon: &Weapon) -> u8 {
        // Displayed weapon attack is floored, but attack_loss retains the whole
        // enchantment debt when a temporary hero buff permits another swing.
        // Spiteful Smith's Enrage is derived live from the public board, so
        // silence, healing or death removes it without stored state.
        let enrage: u32 = self
            .p(owner)
            .board
            .iter()
            .filter(|m| !m.silenced && m.damage > 0)
            .map(|m| u32::from(self.def(&m.card.card).damaged_weapon_attack))
            .sum();
        (u32::from(self.def(&weapon.card.card).attack)
            + weapon.upgrades
            + enrage
            + if self.workshop()
                && workshop::has(self.def(&weapon.card.card), Workshop::Wrench)
                && self.has_mech(owner)
            {
                2
            } else {
                0
            })
        .saturating_sub(weapon.attack_loss) as u8
    }
    fn attack_value(&self, t: InternalTarget) -> u32 {
        match t {
            InternalTarget::Hero(p) => {
                if p == self.state.active {
                    self.p(p)
                        .weapon
                        .as_ref()
                        .map_or(0, |w| u32::from(self.weapon_attack(p, w)))
                        + self.p(p).hero_attack_bonus
                } else {
                    0
                }
            }
            InternalTarget::Minion(id) => self
                .locate(id)
                .map_or(0, |(p, i)| self.minion_attack(&self.p(p).board[i])),
        }
    }
    /// The public source of an attack's damage: a hero swings with its weapon
    /// when it has one and with bare hero attack power otherwise; a minion's
    /// damage belongs to its own body, which the log reports apart from a card
    /// effect that happens to share the card. Retaliation from a minion is the
    /// same rule, and a hero never retaliates for more than zero (attack_value
    /// returns 0 for the non-active player), so its variant is only reached
    /// defensively.
    fn attack_source(&self, target: InternalTarget) -> Option<LogSource> {
        match target {
            InternalTarget::Hero(p) => Some(match self.p(p).weapon.as_ref() {
                Some(w) => LogSource::Weapon {
                    owner: p,
                    card: w.card.card.clone(),
                },
                None => LogSource::Hero { owner: p },
            }),
            InternalTarget::Minion(id) => {
                let (owner, _) = self.locate(id)?;
                let card = self.card_of_target(InternalTarget::Minion(id))?;
                Some(LogSource::Minion { owner, card })
            }
        }
    }
    fn spell_damage(&self, owner: PlayerId) -> u8 {
        let total: u32 = self
            .p(owner)
            .board
            .iter()
            .filter(|m| !m.silenced)
            .map(|m| u32::from(self.def(&m.card.card).spell_damage) + m.spell_damage_bonus)
            .sum();
        total.min(255) as u8
    }
    fn destroy_weapon(&mut self, owner: PlayerId, events: &mut Vec<Event>) {
        if let Some(weapon) = self.pm(owner).weapon.take() {
            // Leaving play by any route (durability, replacement, destroy
            // effects) queues the weapon's own deathrattle for the next Death
            // Phase, where it shares "order of play" with dying minions.
            let rattles = self.def(&weapon.card.card).deathrattle.clone();
            if !rattles.is_empty() {
                self.state.pending_rattles.push(PendingRattle {
                    order: weapon.play_order,
                    owner,
                    effects: rattles,
                    card: Some(weapon.card.card.clone()),
                });
            }
            self.pm(owner).graveyard.push(weapon.card);
            events.push(Event::WeaponBroken(owner));
        }
    }
    fn equip_weapon(&mut self, owner: PlayerId, card: CardInstance, events: &mut Vec<Event>) {
        self.destroy_weapon(owner, events);
        let durability = self.def(&card.card).durability;
        let play_order = if self.weapon_death_era() {
            self.state.next_play_order += 1;
            self.state.next_play_order
        } else {
            0
        };
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 28)
        {
            events.push(Event::WeaponEquipped(owner, card.card.clone()));
        }
        self.pm(owner).weapon = Some(Weapon {
            upgrades: 0,
            card,
            durability,
            attack_loss: 0,
            play_order,
        });
    }
    fn deathrattle_era(&self) -> bool {
        rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 17)
    }
    fn weapon_death_era(&self) -> bool {
        rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 20)
    }
    fn effects(
        &mut self,
        actor: PlayerId,
        effects: &[EffectOp],
        chosen: Option<InternalTarget>,
        is_spell: bool,
        origin: Option<LogSource>,
        events: &mut Vec<Event>,
    ) {
        self.effects_from(actor, effects, chosen, is_spell, None, origin, events);
    }
    /// `source` is the entity whose own enchantments this effect modifies;
    /// `origin` is what the log should blame for any damage or healing dealt
    /// here.
    #[allow(clippy::too_many_arguments)]
    fn effects_from(
        &mut self,
        actor: PlayerId,
        effects: &[EffectOp],
        chosen: Option<InternalTarget>,
        is_spell: bool,
        source: Option<EntityId>,
        origin: Option<LogSource>,
        events: &mut Vec<Event>,
    ) {
        let priest_wide_stats = self.priest_rules();
        let mut queue: VecDeque<_> = effects.iter().cloned().collect();
        // Phase-level draw batching: from ability level 16 the Death Creation
        // Step happens after the sequence, so lethal fatigue does not interrupt
        // the remaining draws. Older levels keep the legacy early-stop behavior.
        let draw_sequence_batches = rules_profile(&self.content.identity().ruleset_id)
            .is_some_and(|(level, _)| level >= 16);
        while let Some(effect) = queue.pop_front() {
            match effect {
                EffectOp::Workshop { ability } => {
                    self.workshop_effect(actor, ability, chosen, source, origin.as_ref(), events)
                }
                EffectOp::CopySelfAtTurnEnd => {
                    if let Some((p, i)) = source.and_then(|id| self.locate(id)) {
                        self.pm(p).board[i].copy_at_end = true;
                    }
                }
                EffectOp::TaxNextTurnSpells => {
                    let opponent = self.pm(actor.other());
                    opponent.spell_tax = opponent.spell_tax.saturating_add(5);
                }
                EffectOp::SilenceOtherFriends => {
                    let ids: Vec<_> = self
                        .p(actor)
                        .board
                        .iter()
                        .filter(|m| Some(m.card.id) != source)
                        .map(|m| m.card.id)
                        .collect();
                    for id in ids {
                        self.priest_silence(id, events);
                    }
                }
                EffectOp::Reincarnate => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if let Some((p, i)) = self.locate(id) {
                            let card = self.p(p).board[i].card.card.clone();
                            self.checkpoint_with_destroyed(events, &[id]);
                            if self.state.outcome.is_none() {
                                self.summon_token(p, &card, i, events);
                            }
                        }
                    }
                }
                EffectOp::ReplaceBoards { card } => {
                    let sizes = PlayerId::ALL.map(|p| self.p(p).board.len());
                    let ids: Vec<_> = self
                        .state
                        .players
                        .iter()
                        .flat_map(|p| p.board.iter().map(|m| m.card.id))
                        .collect();
                    self.checkpoint_with_destroyed(events, &ids);
                    if self.state.outcome.is_none() {
                        for p in [actor, actor.other()] {
                            for _ in 0..sizes[p.index()] {
                                self.summon_token(p, &card, self.p(p).board.len(), events);
                            }
                        }
                    }
                }
                // Continuous board abilities are read by their authoritative hooks.
                EffectOp::BattlecryTax
                | EffectOp::GrowOnDeathrattleSummon
                | EffectOp::DoubleDeathrattles => {}
                EffectOp::PutSecretFromDeck
                | EffectOp::CreateRandomBeast
                | EffectOp::SummonHandDemon
                | EffectOp::ReturnRandomFriend => unreachable!("deathrattle only"),
                e @ (EffectOp::DamageUndamaged { .. }
                | EffectOp::ComboAttack { .. }
                | EffectOp::ComboDamage { .. }
                | EffectOp::ComboDraw { .. }
                | EffectOp::ComboSummon { .. }
                | EffectOp::ComboReturnMinion
                | EffectOp::ComboReturnNextTurn
                | EffectOp::StatsPerPriorCard { .. }
                | EffectOp::GrantStealth
                | EffectOp::ConcealFriendly
                | EffectOp::ReturnEnemyMinion
                | EffectOp::ReturnFriendlyDiscount { .. }
                | EffectOp::ReturnAllMinions
                | EffectOp::NextSpellDiscount { .. }
                | EffectOp::StrikeAdjacent
                | EffectOp::DestroyEnemyMinion
                | EffectOp::WeaponBurst) => {
                    self.rogue_effect(actor, e, chosen, is_spell, source, origin.as_ref(), events)
                }
                e @ (EffectOp::DamageEnemyCharacterAndFreeze { .. }
                | EffectOp::AncestralSpirit
                | EffectOp::GrantWindfury { .. }
                | EffectOp::HealFullAndTaunt
                | EffectOp::BuffFriendlyCharacterThisTurn { .. }
                | EffectOp::BuffFriendlyMinionsThisTurn { .. }
                | EffectOp::DrawWithCostReduction { .. }
                | EffectOp::BuffFriendlyTotemsHealth { .. }
                | EffectOp::SilenceThenDamage { .. }
                | EffectOp::DamageRandomRangeEnemyMinions { .. }) => {
                    self.shaman_effect(actor, e, chosen, is_spell, origin.as_ref(), events);
                }
                e @ (EffectOp::DamageAndHealActingHero { .. }
                | EffectOp::SacrificialPact { .. }
                | EffectOp::CorruptEnemyMinion
                | EffectOp::PowerOverwhelming { .. }
                | EffectOp::DamageAndDrawIfKilled { .. }
                | EffectOp::Demonfire { .. }
                | EffectOp::DiscardRandomHand { .. }
                | EffectOp::DamageAndDiscard { .. }
                | EffectOp::DestroyMinionAndHealActingHero { .. }
                | EffectOp::DamageAllCharacters { .. }
                | EffectOp::DestroyAllMinions
                | EffectOp::DestroyManaCrystal { .. }
                | EffectOp::ConsumeAdjacentMinions
                | EffectOp::DrawDemonsOrCreateImps { .. }
                | EffectOp::DamageAndSummonDemonIfKilled { .. }
                | EffectOp::ReplaceHero { .. }
                | EffectOp::Shadowflame) => {
                    self.warlock_effect(
                        actor,
                        source,
                        is_spell,
                        e,
                        chosen,
                        origin.as_ref(),
                        events,
                    );
                }
                e @ (EffectOp::SetAttackToCurrentHealth
                | EffectOp::DoubleCurrentHealth
                | EffectOp::HealAllMinions { .. }
                | EffectOp::HolyNova { .. }
                | EffectOp::HolyFire { .. }
                | EffectOp::DestroyMinionWithAttackAtMost { .. }
                | EffectOp::ControlChosenEnemyMinion { .. }
                | EffectOp::CopyRandomEnemyHandCard
                | EffectOp::CopyEnemyDeckCards { .. }
                | EffectOp::SummonCopyEnemyDeckMinion { .. }
                | EffectOp::UpgradeShadowform
                | EffectOp::SilenceEnemyMinions) => {
                    if self.warlock_rules() && matches!(&e, EffectOp::SilenceEnemyMinions) {
                        for m in &mut self.pm(actor.other()).board {
                            m.corruption_casters.clear();
                        }
                    }
                    self.priest_effect(actor, e, chosen, is_spell, origin.as_ref(), events)
                }
                e @ (EffectOp::BuffMinionStats { .. }
                | EffectOp::GiveDivineShield { .. }
                | EffectOp::SetMinionAttack { .. }
                | EffectOp::DoubleMinionAttack
                | EffectOp::DamageAllEnemies { .. }
                | EffectOp::DrawToOpponentHandSize
                | EffectOp::DrawAndDamageByCost
                | EffectOp::BlessingOfWisdom
                | EffectOp::SetAllMinionHealthOne) => {
                    self.paladin_effect(actor, e, chosen, is_spell, origin.as_ref(), events);
                }
                EffectOp::CommandingShout => {
                    self.pm(actor).commanding_shout = true;
                    for m in &mut self.pm(actor).board {
                        m.minimum_health_one = true;
                    }
                    self.draw(actor, events);
                }
                EffectOp::NextSecretCostsZero => {
                    self.pm(actor).next_secret_free = true;
                }
                EffectOp::BuffSelfIfSecret { .. } => {
                    // End-of-turn-only; see end_of_turn_triggers.
                }
                EffectOp::ChooseOneSelfBuff {
                    attack,
                    health,
                    taunt,
                } => {
                    let Some(id) = source else { continue };
                    if let Some((owner, index)) = self.locate(id) {
                        let m = &mut self.pm(owner).board[index];
                        if priest_wide_stats {
                            m.attack_bonus = m.attack_bonus.saturating_add(u32::from(attack));
                        } else {
                            m.attack_bonus += u32::from(attack);
                        }
                        if priest_wide_stats {
                            priest_add_health_raw(m, u32::from(health));
                        } else {
                            m.health_bonus += u32::from(health);
                        }
                        m.granted_taunt = taunt;
                    }
                }
                EffectOp::BuffSelf { attack, health } => {
                    let Some(id) = source else {
                        continue;
                    };
                    if let Some((owner, index)) = self.locate(id) {
                        if priest_wide_stats {
                            self.pm(owner).board[index].attack_bonus = self.pm(owner).board[index]
                                .attack_bonus
                                .saturating_add(u32::from(attack));
                        } else {
                            self.pm(owner).board[index].attack_bonus += u32::from(attack);
                        }
                        if priest_wide_stats {
                            priest_add_health_raw(
                                &mut self.pm(owner).board[index],
                                u32::from(health),
                            );
                        } else {
                            self.pm(owner).board[index].health_bonus += u32::from(health);
                        }
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            attack,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                }
                EffectOp::BuffRandomFriendlyMinion { .. } => {
                    // End-of-turn-only; see end_of_turn_triggers.
                }
                EffectOp::DamageRandomEnemyCharacter { .. } => {
                    // End-of-turn-only; see end_of_turn_triggers.
                }
                EffectOp::DamageAllOtherCharacters { .. }
                | EffectOp::HealFriendlyMinionsAtOwnTurnEnd { .. } => {
                    // End-of-turn-only; see end_of_turn_triggers.
                }
                EffectOp::BuffSelfHealthPerHand { amount } => {
                    let Some(id) = source else {
                        continue;
                    };
                    let gained = u32::from(amount) * self.p(actor).hand.len() as u32;
                    if let Some((owner, index)) = self.locate(id) {
                        if priest_wide_stats {
                            priest_add_health_raw(&mut self.pm(owner).board[index], gained);
                        } else {
                            self.pm(owner).board[index].health_bonus += gained;
                        }
                    }
                }
                EffectOp::BuffWeapon { attack, durability } => {
                    if let Some(weapon) = self.pm(actor).weapon.as_mut() {
                        weapon.upgrades += u32::from(attack);
                        weapon.durability += durability;
                        events.push(Event::WeaponUpgraded(actor));
                    }
                }
                EffectOp::SetMinionHealthOne => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if let Some((owner, index)) = self.locate(id) {
                            self.pm(owner).board[index].set_max_health = Some(1);
                        }
                    }
                }
                EffectOp::GiveBeastAttackAndImmuneThisTurn { attack } => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if let Some((owner, index)) = self.locate(id) {
                            if self.def(&self.p(owner).board[index].card.card).race
                                == Some(Race::Beast)
                            {
                                let m = &mut self.pm(owner).board[index];
                                m.temporary_attack_bonus += u32::from(attack);
                                m.immune_this_turn = true;
                                events.push(Event::AttackGained(
                                    InternalTarget::Minion(id),
                                    attack,
                                    self.card_of_target(InternalTarget::Minion(id)),
                                ));
                            }
                        }
                    }
                }
                EffectOp::BuffAttackThisTurn { attack } => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    if let Some((owner, index)) = self.locate(id) {
                        self.pm(owner).board[index].temporary_attack_bonus += u32::from(attack);
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            attack,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                }
                EffectOp::SummonRandomTotem => {
                    let pool: Vec<CardId> = ["CS2_050", "CS2_051", "CS2_052", "NEW1_009"]
                        .into_iter()
                        .map(CardId::from)
                        .filter(|id| !self.p(actor).board.iter().any(|m| &m.card.card == id))
                        .collect();
                    if !pool.is_empty() {
                        let pick = pool[self.state.rng.below(pool.len())].clone();
                        let position = self.p(actor).board.len();
                        let _ = self.summon_token(actor, &pick, position, events);
                    }
                }
                EffectOp::UpgradeWeapon { card } => {
                    if let Some(w) = self.pm(actor).weapon.as_mut() {
                        w.upgrades += 1;
                        w.durability += 1;
                        events.push(Event::WeaponUpgraded(actor));
                    } else {
                        let id = EntityId(self.state.next_entity);
                        self.state.next_entity += 1;
                        self.equip_weapon(
                            actor,
                            CardInstance {
                                cost_reduction: 0,
                                cost_increase: 0,
                                id,
                                card,
                            },
                            events,
                        );
                    }
                }
                EffectOp::GainHeroAttackThisTurn { amount } => {
                    self.pm(actor).hero_attack_bonus += u32::from(amount);
                    events.push(Event::AttackGained(
                        InternalTarget::Hero(actor),
                        amount,
                        None,
                    ));
                }
                EffectOp::DamageSelf { amount } => {
                    let id =
                        source.expect("validated self-damage battlecry requires its played source");
                    self.damage(
                        InternalTarget::Minion(id),
                        u32::from(amount),
                        origin.as_ref(),
                        events,
                    );
                }

                EffectOp::HealFriendlyCharacters { amount } => {
                    let targets: Vec<_> = std::iter::once(InternalTarget::Hero(actor))
                        .chain(
                            self.p(actor)
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id)),
                        )
                        .collect();
                    if self.priest_rules() {
                        self.priest_plan(
                            actor,
                            is_spell,
                            origin.as_ref(),
                            vec![],
                            targets
                                .into_iter()
                                .map(|t| (t, u32::from(amount)))
                                .collect(),
                            events,
                        );
                    } else {
                        for target in targets {
                            self.heal(target, amount, origin.as_ref(), events);
                        }
                    }
                }
                EffectOp::DestroyAllMinionsExceptRandomOne => {
                    let pool: Vec<_> = PlayerId::ALL
                        .iter()
                        .flat_map(|p| self.p(*p).board.iter().map(|m| m.card.id))
                        .collect();
                    if pool.len() >= 2 {
                        let survivor = pool[self.state.rng.below(pool.len())];
                        let destroyed: Vec<_> =
                            pool.into_iter().filter(|id| *id != survivor).collect();
                        self.checkpoint_with_destroyed(events, &destroyed);
                    }
                }
                EffectOp::ConsumeAllDivineShields { per_shield } => {
                    // Resolve as one battlecry: both sides lose their existing
                    // shields before the source gains stats. A shield already
                    // consumed by damage or silence contributes nothing.
                    let shielded: Vec<_> = PlayerId::ALL
                        .iter()
                        .flat_map(|p| self.p(*p).board.iter())
                        .filter(|m| m.divine_shield)
                        .map(|m| m.card.id)
                        .collect();
                    for id in &shielded {
                        if let Some((owner, index)) = self.locate(*id) {
                            self.pm(owner).board[index].divine_shield = false;
                            // The shield is consumed, not absorbed, so no
                            // amount is reported.
                            events.push(Event::ShieldLost(
                                InternalTarget::Minion(*id),
                                Some(self.p(owner).board[index].card.card.clone()),
                                None,
                            ));
                        }
                    }
                    if let Some(id) = source {
                        if let Some((owner, index)) = self.locate(id) {
                            let amount = per_shield * u8::try_from(shielded.len()).unwrap();
                            if priest_wide_stats {
                                self.pm(owner).board[index].attack_bonus = self.pm(owner).board
                                    [index]
                                    .attack_bonus
                                    .saturating_add(u32::from(amount));
                            } else {
                                self.pm(owner).board[index].attack_bonus += u32::from(amount);
                            }
                            if priest_wide_stats {
                                priest_add_health_raw(
                                    &mut self.pm(owner).board[index],
                                    u32::from(amount),
                                );
                            } else {
                                self.pm(owner).board[index].health_bonus += u32::from(amount);
                            }
                            if amount > 0 {
                                let card = self.card_of_target(InternalTarget::Minion(id));
                                events.push(Event::AttackGained(
                                    InternalTarget::Minion(id),
                                    amount,
                                    card,
                                ));
                            }
                        }
                    }
                }
                EffectOp::DestroyEnemyTauntMinion
                | EffectOp::DestroyMinionWithAttackAtLeast { .. }
                | EffectOp::DestroyDamagedEnemyMinion => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        self.checkpoint_with_destroyed(events, &[id]);
                    }
                }
                EffectOp::EquipWeapon { card } => {
                    let id = EntityId(self.state.next_entity);
                    self.state.next_entity += 1;
                    self.equip_weapon(
                        actor,
                        CardInstance {
                            cost_reduction: 0,
                            cost_increase: 0,
                            id,
                            card,
                        },
                        events,
                    );
                }
                EffectOp::SummonTokenForOpponent { card, count } => {
                    let opponent = actor.other();
                    for _ in 0..count {
                        let position = self.p(opponent).board.len();
                        let _ = self.summon_token(opponent, &card, position, events);
                    }
                }
                EffectOp::FillBoardWithToken { card } => {
                    while self.p(actor).board.len() < 7 {
                        let position = self.p(actor).board.len();
                        let _ = self.summon_token(actor, &card, position, events);
                    }
                }
                EffectOp::GrantFriendlyDeathrattle { card } => {
                    if card.0 == "EX1_158t" {
                        for minion in &mut self.pm(actor).board {
                            minion.forest_deathrattles =
                                minion.forest_deathrattles.saturating_add(1);
                        }
                    }
                }
                EffectOp::SummonExpiringToken { card, count } => {
                    for _ in 0..count {
                        let at = self.p(actor).board.len();
                        let Some(id) = self.summon_token(actor, &card, at, events) else {
                            break;
                        };
                        if let Some((owner, index)) = self.locate(id) {
                            self.pm(owner).board[index].expires_this_turn = true;
                        }
                    }
                }
                EffectOp::SummonRandomCompanion { cards } => {
                    if self.p(actor).board.len() < 7 {
                        let card = &cards[self.state.rng.below(cards.len())];
                        self.summon_token(actor, card, self.p(actor).board.len(), events);
                    }
                }
                EffectOp::SummonHoundsForEnemyMinions { card } => {
                    let count = self.p(actor.other()).board.len();
                    for _ in 0..count {
                        if self.p(actor).board.len() >= 7 {
                            break;
                        }
                        self.summon_token(actor, &card, self.p(actor).board.len(), events);
                    }
                }
                EffectOp::SummonToken { card, count } => {
                    // The left summon shifts its source one slot to the right.
                    let flanking_parent = match card.0.as_str() {
                        "EX1_573t"
                            if game_model::classic_rules_level(
                                &self.content.identity().ruleset_id,
                            ) >= 95 =>
                        {
                            Some("EX1_573")
                        }
                        "GVG_110t"
                            if matches!(
                                self.content.identity().ruleset_id.as_str(),
                                "gvg-7234-rules-v2" | "gvg-7234-rules-v3"
                            ) =>
                        {
                            Some("GVG_110")
                        }
                        _ => None,
                    };
                    if count == 2 {
                        if let (Some(parent), Some(expected)) = (source, flanking_parent) {
                            if let Some(index) = self
                                .p(actor)
                                .board
                                .iter()
                                .position(|m| m.card.id == parent && m.card.card.0 == expected)
                            {
                                if self.summon_token(actor, &card, index, events).is_some() {
                                    self.summon_token(actor, &card, index + 2, events);
                                }
                                continue;
                            }
                        }
                    }
                    // Battlecry tokens are placed immediately right of their actual source.
                    // Spell summons keep their published rightmost placement.
                    let position = match source {
                        Some(source) => self
                            .p(actor)
                            .board
                            .iter()
                            .position(|m| m.card.id == source)
                            .map_or(self.p(actor).board.len(), |index| index + 1),
                        None => self.p(actor).board.len(),
                    };
                    for offset in 0..count {
                        let _ =
                            self.summon_token(actor, &card, position + usize::from(offset), events);
                    }
                }
                // These remain deathrattle-only.
                EffectOp::SummonTokenIfDied { .. } | EffectOp::SummonRandomMinion { .. } => {}
                // Opponent-benefiting deathrattles are unreachable from play.
                EffectOp::OpponentDraws { .. } | EffectOp::OpponentSummonsFromDeck => {}
                // Control transfer is likewise deathrattle-only.
                EffectOp::TakeControl => {}
                // End-of-turn triggers never appear in play effects.
                EffectOp::SummonMinionsDiedThisTurn
                | EffectOp::CreateRandomDreamCard { .. }
                | EffectOp::BuffRandomMinion { .. }
                | EffectOp::HealRandomDamagedCharacter { .. } => {}
                EffectOp::Transform { into } => {
                    let Some(t) = chosen else { continue };
                    self.transform_minion(t, &into, events);
                }
                EffectOp::CopyChosenMinion => {
                    if let (Some(source), Some(InternalTarget::Minion(target))) = (source, chosen) {
                        self.copy_minion_state(source, target, events);
                    }
                }
                EffectOp::SummonRandomInvention { cards } => {
                    if self.p(actor).board.len() < 7 {
                        let card = &cards[self.state.rng.below(cards.len())];
                        let position = source
                            .and_then(|id| self.p(actor).board.iter().position(|m| m.card.id == id))
                            .map_or(self.p(actor).board.len(), |i| i + 1);
                        self.summon_token(actor, card, position, events);
                    }
                }
                EffectOp::GiveBothPlayersRandomPowerChord { cards } => {
                    for owner in [actor, actor.other()] {
                        if self.p(owner).hand.len() < 10 {
                            let card = cards[self.state.rng.below(cards.len())].clone();
                            self.create_hand_card(owner, card, events);
                        } else {
                            events.push(Event::CreationFailed(owner));
                        }
                    }
                }
                EffectOp::SummonRandomMurlocs { card, min, max } => {
                    if self.p(actor).board.len() < 7 {
                        let count =
                            usize::from(min) + self.state.rng.below(usize::from(max - min + 1));
                        for _ in 0..count {
                            let at = self.p(actor).board.len();
                            if self.summon_token(actor, &card, at, events).is_none() {
                                break;
                            }
                        }
                    }
                }
                EffectOp::SummonRandomHordeChampion { cards } => {
                    if self.p(actor).board.len() < 7 {
                        let card = &cards[self.state.rng.below(cards.len())];
                        self.summon_token(actor, card, self.p(actor).board.len(), events);
                    }
                }
                EffectOp::ReturnChosenMinionToOwnerHand => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    self.return_minion_to_owner_hand(id, 0, events);
                }
                EffectOp::NightmareChosenMinion { attack, health } => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    if let Some((owner, index)) = self.locate(id) {
                        let m = &mut self.pm(owner).board[index];
                        if priest_wide_stats {
                            m.attack_bonus = m.attack_bonus.saturating_add(u32::from(attack));
                        } else {
                            m.attack_bonus += u32::from(attack);
                        }
                        if priest_wide_stats {
                            priest_add_health_raw(m, u32::from(health));
                        } else {
                            m.health_bonus += u32::from(health);
                        }
                        m.nightmare_casters.push(actor);
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            attack,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                }
                EffectOp::TransformRandomOtherMinion {
                    devilsaur,
                    squirrel,
                } => {
                    let candidates: Vec<_> = PlayerId::ALL
                        .iter()
                        .flat_map(|p| self.p(*p).board.iter().map(|m| m.card.id))
                        .filter(|id| Some(*id) != source)
                        .collect();
                    if !candidates.is_empty() {
                        let target = candidates[self.state.rng.below(candidates.len())];
                        let token = if self.state.rng.below(2) == 0 {
                            devilsaur
                        } else {
                            squirrel
                        };
                        self.transform_minion(InternalTarget::Minion(target), &token, events);
                    }
                }
                EffectOp::ReduceOpposingWeaponDurability => {
                    let owner = actor.other();
                    let broken = if let Some(w) = self.pm(owner).weapon.as_mut() {
                        w.durability -= 1;
                        w.durability == 0
                    } else {
                        false
                    };
                    if broken {
                        self.destroy_weapon(owner, events);
                    }
                }
                EffectOp::DestroyOpposingWeapon => self.destroy_weapon(actor.other(), events),
                EffectOp::DestroyOpposingWeaponAndDraw => {
                    // Capture the remaining durability before removal; a used
                    // weapon draws fewer cards than its printed durability.
                    let durability = self
                        .p(actor.other())
                        .weapon
                        .as_ref()
                        .map_or(0, |w| w.durability);
                    if durability > 0 {
                        self.destroy_weapon(actor.other(), events);
                    }
                    for _ in 0..durability {
                        self.draw(actor, events);
                    }
                }
                EffectOp::DestroyRandomEnemyMinion { .. }
                | EffectOp::DestroyRandomEnemyMinionAny => {
                    let max_attack = match effect {
                        EffectOp::DestroyRandomEnemyMinion { max_attack } => Some(max_attack),
                        _ => None,
                    };
                    let owner = actor.other();
                    let eligible: Vec<_> = self
                        .p(owner)
                        .board
                        .iter()
                        .filter(|m| {
                            max_attack.is_none_or(|limit| self.minion_attack(m) <= u32::from(limit))
                        })
                        .map(|m| m.card.id)
                        .collect();
                    if !eligible.is_empty() {
                        let id = eligible[self.state.rng.below(eligible.len())];
                        let (_, index) = self.locate(id).unwrap();
                        let destroyed = self.pm(owner).board.remove(index);
                        let mut rattles = if self.deathrattle_era() && !destroyed.silenced {
                            self.def(&destroyed.card.card).deathrattle.clone()
                        } else {
                            Vec::new()
                        };
                        if self.shaman_rules() {
                            for _ in 0..destroyed.ancestral_spirits {
                                rattles.push(EffectOp::SummonToken {
                                    card: destroyed.card.card.clone(),
                                    count: 1,
                                });
                            }
                        }
                        let origin = LogSource::Card {
                            owner,
                            card: destroyed.card.card.clone(),
                        };
                        self.record_minion_death(owner, destroyed.card, events);
                        if !rattles.is_empty() {
                            self.run_deathrattle(owner, &rattles, index, Some(&origin), events);
                        }
                    }
                }
                EffectOp::Silence if self.priest_rules() => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if self.warlock_rules() {
                            if let Some((owner, index)) = self.locate(id) {
                                self.pm(owner).board[index].corruption_casters.clear();
                            }
                        }
                        self.priest_silence(id, events);
                    }
                }
                EffectOp::Silence => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if let Some((p, i)) = self.locate(id) {
                            let m = &mut self.pm(p).board[i];
                            m.silenced = true;
                            m.nightmare_casters.clear();
                            m.corruption_casters.clear();
                            m.wisdom_casters.clear();
                            m.granted_divine_shield = false;
                            m.forest_deathrattles = 0;
                            m.granted_windfury = false;
                            m.ancestral_spirits = 0;
                            m.expires_this_turn = false;
                            m.damage = m.damage.saturating_sub(m.health_bonus);
                            m.health_bonus = 0;
                            m.attack_bonus = 0;
                            m.attack_reduction = 0;
                            m.health_reduction = 0;
                            m.temporary_attack_bonus = 0;
                            m.aura_attack_bonus = 0;
                            m.aura_health_bonus = 0;
                            m.spell_damage_bonus = 0;
                            m.minimum_health_one = false;
                            m.immune_this_turn = false;
                            m.set_max_health = None;
                            m.granted_charge = false;
                            m.granted_taunt = false;
                            m.divine_shield = false;
                            m.frozen = false;
                            m.stealth = false;
                            m.concealed_until = None;
                            events.push(Event::Silenced(
                                InternalTarget::Minion(id),
                                self.card_of_target(InternalTarget::Minion(id)),
                            ));
                        }
                    }
                }
                EffectOp::Freeze { target } => {
                    let target = match target {
                        EffectTarget::Chosen => {
                            let Some(t) = chosen else { continue };
                            t
                        }
                        EffectTarget::ActingHero => InternalTarget::Hero(actor),
                        EffectTarget::OpposingHero => InternalTarget::Hero(actor.other()),
                    };
                    self.freeze(target, events);
                }
                EffectOp::FreezeMinions { scope } => {
                    let targets: Vec<_> = [actor, actor.other()]
                        .into_iter()
                        .filter(|p| scope == MinionScope::All || *p != actor)
                        .flat_map(|p| {
                            self.p(p)
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id))
                        })
                        .collect();
                    for target in targets {
                        self.freeze(target, events);
                    }
                }
                EffectOp::SetHeroHealth { health } => {
                    if let Some(InternalTarget::Hero(player)) = chosen {
                        if self.p(player).health != i32::from(health) {
                            self.pm(player).health = i32::from(health);
                            events.push(Event::HeroHealthSet(player, health));
                        }
                    }
                }
                EffectOp::GrantAdjacentTaunt { stats } => {
                    let id = source.expect("validated adjacent battlecry source");
                    let (owner, index) = self.locate(id).expect("adjacent source on board");
                    let board = &self.p(owner).board;
                    let neighbors: Vec<_> = [index.checked_sub(1), Some(index + 1)]
                        .into_iter()
                        .flatten()
                        .filter_map(|i| board.get(i).map(|m| m.card.id))
                        .collect();
                    for target in neighbors {
                        let (p, i) = self.locate(target).expect("snapshotted neighbor");
                        let already = self.minion_taunt(&self.p(p).board[i]);
                        let m = &mut self.pm(p).board[i];
                        if priest_wide_stats {
                            m.attack_bonus = m.attack_bonus.saturating_add(u32::from(stats));
                        } else {
                            m.attack_bonus += u32::from(stats);
                        }
                        if priest_wide_stats {
                            priest_add_health_raw(m, u32::from(stats));
                        } else {
                            m.health_bonus += u32::from(stats);
                        }
                        m.granted_taunt = true;
                        if stats > 0 {
                            events.push(Event::AttackGained(
                                InternalTarget::Minion(target),
                                stats,
                                self.card_of_target(InternalTarget::Minion(target)),
                            ));
                        }
                        if !already {
                            events.push(Event::TauntGained(
                                InternalTarget::Minion(target),
                                self.card_of_target(InternalTarget::Minion(target)),
                            ));
                        }
                    }
                }
                EffectOp::GrantAdjacentSpellDamage { amount } => {
                    let id = source.expect("validated adjacent spell damage source");
                    let (owner, index) = self.locate(id).expect("adjacent source on board");
                    let neighbors: Vec<_> = [index.checked_sub(1), Some(index + 1)]
                        .into_iter()
                        .flatten()
                        .filter_map(|i| self.p(owner).board.get(i).map(|m| m.card.id))
                        .collect();
                    for target in neighbors {
                        let (p, i) = self.locate(target).expect("snapshotted neighbor");
                        self.pm(p).board[i].spell_damage_bonus += u32::from(amount);
                    }
                }
                EffectOp::ControlRandomEnemyMinionIfAtLeast { count } => {
                    if self.p(actor.other()).board.len() >= usize::from(count) {
                        self.take_control(actor, events);
                    }
                }
                EffectOp::GainAttackFromWeapon => {
                    let id = source.expect("validated weapon attack battlecry source");
                    let (owner, index) = self
                        .locate(id)
                        .expect("played weapon attack source on board");
                    let amount = self
                        .p(owner)
                        .weapon
                        .as_ref()
                        .map_or(0, |weapon| self.weapon_attack(owner, weapon));
                    if amount > 0 {
                        if priest_wide_stats {
                            self.pm(owner).board[index].attack_bonus = self.pm(owner).board[index]
                                .attack_bonus
                                .saturating_add(u32::from(amount));
                        } else {
                            self.pm(owner).board[index].attack_bonus += u32::from(amount);
                        }
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            amount,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                }
                EffectOp::BuffSelfForOtherFriendlyMinions => {
                    let id = source.expect("validated self buff battlecry source");
                    let (owner, index) = self.locate(id).expect("played self buff source on board");
                    let count = self
                        .p(owner)
                        .board
                        .iter()
                        .filter(|m| m.card.id != id)
                        .count() as u8;
                    if count > 0 {
                        if priest_wide_stats {
                            self.pm(owner).board[index].attack_bonus = self.pm(owner).board[index]
                                .attack_bonus
                                .saturating_add(u32::from(count));
                        } else {
                            self.pm(owner).board[index].attack_bonus += u32::from(count);
                        }
                        if priest_wide_stats {
                            priest_add_health_raw(
                                &mut self.pm(owner).board[index],
                                u32::from(count),
                            );
                        } else {
                            self.pm(owner).board[index].health_bonus += u32::from(count);
                        }
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            count,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                }
                EffectOp::DiscardHandAndDestroyOtherMinions => {
                    let source_id = source;
                    let hand = std::mem::take(&mut self.pm(actor).hand);
                    for card in hand {
                        self.pm(actor).graveyard.push(card);
                    }
                    let doomed: Vec<_> = PlayerId::ALL
                        .iter()
                        .flat_map(|p| self.p(*p).board.iter().map(|m| m.card.id))
                        .filter(|id| Some(*id) != source_id)
                        .collect();
                    self.checkpoint_with_destroyed(events, &doomed);
                }
                EffectOp::GiveOpponentCards { card, count } => {
                    for _ in 0..count {
                        self.create_hand_card(actor.other(), card.clone(), events);
                    }
                }
                EffectOp::DrawRandomPirateFromDeck => {
                    let eligible: Vec<_> = self
                        .p(actor)
                        .deck
                        .iter()
                        .enumerate()
                        .filter(|(_, card)| self.def(&card.card).race == Some(Race::Pirate))
                        .map(|(index, _)| index)
                        .collect();
                    if !eligible.is_empty() {
                        let index = eligible[self.state.rng.below(eligible.len())];
                        let card = self.pm(actor).deck.remove(index);
                        if self.p(actor).hand.len() >= 10 {
                            let e = self.burned_event(actor, card.card.clone());
                            events.push(e);
                            self.pm(actor).graveyard.push(card);
                        } else {
                            let e = self.drawn_event(actor, card.card.clone());
                            events.push(e);
                            self.pm(actor).hand.push(card);
                        }
                    }
                }
                EffectOp::BuffCharactersThisTurn { attack } => {
                    self.pm(actor).hero_attack_bonus += u32::from(attack);
                    events.push(Event::AttackGained(
                        InternalTarget::Hero(actor),
                        attack,
                        None,
                    ));
                    let own: Vec<EntityId> =
                        self.p(actor).board.iter().map(|m| m.card.id).collect();
                    for id in own {
                        if let Some((owner, index)) = self.locate(id) {
                            self.pm(owner).board[index].temporary_attack_bonus += u32::from(attack);
                            events.push(Event::AttackGained(
                                InternalTarget::Minion(id),
                                attack,
                                self.card_of_target(InternalTarget::Minion(id)),
                            ));
                        }
                    }
                }
                EffectOp::BuffFriendlyMinions { attack, health }
                | EffectOp::BuffOtherFriendlyMinions { attack, health } => {
                    let current: Vec<EntityId> =
                        self.p(actor).board.iter().map(|m| m.card.id).collect();
                    for id in current {
                        if matches!(effect, EffectOp::BuffOtherFriendlyMinions { .. })
                            && source == Some(id)
                        {
                            continue;
                        }
                        if let Some((owner, index)) = self.locate(id) {
                            let m = &mut self.pm(owner).board[index];
                            if priest_wide_stats {
                                m.attack_bonus = m.attack_bonus.saturating_add(u32::from(attack));
                            } else {
                                m.attack_bonus += u32::from(attack);
                            }
                            if priest_wide_stats {
                                priest_add_health_raw(m, u32::from(health));
                            } else {
                                m.health_bonus += u32::from(health);
                            }
                            events.push(Event::AttackGained(
                                InternalTarget::Minion(id),
                                attack,
                                self.card_of_target(InternalTarget::Minion(id)),
                            ));
                        }
                    }
                }
                EffectOp::BuffChosenMinionAndTaunt { attack, health }
                | EffectOp::BuffFriendlyBeastAndTaunt { attack, health } => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    let Some((owner, index)) = self.locate(id) else {
                        continue;
                    };
                    let already = self.minion_taunt(&self.p(owner).board[index]);
                    let m = &mut self.pm(owner).board[index];
                    if priest_wide_stats {
                        m.attack_bonus = m.attack_bonus.saturating_add(u32::from(attack));
                    } else {
                        m.attack_bonus += u32::from(attack);
                    }
                    if priest_wide_stats {
                        priest_add_health_raw(m, u32::from(health));
                    } else {
                        m.health_bonus += u32::from(health);
                    }
                    m.granted_taunt = true;
                    if attack > 0 {
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            attack,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                    if !already {
                        events.push(Event::TauntGained(
                            InternalTarget::Minion(id),
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                    self.recompute_auras();
                }
                EffectOp::GainManaCrystal => {
                    if self.p(actor).max_mana < 10 {
                        self.pm(actor).max_mana += 1;
                    } else if self.content.card(&"CS2_013t".into()).is_some() {
                        self.create_hand_card(actor, "CS2_013t".into(), events);
                    }
                }
                EffectOp::GainTwoManaCrystals => {
                    let p = self.pm(actor);
                    p.max_mana = p.max_mana.saturating_add(2).min(10);
                }
                EffectOp::DestroyChosenMinionOpponentDraws { count } => {
                    let Some(InternalTarget::Minion(target)) = chosen else {
                        continue;
                    };
                    if self.locate(target).is_some() {
                        self.checkpoint_with_destroyed(events, &[target]);
                        if self.state.outcome.is_some() {
                            break;
                        }
                        for _ in 0..count {
                            self.draw(actor.other(), events);
                        }
                    }
                }
                EffectOp::DestroyMurlocAndGainStats { attack, health } => {
                    if let Some(InternalTarget::Minion(target)) = chosen {
                        if self.locate(target).is_some_and(|(p, i)| {
                            self.def(&self.p(p).board[i].card.card).race == Some(Race::Murloc)
                        }) {
                            if let Some(source) = source.and_then(|id| self.locate(id)) {
                                let (p, i) = source;
                                if priest_wide_stats {
                                    self.pm(p).board[i].attack_bonus = self.pm(p).board[i]
                                        .attack_bonus
                                        .saturating_add(u32::from(attack));
                                } else {
                                    self.pm(p).board[i].attack_bonus += u32::from(attack);
                                }
                                if priest_wide_stats {
                                    priest_add_health_raw(
                                        &mut self.pm(p).board[i],
                                        u32::from(health),
                                    );
                                } else {
                                    self.pm(p).board[i].health_bonus += u32::from(health);
                                }
                            }
                            self.checkpoint_with_destroyed(events, &[target]);
                        }
                    }
                }
                EffectOp::BuffOtherMurlocsHealth { amount } => {
                    let targets: Vec<_> = PlayerId::ALL
                        .iter()
                        .flat_map(|owner| {
                            self.p(*owner)
                                .board
                                .iter()
                                .filter(|m| {
                                    Some(m.card.id) != source
                                        && self.def(&m.card.card).race == Some(Race::Murloc)
                                })
                                .map(|m| m.card.id)
                        })
                        .collect();
                    for id in targets {
                        if let Some((owner, index)) = self.locate(id) {
                            if priest_wide_stats {
                                priest_add_health_raw(
                                    &mut self.pm(owner).board[index],
                                    u32::from(amount),
                                );
                            } else {
                                self.pm(owner).board[index].health_bonus += u32::from(amount);
                            }
                        }
                    }
                }
                EffectOp::BuffAnyMinion { attack, health } => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if let Some((p, i)) = self.locate(id) {
                            if priest_wide_stats {
                                self.pm(p).board[i].attack_bonus = self.pm(p).board[i]
                                    .attack_bonus
                                    .saturating_add(u32::from(attack));
                            } else {
                                self.pm(p).board[i].attack_bonus += u32::from(attack);
                            }
                            if priest_wide_stats {
                                priest_add_health_raw(&mut self.pm(p).board[i], u32::from(health));
                            } else {
                                self.pm(p).board[i].health_bonus += u32::from(health);
                            }
                            events.push(Event::AttackGained(
                                InternalTarget::Minion(id),
                                attack,
                                self.card_of_target(InternalTarget::Minion(id)),
                            ));
                        }
                    }
                }
                EffectOp::SwapMinionAttackHealth => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if let Some((owner, index)) = self.locate(id) {
                            let body = &self.p(owner).board[index];
                            let old_attack = self.minion_attack(body);
                            let old_health =
                                self.minion_max_health(body).saturating_sub(body.damage);
                            if priest_wide_stats {
                                self.priest_swap_stats(id, old_attack, old_health);
                            } else {
                                let body = &mut self.pm(owner).board[index];
                                if old_health >= old_attack {
                                    if priest_wide_stats {
                                        body.attack_bonus = body
                                            .attack_bonus
                                            .saturating_add(old_health - old_attack);
                                    } else {
                                        body.attack_bonus += old_health - old_attack;
                                    }
                                } else {
                                    if priest_wide_stats {
                                        body.attack_reduction = body
                                            .attack_reduction
                                            .saturating_add(old_attack - old_health);
                                    } else {
                                        body.attack_reduction += old_attack - old_health;
                                    }
                                }
                                let max_health = old_health + body.damage;
                                if old_attack >= max_health {
                                    if priest_wide_stats {
                                        priest_add_health_raw(body, old_attack - max_health);
                                    } else {
                                        body.health_bonus += old_attack - max_health;
                                    }
                                } else {
                                    if priest_wide_stats {
                                        body.health_reduction = body
                                            .health_reduction
                                            .saturating_add(max_health - old_attack);
                                    } else {
                                        body.health_reduction += max_health - old_attack;
                                    }
                                }
                                body.damage = 0;
                            }
                        }
                    }
                }
                EffectOp::OpponentSpellsCostZeroNextTurn => {
                    self.pm(actor.other()).spells_free_next_turn = true;
                }
                EffectOp::GrantOpponentManaCrystal => {
                    let opponent = self.pm(actor.other());
                    opponent.max_mana = opponent.max_mana.saturating_add(1).min(10);
                }
                EffectOp::ReturnOtherFriendlyMinionToHand => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    if Some(id) == source {
                        continue;
                    }
                    let Some((owner, index)) = self.locate(id) else {
                        continue;
                    };
                    if owner != actor {
                        continue;
                    }
                    let returned = self.pm(owner).board.remove(index).card;
                    let card = returned.card.clone();
                    if self.p(owner).hand.len() >= 10 {
                        self.pm(owner).graveyard.push(returned);
                        let e = self.burned_event(owner, card);
                        events.push(e);
                    } else {
                        self.pm(owner).hand.push(returned);
                        events.push(Event::Returned(owner, card));
                    }
                    self.recompute_auras();
                    self.refresh_handles();
                }
                EffectOp::BuffDamagedMinion { attack, health }
                | EffectOp::BuffFriendlyMinion { attack, health } => {
                    let priest = self.priest_rules();
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if let Some((p, i)) = self.locate(id) {
                            if priest_wide_stats {
                                self.pm(p).board[i].attack_bonus = self.pm(p).board[i]
                                    .attack_bonus
                                    .saturating_add(u32::from(attack));
                            } else {
                                self.pm(p).board[i].attack_bonus += u32::from(attack);
                            }
                            if priest {
                                let m = &mut self.pm(p).board[i];
                                m.health_bonus = m.health_bonus.saturating_add(u32::from(health));
                                if let Some(max) = m.set_max_health.as_mut() {
                                    *max = max.saturating_add(u32::from(health));
                                }
                            } else {
                                if priest_wide_stats {
                                    priest_add_health_raw(
                                        &mut self.pm(p).board[i],
                                        u32::from(health),
                                    );
                                } else {
                                    self.pm(p).board[i].health_bonus += u32::from(health);
                                }
                            }
                            events.push(Event::AttackGained(
                                InternalTarget::Minion(id),
                                attack,
                                self.card_of_target(InternalTarget::Minion(id)),
                            ));
                        }
                    }
                }
                EffectOp::GainAttackAndCharge { attack } => {
                    if let Some(InternalTarget::Minion(id)) = chosen {
                        if let Some((owner, index)) = self.locate(id) {
                            if priest_wide_stats {
                                self.pm(owner).board[index].attack_bonus = self.pm(owner).board
                                    [index]
                                    .attack_bonus
                                    .saturating_add(u32::from(attack));
                            } else {
                                self.pm(owner).board[index].attack_bonus += u32::from(attack);
                            }
                            self.pm(owner).board[index].granted_charge = true;
                            events.push(Event::AttackGained(
                                InternalTarget::Minion(id),
                                attack,
                                self.card_of_target(InternalTarget::Minion(id)),
                            ));
                        }
                    }
                }
                EffectOp::GainAttackAndDamage { attack, damage } => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    // The pinned 2015 scripts apply the enchantment before Hit.
                    let Some((owner, index)) = self.locate(id) else {
                        continue;
                    };
                    if priest_wide_stats {
                        self.pm(owner).board[index].attack_bonus = self.pm(owner).board[index]
                            .attack_bonus
                            .saturating_add(u32::from(attack));
                    } else {
                        self.pm(owner).board[index].attack_bonus += u32::from(attack);
                    }
                    events.push(Event::AttackGained(
                        InternalTarget::Minion(id),
                        attack,
                        self.card_of_target(InternalTarget::Minion(id)),
                    ));
                    let amount = u32::from(damage)
                        + if is_spell {
                            u32::from(self.spell_damage(actor))
                        } else {
                            0
                        };
                    self.damage(InternalTarget::Minion(id), amount, origin.as_ref(), events);
                }
                EffectOp::DamageAndFreezeAdjacent { amount } => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    let Some((owner, index)) = self.locate(id) else {
                        continue;
                    };
                    let targets: Vec<_> = self.p(owner).board
                        [index.saturating_sub(1)..(index + 2).min(self.p(owner).board.len())]
                        .iter()
                        .map(|m| InternalTarget::Minion(m.card.id))
                        .collect();
                    let amount = u32::from(amount) + u32::from(self.spell_damage(actor));
                    self.damage_batch(&targets, amount, origin.as_ref(), events);
                    for target in targets {
                        self.freeze(target, events);
                    }
                }
                EffectOp::DamageRandomMissiles { count } => {
                    let count = u32::from(count) + u32::from(self.spell_damage(actor));
                    for _ in 0..count {
                        let enemy = actor.other();
                        // A dying body remains in play until the shared checkpoint,
                        // but random damage never selects it again.
                        let mut pool = Vec::new();
                        if self.p(enemy).health > 0 {
                            pool.push(InternalTarget::Hero(enemy));
                        }
                        pool.extend(
                            self.p(enemy)
                                .board
                                .iter()
                                .filter(|m| m.damage < self.minion_max_health(m))
                                .map(|m| InternalTarget::Minion(m.card.id)),
                        );
                        if pool.is_empty() {
                            break;
                        }
                        let target = pool[self.state.rng.below(pool.len())];
                        // Spell power increases count, never this individual hit.
                        self.damage(target, 1, origin.as_ref(), events);
                    }
                }
                EffectOp::DamageRandomOtherCharacters { count } => {
                    let source_id = source;
                    for _ in 0..count {
                        // Dying bodies stay in play until the shared checkpoint
                        // but are never selected again; the source is excluded.
                        let mut pool = Vec::new();
                        for p in PlayerId::ALL {
                            if self.p(p).health > 0 {
                                pool.push(InternalTarget::Hero(p));
                            }
                            pool.extend(
                                self.p(p)
                                    .board
                                    .iter()
                                    .filter(|m| Some(m.card.id) != source_id)
                                    .filter(|m| m.damage < self.minion_max_health(m))
                                    .map(|m| InternalTarget::Minion(m.card.id)),
                            );
                        }
                        if pool.is_empty() {
                            break;
                        }
                        let target = pool[self.state.rng.below(pool.len())];
                        self.damage(target, 1, origin.as_ref(), events);
                    }
                }
                EffectOp::FreezeOrDamageIfFrozen { amount } => {
                    let Some(target) = chosen else {
                        continue;
                    };
                    let frozen = match target {
                        InternalTarget::Hero(owner) => self.p(owner).frozen,
                        InternalTarget::Minion(id) => self
                            .locate(id)
                            .is_some_and(|(owner, i)| self.p(owner).board[i].frozen),
                    };
                    if frozen {
                        let amount = u32::from(amount) + u32::from(self.spell_damage(actor));
                        self.damage(target, amount, origin.as_ref(), events);
                    } else {
                        self.freeze(target, events);
                    }
                }
                EffectOp::DamageAndDrawIfSurvives { amount } => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    let amount = u32::from(amount) + u32::from(self.spell_damage(actor));
                    self.damage(InternalTarget::Minion(id), amount, origin.as_ref(), events);
                    // Test the original entity before the shared Death Phase;
                    // a replacement body from a deathrattle is not survival.
                    if self.locate(id).is_some_and(|(owner, index)| {
                        let minion = &self.p(owner).board[index];
                        minion.damage < self.minion_max_health(minion)
                    }) {
                        self.draw(actor, events);
                    }
                }
                EffectOp::DamageIfFriendlyBeast { normal, with_beast } => {
                    if let Some(target) = chosen {
                        let beast = self.p(actor).board.iter().any(|m| {
                            m.damage < self.minion_max_health(m)
                                && self.def(&m.card.card).race == Some(Race::Beast)
                        });
                        let amount = u32::from(if beast { with_beast } else { normal })
                            + u32::from(self.spell_damage(actor));
                        self.damage(target, amount, origin.as_ref(), events);
                    }
                }
                EffectOp::DamageChosenAndAdjacent { primary, adjacent } => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    let Some((owner, index)) = self.locate(id) else {
                        continue;
                    };
                    let board = &self.p(owner).board;
                    let targets: Vec<_> = board
                        [index.saturating_sub(1)..(index + 2).min(board.len())]
                        .iter()
                        .map(|m| InternalTarget::Minion(m.card.id))
                        .collect();
                    let bonus = u32::from(self.spell_damage(actor));
                    let hits: Vec<_> = targets
                        .into_iter()
                        .map(|target| {
                            let amount = u32::from(
                                if matches!(target, InternalTarget::Minion(other) if other == id) {
                                    primary
                                } else {
                                    adjacent
                                },
                            ) + bonus;
                            (
                                target,
                                self.damage_raw(target, amount, origin.as_ref(), events),
                            )
                        })
                        .collect();
                    self.minion_damage_triggers(&hits, events);
                }
                EffectOp::SwipeEnemyCharacters { primary, others } => {
                    let Some(chosen) = chosen else { continue };
                    let enemy = actor.other();
                    let spell_bonus = u32::from(self.spell_damage(actor));
                    // Snapshot targets and spell power before damage triggers. Apply all
                    // damage first, then triggers; deaths resolve at the spell checkpoint.
                    let targets = std::iter::once(InternalTarget::Hero(enemy))
                        .chain(
                            self.p(enemy)
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id)),
                        )
                        .collect::<Vec<_>>();
                    let hits = targets
                        .iter()
                        .map(|&target| {
                            let primary_target = matches!((target, chosen),
                            (InternalTarget::Hero(a), InternalTarget::Hero(b)) if a == b)
                                || matches!((target, chosen),
                                (InternalTarget::Minion(a), InternalTarget::Minion(b)) if a == b);
                            let amount = u32::from(if primary_target { primary } else { others })
                                + spell_bonus;
                            (
                                target,
                                self.damage_raw(target, amount, origin.as_ref(), events),
                            )
                        })
                        .collect::<Vec<_>>();
                    self.minion_damage_triggers(&hits, events);
                }
                EffectOp::DamageEqualToHeroAttack => {
                    let Some(InternalTarget::Minion(id)) = chosen else {
                        continue;
                    };
                    let amount = self
                        .attack_value(InternalTarget::Hero(actor))
                        .saturating_add(u32::from(self.spell_damage(actor)));
                    self.damage(InternalTarget::Minion(id), amount, origin.as_ref(), events);
                }
                EffectOp::DamageEqualToArmor => {
                    let Some(target) = chosen else { continue };
                    // Capture before damage triggers can award additional armor.
                    let amount = self
                        .p(actor)
                        .armor
                        .saturating_add(u32::from(self.spell_damage(actor)));
                    self.damage(target, amount, origin.as_ref(), events);
                }
                EffectOp::DamageByHeroHealth {
                    threshold,
                    amount,
                    low_health_amount,
                } => {
                    let Some(target) = chosen else { continue };
                    let amount = if self.p(actor).health <= i32::from(threshold) {
                        low_health_amount
                    } else {
                        amount
                    };
                    let amount = u32::from(amount) + u32::from(self.spell_damage(actor));
                    self.damage(target, amount, origin.as_ref(), events);
                }
                EffectOp::Damage { amount, target } => {
                    let amount = u32::from(amount)
                        + if is_spell {
                            u32::from(self.spell_damage(actor))
                        } else {
                            0
                        };
                    let t = match target {
                        EffectTarget::Chosen => {
                            let Some(t) = chosen else { continue };
                            t
                        }
                        EffectTarget::ActingHero => InternalTarget::Hero(actor),
                        EffectTarget::OpposingHero => InternalTarget::Hero(actor.other()),
                    };
                    self.damage(t, amount, origin.as_ref(), events);
                }
                EffectOp::DamageChosenAndDraw { amount, count } => {
                    if let Some(target) = chosen {
                        let amount = u32::from(amount) + u32::from(self.spell_damage(actor));
                        self.damage(target, amount, origin.as_ref(), events);
                        for _ in 0..count {
                            self.draw(actor, events);
                        }
                    }
                }
                EffectOp::DamageAllCharactersExceptCard { amount, except } => {
                    let amount = u32::from(amount) + u32::from(self.spell_damage(actor));
                    let mut targets = Vec::new();
                    for owner in PlayerId::ALL {
                        targets.push(InternalTarget::Hero(owner));
                        targets.extend(
                            self.p(owner)
                                .board
                                .iter()
                                .filter(|m| m.card.card != except)
                                .map(|m| InternalTarget::Minion(m.card.id)),
                        );
                    }
                    self.damage_batch(&targets, amount, origin.as_ref(), events);
                }
                EffectOp::DamageRandomEnemyMinions { amount, count } => {
                    let amount = u32::from(amount)
                        + if is_spell {
                            u32::from(self.spell_damage(actor))
                        } else {
                            0
                        };
                    let mut pool: Vec<_> = self
                        .p(actor.other())
                        .board
                        .iter()
                        .map(|m| m.card.id)
                        .collect();
                    let mut chosen = Vec::new();
                    for _ in 0..usize::from(count).min(pool.len()) {
                        let index = self.state.rng.below(pool.len());
                        chosen.push(pool.remove(index));
                    }
                    // Apply damage in public board order, after choosing the full set.
                    let targets = self
                        .p(actor.other())
                        .board
                        .iter()
                        .map(|m| m.card.id)
                        .filter(|id| chosen.contains(id))
                        .map(InternalTarget::Minion)
                        .collect::<Vec<_>>();
                    self.damage_batch(&targets, amount, origin.as_ref(), events);
                }
                EffectOp::DamageMinions { amount, scope } => {
                    // Snapshot the modifier for the whole batch, even if its source dies in it.
                    let amount = u32::from(amount)
                        + if is_spell {
                            u32::from(self.spell_damage(actor))
                        } else {
                            0
                        };
                    // Snapshot the entire batch before applying damage. All damage events
                    // precede its death checkpoint; never remove minions mid-iteration.
                    let targets: Vec<_> = [actor, actor.other()]
                        .into_iter()
                        .filter(|p| scope == MinionScope::All || *p != actor)
                        .flat_map(|p| {
                            self.p(p)
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id))
                        })
                        .collect();
                    self.damage_batch(&targets, amount, origin.as_ref(), events);
                }
                EffectOp::Heal { amount, target } => {
                    let t = match target {
                        EffectTarget::Chosen => {
                            let Some(t) = chosen else { continue };
                            t
                        }
                        EffectTarget::ActingHero => InternalTarget::Hero(actor),
                        EffectTarget::OpposingHero => InternalTarget::Hero(actor.other()),
                    };
                    self.heal(t, amount, origin.as_ref(), events);
                }
                EffectOp::Armor { amount } => {
                    self.pm(actor).armor += u32::from(amount);
                    events.push(Event::Armor(actor, amount));
                    self.workshop_armor(actor);
                }
                EffectOp::DrawForDamagedFriendlyCharacters => {
                    // Snapshot before drawing: fatigue cannot increase this cast's count.
                    let count = usize::from(self.p(actor).health < 30)
                        + self.p(actor).board.iter().filter(|m| m.damage > 0).count();
                    for _ in 0..count {
                        self.draw(actor, events);
                    }
                }
                EffectOp::Flare => {
                    for owner in PlayerId::ALL {
                        for minion in &mut self.pm(owner).board {
                            if minion.stealth {
                                events.push(Event::Revealed(
                                    InternalTarget::Minion(minion.card.id),
                                    Some(minion.card.card.clone()),
                                ));
                                minion.stealth = false;
                                minion.concealed_until = None;
                            }
                        }
                    }
                    let destroyed = std::mem::take(&mut self.pm(actor.other()).secrets);
                    for secret in destroyed {
                        events.push(Event::SecretDestroyed(
                            actor.other(),
                            secret.card.card.clone(),
                        ));
                        self.pm(actor.other()).graveyard.push(secret.card);
                    }
                    self.draw(actor, events);
                    self.refresh_handles();
                }
                EffectOp::Tracking => {
                    let mut cards = Vec::new();
                    for _ in 0..3 {
                        if let Some(card) = self.pm(actor).deck.pop() {
                            cards.push(card);
                        } else {
                            break;
                        }
                    }
                    if !cards.is_empty() {
                        self.state.pending_tracking = Some((actor, cards));
                    }
                }
                EffectOp::DrawForBothPlayers { count } => {
                    for player in [actor, actor.other()] {
                        for _ in 0..count {
                            self.draw(player, events);
                        }
                    }
                }
                EffectOp::Draw { count } => {
                    if draw_sequence_batches {
                        for _ in 0..count {
                            self.draw(actor, events);
                        }
                    } else {
                        for _ in 0..count {
                            self.draw(actor, events);
                            self.checkpoint(events);
                            if self.state.outcome.is_some() {
                                break;
                            }
                        }
                    }
                }
                EffectOp::TemporaryMana { amount } => {
                    let p = self.pm(actor);
                    p.mana = (p.mana + amount).min(10);
                }
            }
            self.checkpoint(events);
            if self.state.outcome.is_some() {
                break;
            }
        }
    }
    fn freeze(&mut self, target: InternalTarget, events: &mut Vec<Event>) {
        let frozen = match target {
            InternalTarget::Hero(p) => &mut self.pm(p).frozen,
            InternalTarget::Minion(id) => {
                let Some((p, i)) = self.locate(id) else {
                    return;
                };
                &mut self.pm(p).board[i].frozen
            }
        };
        if !*frozen {
            *frozen = true;
            events.push(Event::Frozen(target, self.card_of_target(target)));
        }
    }
    /// Runs the end-of-turn triggers of both players in the End of Turn Phase,
    /// after the freeze thaw. The rulebook's dominant-player-first rule means the
    /// active player's triggers queue first, and within one board by public play
    /// order. The phase's queue is fixed while it resolves; a source removed
    /// by an earlier trigger does not resolve its own queued trigger.
    fn end_of_turn_triggers(&mut self, actor: PlayerId, events: &mut Vec<Event>) {
        if self.workshop() {
            self.workshop_end(actor, events);
        }
        let priest_wide_stats = self.priest_rules();
        let historical_timing = rules_profile(&self.content.identity().ruleset_id)
            .is_some_and(|(level, _)| level >= 76);
        for p in [actor, actor.other()] {
            let mut triggered: Vec<(u32, EntityId, Vec<EffectOp>)> = self
                .p(p)
                .board
                .iter()
                .filter(|m| {
                    if m.copy_at_end && !m.silenced {
                        return true;
                    }
                    if m.silenced || self.def(&m.card.card).end_of_turn.is_empty() {
                        return false;
                    }
                    // 4944 Gruul and 6284 Kel'Thuzad say "each turn";
                    // all other implemented end-turn minions say "your turn".
                    // Keep v66's old queue unchanged for its recorded replays.
                    !historical_timing
                        || p == actor
                        || matches!(m.card.card.0.as_str(), "NEW1_038" | "FP1_013")
                })
                .map(|m| {
                    (
                        m.play_order,
                        m.card.id,
                        self.def(&m.card.card).end_of_turn.clone(),
                    )
                })
                .collect();
            triggered.sort_by_key(|(order, id, _)| (*order, id.0));
            for (_, id, effects) in triggered {
                // A trigger whose source left play during this phase does not
                // resolve.
                if self.locate(id).is_none_or(|(owner, _)| owner != p) {
                    continue;
                }
                let origin = self
                    .card_of_target(InternalTarget::Minion(id))
                    .map(|card| LogSource::Card { owner: p, card });
                self.resolve_end_copy(p, id, events);
                for effect in &effects {
                    match effect {
                        EffectOp::Heal { amount, .. } if self.workshop() => self.priest_heal(
                            InternalTarget::Hero(p),
                            u32::from(*amount),
                            origin.as_ref(),
                            events,
                        ),
                        EffectOp::Draw { count } if self.shaman_rules() => {
                            for _ in 0..*count {
                                self.draw(p, events);
                            }
                            self.checkpoint(events);
                        }
                        EffectOp::CreateRandomDreamCard { cards } => {
                            if self.p(p).hand.len() < 10 {
                                let card = cards[self.state.rng.below(cards.len())].clone();
                                self.create_hand_card(p, card, events);
                            } else {
                                events.push(Event::CreationFailed(p));
                            }
                        }
                        EffectOp::SummonMinionsDiedThisTurn => {
                            self.summon_died_this_turn(p, events);
                        }
                        EffectOp::BuffSelfIfSecret { attack, health } => {
                            if self.p(p).secrets.is_empty() {
                                continue;
                            }
                            if let Some((owner, index)) = self.locate(id) {
                                if priest_wide_stats {
                                    self.pm(owner).board[index].attack_bonus = self.pm(owner).board
                                        [index]
                                        .attack_bonus
                                        .saturating_add(u32::from(*attack));
                                } else {
                                    self.pm(owner).board[index].attack_bonus += u32::from(*attack);
                                }
                                if priest_wide_stats {
                                    priest_add_health_raw(
                                        &mut self.pm(owner).board[index],
                                        u32::from(*health),
                                    );
                                } else {
                                    self.pm(owner).board[index].health_bonus += u32::from(*health);
                                }
                                let card = self.card_of_target(InternalTarget::Minion(id));
                                events.push(Event::AttackGained(
                                    InternalTarget::Minion(id),
                                    *attack,
                                    card,
                                ));
                            }
                        }
                        EffectOp::BuffRandomFriendlyMinion { attack, health } => {
                            let candidates: Vec<EntityId> = self
                                .p(p)
                                .board
                                .iter()
                                .filter(|m| m.card.id != id)
                                .map(|m| m.card.id)
                                .collect();
                            if candidates.is_empty() {
                                continue;
                            }
                            let picked = candidates[self.state.rng.below(candidates.len())];
                            if let Some((owner, index)) = self.locate(picked) {
                                if priest_wide_stats {
                                    self.pm(owner).board[index].attack_bonus = self.pm(owner).board
                                        [index]
                                        .attack_bonus
                                        .saturating_add(u32::from(*attack));
                                } else {
                                    self.pm(owner).board[index].attack_bonus += u32::from(*attack);
                                }
                                if priest_wide_stats {
                                    priest_add_health_raw(
                                        &mut self.pm(owner).board[index],
                                        u32::from(*health),
                                    );
                                } else {
                                    self.pm(owner).board[index].health_bonus += u32::from(*health);
                                }
                                if *attack > 0 {
                                    let card = self.card_of_target(InternalTarget::Minion(picked));
                                    events.push(Event::AttackGained(
                                        InternalTarget::Minion(picked),
                                        *attack,
                                        card,
                                    ));
                                }
                            }
                        }
                        EffectOp::BuffRandomMinion { attack, health } => {
                            let candidates: Vec<_> = PlayerId::ALL
                                .iter()
                                .flat_map(|owner| self.p(*owner).board.iter().map(|m| m.card.id))
                                .collect();
                            if !candidates.is_empty() {
                                let picked = candidates[self.state.rng.below(candidates.len())];
                                if let Some((owner, index)) = self.locate(picked) {
                                    if priest_wide_stats {
                                        self.pm(owner).board[index].attack_bonus =
                                            self.pm(owner).board[index]
                                                .attack_bonus
                                                .saturating_add(u32::from(*attack));
                                    } else {
                                        self.pm(owner).board[index].attack_bonus +=
                                            u32::from(*attack);
                                    }
                                    if priest_wide_stats {
                                        priest_add_health_raw(
                                            &mut self.pm(owner).board[index],
                                            u32::from(*health),
                                        );
                                    } else {
                                        self.pm(owner).board[index].health_bonus +=
                                            u32::from(*health);
                                    }
                                    let card = self.card_of_target(InternalTarget::Minion(picked));
                                    events.push(Event::AttackGained(
                                        InternalTarget::Minion(picked),
                                        *attack,
                                        card,
                                    ));
                                }
                            }
                        }
                        EffectOp::HealRandomDamagedCharacter { amount } => {
                            let mut candidates: Vec<_> = vec![];
                            for owner in PlayerId::ALL {
                                if self.p(owner).health < 30 {
                                    candidates.push(InternalTarget::Hero(owner));
                                }
                                candidates.extend(
                                    self.p(owner)
                                        .board
                                        .iter()
                                        .filter(|m| m.damage > 0)
                                        .map(|m| InternalTarget::Minion(m.card.id)),
                                );
                            }
                            if !candidates.is_empty() {
                                let target = candidates[self.state.rng.below(candidates.len())];
                                self.heal(target, *amount, origin.as_ref(), events);
                            }
                        }
                        EffectOp::HealFriendlyMinionsAtOwnTurnEnd { amount } => {
                            if p != actor {
                                continue;
                            }
                            let targets: Vec<EntityId> = self
                                .p(p)
                                .board
                                .iter()
                                .filter(|m| m.damage < self.minion_max_health(m))
                                .map(|m| m.card.id)
                                .collect();
                            if self.priest_rules() {
                                self.priest_plan(
                                    p,
                                    false,
                                    origin.as_ref(),
                                    vec![],
                                    targets
                                        .into_iter()
                                        .map(|id| (InternalTarget::Minion(id), u32::from(*amount)))
                                        .collect(),
                                    events,
                                );
                            } else {
                                for target in targets {
                                    self.heal(
                                        InternalTarget::Minion(target),
                                        *amount,
                                        origin.as_ref(),
                                        events,
                                    );
                                }
                            }
                        }
                        EffectOp::DamageAllOtherCharacters { amount } => {
                            let others: Vec<EntityId> = PlayerId::ALL
                                .iter()
                                .flat_map(|owner| {
                                    self.p(*owner)
                                        .board
                                        .iter()
                                        .filter(|m| m.card.id != id)
                                        .map(|m| m.card.id)
                                })
                                .collect();
                            for target in others {
                                self.damage(
                                    InternalTarget::Minion(target),
                                    u32::from(*amount),
                                    origin.as_ref(),
                                    events,
                                );
                            }
                            self.damage(
                                InternalTarget::Hero(p),
                                u32::from(*amount),
                                origin.as_ref(),
                                events,
                            );
                            self.damage(
                                InternalTarget::Hero(p.other()),
                                u32::from(*amount),
                                origin.as_ref(),
                                events,
                            );
                        }
                        // Ragnaros: one random enemy character, hero or minion.
                        EffectOp::DamageRandomEnemyCharacter { amount } => {
                            let mut targets: Vec<InternalTarget> = self
                                .p(p.other())
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id))
                                .collect();
                            targets.push(InternalTarget::Hero(p.other()));
                            let picked = targets[self.state.rng.below(targets.len())];
                            self.damage(picked, u32::from(*amount), origin.as_ref(), events);
                            self.checkpoint(events);
                        }
                        EffectOp::BuffSelf { .. }
                        | EffectOp::DamageSelf { .. }
                        | EffectOp::SummonToken { .. } => {
                            self.effects_from(
                                p,
                                std::slice::from_ref(effect),
                                None,
                                false,
                                Some(id),
                                origin.clone(),
                                events,
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
        for p in PlayerId::ALL {
            for m in &mut self.pm(p).board {
                m.temporary_attack_bonus = 0;
                m.immune_this_turn = false;
            }
        }
    }
    /// "After you cast a spell" triggers. They resolve after the spell and its
    /// deaths settle, in the controller's play order. A source that has left
    /// play (or was silenced) does not resolve (Wild Pyromancer, Violet
    /// Teacher, Mana Addict).
    fn spell_resolved_triggers(&mut self, actor: PlayerId, events: &mut Vec<Event>) {
        #[derive(Clone)]
        enum SpellTrigger {
            DamageAllMinions(u8),
            Summon(CardId),
            TemporaryAttack(u8),
        }
        let mut queued: Vec<(u32, EntityId, SpellTrigger)> = self
            .p(actor)
            .board
            .iter()
            .filter(|m| !m.silenced)
            .filter_map(|m| {
                let def = self.def(&m.card.card);
                let trigger = if def.spell_cast_damage_all_minions > 0 {
                    SpellTrigger::DamageAllMinions(def.spell_cast_damage_all_minions)
                } else if let Some(card) = def.spell_cast_summon_card.clone() {
                    SpellTrigger::Summon(card)
                } else if def.spell_cast_temporary_attack > 0 {
                    SpellTrigger::TemporaryAttack(def.spell_cast_temporary_attack)
                } else {
                    return None;
                };
                Some((m.play_order, m.card.id, trigger))
            })
            .collect();
        queued.sort_by_key(|(order, id, _)| (*order, id.0));
        let mut dealt_damage = false;
        for (_, id, trigger) in queued {
            if self.state.outcome.is_some() {
                break;
            }
            if !self.locate(id).is_some_and(|(owner, index)| {
                owner == actor && !self.p(owner).board[index].silenced
            }) {
                continue;
            }
            let origin = self
                .card_of_target(InternalTarget::Minion(id))
                .map(|card| LogSource::Card { owner: actor, card });
            match trigger {
                SpellTrigger::DamageAllMinions(amount) => {
                    let targets: Vec<EntityId> = PlayerId::ALL
                        .iter()
                        .flat_map(|p| self.p(*p).board.iter().map(|m| m.card.id))
                        .collect();
                    for target in targets {
                        self.damage(
                            InternalTarget::Minion(target),
                            u32::from(amount),
                            origin.as_ref(),
                            events,
                        );
                    }
                    dealt_damage = true;
                }
                SpellTrigger::Summon(card) => {
                    let position = self.p(actor).board.len();
                    self.summon_token(actor, &card, position, events);
                }
                SpellTrigger::TemporaryAttack(amount) => {
                    if let Some((owner, index)) = self.locate(id) {
                        self.pm(owner).board[index].temporary_attack_bonus += u32::from(amount);
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            amount,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                }
            }
        }
        if dealt_damage {
            self.checkpoint(events);
        }
    }
    /// Summons a fresh copy of every friendly minion that died this turn, in the
    /// order those death events were created (rulebook: Kel'Thuzad revives in
    /// death creation order, unlike the play order other effects use). A full
    /// board refuses each summon without creating an entity, and the death
    /// events stay in the cache, so they can be revived again.
    fn summon_died_this_turn(&mut self, owner: PlayerId, events: &mut Vec<Event>) {
        let turn = self.state.turn;
        let dead: Vec<CardId> = self
            .state
            .death_log
            .iter()
            .filter(|record| record.turn == turn && record.owner == owner)
            .map(|record| record.card.clone())
            .collect();
        for card in dead {
            let right_side = self.p(owner).board.len();
            let _ = self.summon_token(owner, &card, right_side, events);
        }
    }
    fn thaw_end_turn(&mut self, actor: PlayerId, events: &mut Vec<Event>) {
        // v4 follows the pinned 2014 simulator's unused-attack rule, including
        // its fresh-minion edge; not yet verified against build 4944 itself.
        if self.p(actor).frozen && self.p(actor).hero_attacks == 0 {
            self.pm(actor).frozen = false;
            events.push(Event::Thawed(InternalTarget::Hero(actor), None));
        }
        for minion in &mut self.pm(actor).board {
            if minion.frozen && minion.attacks == 0 {
                minion.frozen = false;
                events.push(Event::Thawed(
                    InternalTarget::Minion(minion.card.id),
                    Some(minion.card.card.clone()),
                ));
            }
        }
    }
    // Damage is collected before triggers for simultaneous batches. No trigger in
    // this slice creates damage, summons, changes control or removes a source.
    // Mortally wounded sources remain eligible until the next Death Phase.
    fn minion_damage_triggers(&mut self, hits: &[(InternalTarget, bool)], events: &mut Vec<Event>) {
        if self.workshop() {
            self.workshop_hit(hits, events);
        }
        let priest_wide_stats = self.priest_rules();
        if !rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 35)
        {
            return;
        }
        let mut damaged: Vec<_> = hits
            .iter()
            .filter_map(|(target, hit)| {
                if !hit {
                    return None;
                }
                let InternalTarget::Minion(id) = target else {
                    return None;
                };
                self.locate(*id)
                    .map(|(owner, index)| (self.p(owner).board[index].play_order, owner, *id))
            })
            .collect();
        damaged.sort_by_key(|(order, ..)| *order);
        if damaged.is_empty() {
            return;
        }
        let mut sources = Vec::new();
        for owner in [PlayerId::One, PlayerId::Two] {
            for m in &self.p(owner).board {
                if m.silenced {
                    continue;
                }
                let def = self.def(&m.card.card);
                if def.friendly_minion_damage_armor > 0
                    || def.minion_damage_attack > 0
                    || def.self_damage_draw > 0
                    || def.self_damage_attack > 0
                {
                    sources.push((
                        m.play_order,
                        owner,
                        m.card.id,
                        def.friendly_minion_damage_armor,
                        def.minion_damage_attack,
                        def.self_damage_draw,
                        def.self_damage_attack,
                    ));
                }
            }
        }
        sources.sort_by_key(|(order, ..)| *order);
        for (_, damaged_owner, damaged_id) in damaged {
            for &(_, owner, id, armor, attack, draw, self_attack) in &sources {
                let attack = attack + if id == damaged_id { self_attack } else { 0 };
                if draw > 0 && id == damaged_id {
                    for _ in 0..draw {
                        self.draw(owner, events);
                    }
                }
                if armor > 0 && owner == damaged_owner {
                    self.pm(owner).armor += u32::from(armor);
                    events.push(Event::Armor(owner, armor));
                    self.workshop_armor(owner);
                }
                if attack > 0 {
                    let (owner, index) = self
                        .locate(id)
                        .expect("damage triggers retain their sources");
                    if priest_wide_stats {
                        self.pm(owner).board[index].attack_bonus = self.pm(owner).board[index]
                            .attack_bonus
                            .saturating_add(u32::from(attack));
                    } else {
                        self.pm(owner).board[index].attack_bonus += u32::from(attack);
                    }
                    events.push(Event::AttackGained(
                        InternalTarget::Minion(id),
                        attack,
                        self.card_of_target(InternalTarget::Minion(id)),
                    ));
                }
            }
        }
    }
    fn damage_batch(
        &mut self,
        targets: &[InternalTarget],
        amount: u32,
        source: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        let amount = amount.saturating_mul(self.priest_damage_multiplier(source));
        let hits: Vec<_> = targets
            .iter()
            .map(|&target| {
                (
                    target,
                    self.damage_raw_unscaled(target, amount, source, events),
                )
            })
            .collect();
        self.minion_damage_triggers(&hits, events);
    }
    fn damage(
        &mut self,
        target: InternalTarget,
        amount: u32,
        source: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) -> bool {
        let hit = self.damage_raw(target, amount, source, events);
        self.minion_damage_triggers(&[(target, hit)], events);
        hit
    }
    /// The only place a damage event is emitted, so both life numbers and the
    /// armor split are captured here: armor swallows its share and only the
    /// remainder reaches health.
    fn damage_raw(
        &mut self,
        target: InternalTarget,
        amount: u32,
        source: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) -> bool {
        let amount = amount.saturating_mul(self.priest_damage_multiplier(source));
        self.damage_raw_unscaled(target, amount, source, events)
    }
    fn damage_raw_unscaled(
        &mut self,
        target: InternalTarget,
        mut amount: u32,
        source: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) -> bool {
        if amount == 0 {
            return false;
        }
        let priest = self.priest_rules();
        let mut armor_absorbed = 0u32;
        let (life_before, life_after) = match target {
            InternalTarget::Hero(p) => {
                if self.p(p).immune
                    || self.machine_count(p, Workshop::DemonShield) > 0
                    || self.state.longbow_attack_window == Some(p)
                {
                    events.push(Event::Prevented {
                        source: source.cloned(),
                        target,
                        target_card: self.card_of_target(target),
                        target_owner: self.owner_of_target(target),
                        amount,
                        cause: PreventCause::Immune,
                    });
                    return false;
                }
                let fatal = amount
                    >= self
                        .p(p)
                        .armor
                        .saturating_add(self.p(p).health.max(0) as u32);
                if fatal && self.consume_ice_block(p, events) {
                    // After the consume, so the secret is revealed first: the
                    // log reads "secret revealed, then the hit was prevented".
                    events.push(Event::Prevented {
                        source: source.cloned(),
                        target,
                        target_card: self.card_of_target(target),
                        target_owner: self.owner_of_target(target),
                        amount,
                        cause: PreventCause::IceBlock,
                    });
                    return false;
                }
                let p = self.pm(p);
                let before = p.health;
                let absorbed = p.armor.min(amount);
                p.armor -= absorbed;
                armor_absorbed = absorbed;
                if priest {
                    p.health = (i64::from(p.health) - i64::from(amount - absorbed))
                        .max(i64::from(i32::MIN)) as i32;
                } else {
                    p.health -= (amount - absorbed) as i32;
                }
                (before, p.health)
            }
            InternalTarget::Minion(id) => {
                let Some((p, i)) = self.locate(id) else {
                    return false;
                };
                if self.p(p).board[i].immune_this_turn {
                    events.push(Event::Prevented {
                        source: source.cloned(),
                        target,
                        target_card: self.card_of_target(target),
                        target_owner: self.owner_of_target(target),
                        amount,
                        cause: PreventCause::Immune,
                    });
                    return false;
                }
                if self.p(p).board[i].divine_shield {
                    self.pm(p).board[i].divine_shield = false;
                    events.push(Event::ShieldLost(
                        target,
                        self.card_of_target(target),
                        Some(amount),
                    ));
                    return false;
                }
                // Remaining health never reads below zero: a lethal hit reports
                // exactly zero, not the amount of overkill.
                let before = {
                    let m = &self.p(p).board[i];
                    remaining_health(self.minion_max_health(m), m.damage)
                };
                let m = &self.p(p).board[i];
                if m.minimum_health_one {
                    amount = amount.min(
                        self.minion_max_health(m)
                            .saturating_sub(m.damage)
                            .saturating_sub(1),
                    );
                    if amount == 0 {
                        return false;
                    }
                }
                if priest {
                    self.pm(p).board[i].damage = self.p(p).board[i].damage.saturating_add(amount);
                } else {
                    self.pm(p).board[i].damage += amount;
                }
                let m = &self.p(p).board[i];
                (
                    before,
                    remaining_health(self.minion_max_health(m), m.damage),
                )
            }
        };
        events.push(Event::Damage {
            source: source.cloned(),
            target,
            target_card: self.card_of_target(target),
            target_owner: self.owner_of_target(target),
            amount,
            life_before,
            life_after,
            armor_absorbed,
        });
        if let InternalTarget::Hero(owner) = target {
            self.paladin_reflect_damage(owner, amount, events);
        }
        true
    }
    fn heal(
        &mut self,
        target: InternalTarget,
        amount: u8,
        source: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        if self.priest_rules() {
            self.priest_heal(target, u32::from(amount), source, events);
            return;
        }
        let (restored, life_before, life_after) = match target {
            InternalTarget::Hero(p) => {
                let p = self.pm(p);
                let old = p.health;
                p.health = (p.health + i32::from(amount)).min(30);
                ((p.health - old) as u8, old, p.health)
            }
            InternalTarget::Minion(id) => {
                let Some((p, i)) = self.locate(id) else {
                    return;
                };
                let before = {
                    let m = &self.p(p).board[i];
                    remaining_health(self.minion_max_health(m), m.damage)
                };
                let restored = {
                    let m = &mut self.pm(p).board[i];
                    let restored = m.damage.min(u32::from(amount));
                    m.damage -= restored;
                    restored
                };
                let after = {
                    let m = &self.p(p).board[i];
                    remaining_health(self.minion_max_health(m), m.damage)
                };
                (restored as u8, before, after)
            }
        };
        if restored > 0 {
            events.push(Event::Heal {
                source: source.cloned(),
                target,
                target_card: self.card_of_target(target),
                target_owner: self.owner_of_target(target),
                amount: u32::from(restored),
                life_before,
                life_after,
            });
            self.public_stat_triggers(true, events);
        }
    }
    fn create_hand_card(&mut self, owner: PlayerId, card: CardId, events: &mut Vec<Event>) {
        if self.p(owner).hand.len() >= 10 {
            events.push(Event::CreationFailed(owner));
            return;
        }
        let id = EntityId(self.state.next_entity);
        self.state.next_entity += 1;
        self.pm(owner).hand.push(CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id,
            card: card.clone(),
        });
        events.push(Event::Created(owner, card));
    }
    /// Lorewalker Cho copies the spell that was just cast in public, so the
    /// copy's identity is known to both players rather than hidden in hand.
    fn create_hand_card_copied(&mut self, owner: PlayerId, card: CardId, events: &mut Vec<Event>) {
        if self.p(owner).hand.len() >= 10 {
            events.push(Event::CreationFailed(owner));
            return;
        }
        let id = EntityId(self.state.next_entity);
        self.state.next_entity += 1;
        self.pm(owner).hand.push(CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id,
            card: card.clone(),
        });
        events.push(Event::CopiedSpell(owner, card));
    }
    /// A draw or burn event carrying the hand and deck size at that moment.
    /// Counts are public, but they must be the ones from the moment of the
    /// draw, never the end-of-game snapshot the viewer gets later.
    fn drawn_event(&self, p: PlayerId, card: CardId) -> Event {
        Event::Drawn(
            p,
            card,
            self.p(p).hand.len() as u32 + 1,
            self.p(p).deck.len() as u32,
        )
    }
    fn burned_event(&self, p: PlayerId, card: CardId) -> Event {
        Event::Burned(
            p,
            card,
            self.p(p).hand.len() as u32,
            self.p(p).deck.len() as u32,
        )
    }
    fn draw(&mut self, p: PlayerId, events: &mut Vec<Event>) {
        match self.pm(p).deck.pop() {
            Some(card)
                if self.workshop() && workshop::has(self.def(&card.card), Workshop::MineDraw) =>
            {
                let src = LogSource::Card {
                    owner: p,
                    card: card.card.clone(),
                };
                self.pm(p).graveyard.push(card);
                self.damage(InternalTarget::Hero(p), 10, Some(&src), events);
                self.draw(p, events);
            }
            Some(card) => {
                if self.p(p).hand.len() >= 10 {
                    let e = self.burned_event(p, card.card.clone());
                    events.push(e);
                    self.pm(p).graveyard.push(card);
                } else {
                    let e = self.drawn_event(p, card.card.clone());
                    events.push(e);
                    self.pm(p).hand.push(card);
                    let c = &self.p(p).hand.last().unwrap().card;
                    if self.workshop() && workshop::has(self.def(c), Workshop::DrawExplosion) {
                        let src = LogSource::Card {
                            owner: p,
                            card: c.clone(),
                        };
                        let mut targets =
                            vec![InternalTarget::Hero(p), InternalTarget::Hero(p.other())];
                        for o in PlayerId::ALL {
                            targets.extend(
                                self.p(o)
                                    .board
                                    .iter()
                                    .map(|m| InternalTarget::Minion(m.card.id)),
                            );
                        }
                        self.damage_batch(&targets, 2, Some(&src), events);
                    }
                }
            }
            None => {
                self.pm(p).fatigue += 1;
                let source = LogSource::Fatigue { owner: p };
                let amount = self.p(p).fatigue;
                self.damage(InternalTarget::Hero(p), amount, Some(&source), events);
            }
        }
    }
    fn start_of_turn_triggers(&mut self, actor: PlayerId, events: &mut Vec<Event>) {
        if self.workshop() {
            self.workshop_start(actor, events);
        }
        let mut queued: Vec<(u32, EntityId, StartTurnEffect)> = self
            .p(actor)
            .board
            .iter()
            .filter(|m| !m.silenced)
            .filter_map(|m| {
                self.def(&m.card.card)
                    .start_of_turn
                    .first()
                    .cloned()
                    .map(|effect| (m.play_order, m.card.id, effect))
            })
            .collect();
        queued.sort_by_key(|(order, id, _)| (*order, id.0));
        for (_, id, effect) in queued {
            if self.state.outcome.is_some() {
                break;
            }
            if !self.locate(id).is_some_and(|(owner, index)| {
                owner == actor && !self.p(owner).board[index].silenced
            }) {
                continue;
            }
            match effect {
                StartTurnEffect::GrowSelf => {
                    self.grow_body(id, 1, 1);
                }
                StartTurnEffect::RestoreSelf => {
                    if let Some((owner, i)) = self.locate(id) {
                        let m = &self.p(owner).board[i];
                        let origin = LogSource::Card {
                            owner,
                            card: m.card.card.clone(),
                        };
                        self.priest_heal(
                            InternalTarget::Minion(id),
                            m.damage,
                            Some(&origin),
                            events,
                        );
                    }
                }
                StartTurnEffect::HealRandomDamagedFriendlyCharacter { amount } => {
                    let pool: Vec<_> = std::iter::once(InternalTarget::Hero(actor))
                        .chain(
                            self.p(actor)
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id)),
                        )
                        .filter(|t| match t {
                            InternalTarget::Hero(p) => self.p(*p).health < 30,
                            InternalTarget::Minion(id) => self
                                .locate(*id)
                                .is_some_and(|(p, i)| self.p(p).board[i].damage > 0),
                        })
                        .collect();
                    if !pool.is_empty() {
                        let target = pool[self.state.rng.below(pool.len())];
                        let origin = self
                            .card_of_target(InternalTarget::Minion(id))
                            .map(|card| LogSource::Card { owner: actor, card });
                        self.priest_plan(
                            actor,
                            false,
                            origin.as_ref(),
                            vec![],
                            vec![(target, u32::from(amount))],
                            events,
                        );
                    }
                }
                StartTurnEffect::DamageRandomEnemyCharacter { amount } => {
                    let mut targets: Vec<InternalTarget> = self
                        .p(actor.other())
                        .board
                        .iter()
                        .map(|m| InternalTarget::Minion(m.card.id))
                        .collect();
                    targets.push(InternalTarget::Hero(actor.other()));
                    let picked = targets[self.state.rng.below(targets.len())];
                    let origin = self
                        .card_of_target(InternalTarget::Minion(id))
                        .map(|card| LogSource::Card { owner: actor, card });
                    self.damage(picked, u32::from(amount), origin.as_ref(), events);
                    self.checkpoint(events);
                }
                StartTurnEffect::SwapWithRandomHandMinion => {
                    let Some((owner, index)) = self.locate(id) else {
                        continue;
                    };
                    let candidates: Vec<usize> = self
                        .p(owner)
                        .hand
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| self.def(&c.card).kind == CardKind::Minion)
                        .map(|(i, _)| i)
                        .collect();
                    if candidates.is_empty() {
                        continue;
                    }
                    let pick = candidates[self.state.rng.below(candidates.len())];
                    let incoming = self.pm(owner).hand.remove(pick);
                    let outgoing = self.pm(owner).board.remove(index);
                    self.summon_instance(owner, incoming, index, events);
                    self.pm(owner).hand.push(outgoing.card);
                    self.refresh_handles();
                }
                StartTurnEffect::DrawWithHalfChance => {
                    if self.state.rng.below(2) == 0 {
                        self.draw(actor, events);
                        self.checkpoint(events);
                    }
                }
                StartTurnEffect::DestroySelfAndDraw { count } => {
                    self.checkpoint_with_destroyed(events, &[id]);
                    for _ in 0..count {
                        if self.state.outcome.is_some() {
                            break;
                        }
                        self.draw(actor, events);
                        self.checkpoint(events);
                    }
                }
                StartTurnEffect::TransformRandomOtherMinion { into } => {
                    let candidates: Vec<_> = PlayerId::ALL
                        .iter()
                        .flat_map(|owner| self.p(*owner).board.iter().map(|m| m.card.id))
                        .filter(|other| *other != id)
                        .collect();
                    if !candidates.is_empty() {
                        let picked = candidates[self.state.rng.below(candidates.len())];
                        self.transform_minion(InternalTarget::Minion(picked), &into, events);
                        self.checkpoint(events);
                    }
                }
                StartTurnEffect::DestroyAllMinions => {
                    let all: Vec<EntityId> = PlayerId::ALL
                        .iter()
                        .flat_map(|owner| self.p(*owner).board.iter().map(|m| m.card.id))
                        .collect();
                    self.checkpoint_with_destroyed(events, &all);
                }
            }
        }
    }
    fn start_turn(&mut self, p: PlayerId, events: &mut Vec<Event>) {
        self.state.minions_died_this_turn = 0;
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 90)
        {
            for player in &mut self.state.players {
                player.spells_free_this_turn = false;
            }
            let next = self.pm(p).spells_free_next_turn;
            self.pm(p).spells_free_this_turn = next;
            self.pm(p).spells_free_next_turn = false;
        }
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 89)
        {
            for player in &mut self.state.players {
                player.minions_played_this_turn = 0;
            }
        }
        self.state.active = p;
        self.state.turn += 1;
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 64)
        {
            // Counts belong to the global turn. Transfers within that turn keep
            // genuine spent attacks; the opposing board cannot retain last turn.
            for player in &mut self.state.players {
                for m in &mut player.board {
                    m.attacks = 0;
                    m.control_changed_this_turn = false;
                }
            }
        }
        let shaman = self.shaman_rules();
        let player = self.pm(p);
        player.max_mana = (player.max_mana + 1).min(10);
        player.mana = player.max_mana;
        if shaman {
            player.overload_locked = player.overload_pending.min(player.max_mana);
            player.overload_pending = 0;
            player.mana = player.max_mana - player.overload_locked;
        }
        player.power_used = false;
        player.hero_attacks = 0;
        for m in &mut player.board {
            m.attacks = 0;
        }
        events.push(Event::Turn(p, self.state.turn));
        if self.rogue_rules() {
            self.rogue_start(p, events);
        }
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 92)
        {
            let doomed: Vec<_> = PlayerId::ALL
                .iter()
                .flat_map(|owner| {
                    self.p(*owner)
                        .board
                        .iter()
                        .filter(|m| {
                            m.nightmare_casters.contains(&p)
                                || (self.warlock_rules() && m.corruption_casters.contains(&p))
                        })
                        .map(|m| m.card.id)
                })
                .collect();
            if !doomed.is_empty() {
                self.checkpoint_with_destroyed(events, &doomed);
            }
        }
        if self.state.outcome.is_none()
            && rules_profile(&self.content.identity().ruleset_id)
                .is_some_and(|(level, _)| level >= 78)
        {
            self.start_of_turn_triggers(p, events);
        }
        if self.state.outcome.is_none() {
            self.draw(p, events);
            self.checkpoint(events);
        }
    }
    fn record_minion_death(
        &mut self,
        owner: PlayerId,
        card: CardInstance,
        events: &mut Vec<Event>,
    ) {
        self.record_minion_death_with_batch(owner, card, events, &[]);
    }
    fn record_minion_death_with_batch(
        &mut self,
        owner: PlayerId,
        card: CardInstance,
        events: &mut Vec<Event>,
        batch: &[EntityId],
    ) {
        let priest_wide_stats = self.priest_rules();
        let level =
            rules_profile(&self.content.identity().ruleset_id).map_or(0, |(level, _)| level);
        if level >= 11 {
            self.state.minions_died_this_turn += 1;
        }
        // The cache remembers what the minion *was* when it died, which is the
        // definition the rulebook uses for "died this game" checks.
        if level >= 26 {
            self.state.death_event_cache.insert(card.card.clone());
        }
        // The ordered log adds whose minion died and on which turn, which the
        // end-of-turn revival needs.
        if level >= 27 {
            self.state.death_log.push(DeathRecord {
                turn: self.state.turn,
                owner,
                card: card.card.clone(),
            });
        }
        let died_id = card.id;
        let died_beast = level >= 108 && self.def(&card.card).race == Some(Race::Beast);
        events.push(Event::Died(owner, card.card.clone()));
        if self.workshop() {
            self.workshop_death(owner, &card, batch, events);
        }
        self.pm(owner).graveyard.push(card);
        // v77 kept the original sequential watcher walk; v78 excludes every
        // member of this death phase before dispatching any of its triggers.
        if level >= 86 {
            let mut watchers = Vec::new();
            for p in PlayerId::ALL {
                for m in &self.p(p).board {
                    if m.silenced || (level >= 87 && batch.contains(&m.card.id)) {
                        continue;
                    }
                    let def = self.def(&m.card.card);
                    if def.minion_death_attack > 0
                        || (level >= 87
                            && p == owner
                            && m.card.id != died_id
                            && def.friendly_minion_death_draw > 0)
                    {
                        watchers.push((
                            m.play_order,
                            p,
                            m.card.id,
                            def.minion_death_attack,
                            if p == owner && m.card.id != died_id {
                                def.friendly_minion_death_draw
                            } else {
                                0
                            },
                        ));
                    }
                }
            }
            if level >= 87 {
                watchers.sort_by_key(|(order, p, id, _, _)| (*order, p.index(), id.0));
            }
            if died_beast {
                let mut hyenas: Vec<_> = self
                    .p(owner)
                    .board
                    .iter()
                    .filter(|m| {
                        !m.silenced
                            && !batch.contains(&m.card.id)
                            && m.card.id != died_id
                            && self.def(&m.card.card).friendly_beast_death_stats > 0
                    })
                    .map(|m| {
                        (
                            m.play_order,
                            m.card.id,
                            self.def(&m.card.card).friendly_beast_death_stats,
                        )
                    })
                    .collect();
                hyenas.sort_by_key(|(order, id, _)| (*order, id.0));
                for (_, id, amount) in hyenas {
                    if let Some((p, i)) = self.locate(id) {
                        if self.p(p).board[i].damage >= self.minion_max_health(&self.p(p).board[i])
                        {
                            continue;
                        }
                        if priest_wide_stats {
                            self.pm(p).board[i].attack_bonus = self.pm(p).board[i]
                                .attack_bonus
                                .saturating_add(u32::from(amount) * 2);
                        } else {
                            self.pm(p).board[i].attack_bonus += u32::from(amount) * 2;
                        }
                        if priest_wide_stats {
                            priest_add_health_raw(&mut self.pm(p).board[i], u32::from(amount));
                        } else {
                            self.pm(p).board[i].health_bonus += u32::from(amount);
                        }
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            amount * 2,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                }
            }
            for (_, p, id, attack, draws) in watchers {
                if let Some((_, i)) = self.locate(id) {
                    if attack > 0 {
                        if priest_wide_stats {
                            self.pm(p).board[i].attack_bonus = self.pm(p).board[i]
                                .attack_bonus
                                .saturating_add(u32::from(attack));
                        } else {
                            self.pm(p).board[i].attack_bonus += u32::from(attack);
                        }
                        events.push(Event::AttackGained(
                            InternalTarget::Minion(id),
                            attack,
                            self.card_of_target(InternalTarget::Minion(id)),
                        ));
                    }
                    for _ in 0..draws {
                        self.draw(p, events);
                    }
                }
            }
        }
    }
    fn checkpoint(&mut self, events: &mut Vec<Event>) {
        self.checkpoint_with_destroyed(events, &[]);
    }
    fn checkpoint_with_destroyed(&mut self, events: &mut Vec<Event>, destroyed: &[EntityId]) {
        self.recompute_auras();
        if self.deathrattle_era() {
            // Death Phase: deaths across both sides queue in public play order.
            // All dying minions leave play together, then each death's
            // deathrattle resolves in that same order. Rule 8: a Death Phase can
            // be followed by another Death Phase while new deaths exist, and the
            // win check only runs after the last one. The loop is bounded because
            // every minion dies at most once and content cannot recreate bodies.
            let mut destroyed = destroyed.to_vec();
            for _ in 0..16 {
                self.recompute_auras();
                self.resolve_shout_summons();
                let mut batch: Vec<(u32, PlayerId, EntityId)> = Vec::new();
                for p in PlayerId::ALL {
                    for m in &self.p(p).board {
                        if m.damage >= self.minion_max_health(m) || destroyed.contains(&m.card.id) {
                            batch.push((m.play_order, p, m.card.id));
                        }
                    }
                }
                // Weapons that left play during this action queue here and share
                // the phase's order of play with the dying minions.
                let queued = std::mem::take(&mut self.state.pending_rattles);
                if batch.is_empty() && queued.is_empty() {
                    break;
                }
                batch.sort_by_key(|(order, p, id)| (*order, p.index(), id.0));
                let doomed: Vec<_> = batch.iter().map(|(_, _, id)| *id).collect();
                let mut pending: Vec<QueuedRattle> = Vec::new();
                let mut redemption = Vec::new();
                for (order, p, id) in batch {
                    let Some(i) = self.p(p).board.iter().position(|m| m.card.id == id) else {
                        continue;
                    };
                    let m = self.pm(p).board.remove(i);
                    let mut rattles = if m.silenced {
                        Vec::new()
                    } else {
                        self.def(&m.card.card).deathrattle.clone()
                    };
                    for _ in 0..m.forest_deathrattles {
                        rattles.push(EffectOp::SummonToken {
                            card: "EX1_158t".into(),
                            count: 1,
                        });
                    }
                    if self.shaman_rules() {
                        for _ in 0..m.ancestral_spirits {
                            rattles.push(EffectOp::SummonToken {
                                card: m.card.card.clone(),
                                count: 1,
                            });
                        }
                    }
                    let source_card = m.card.card.clone();
                    if self.paladin_rules() {
                        redemption.push((p, source_card.clone(), i));
                    }
                    self.record_minion_death_with_batch(p, m.card, events, &doomed);
                    if !rattles.is_empty() {
                        pending.push((order, p, rattles, i, Some(source_card)));
                    }
                }
                // A rattle queued by a weapon that left play carries the
                // weapon's own card, so the log blames it like any other
                // deathrattle. The queue never outlives the action that filled
                // it, so carrying the card changes no serialized state.
                pending.extend(
                    queued
                        .into_iter()
                        .map(|r| (r.order, r.owner, r.effects, 0usize, r.card)),
                );
                pending.sort_by_key(|(order, p, _, _, _)| (*order, p.index()));
                for (_, owner, rattles, position, source_card) in pending {
                    let twice = source_card
                        .as_ref()
                        .is_some_and(|id| self.def(id).kind == CardKind::Minion)
                        && self.has_double_rattles(owner);
                    let origin = source_card.map(|card| LogSource::Card { owner, card });
                    self.run_deathrattle(owner, &rattles, position, origin.as_ref(), events);
                    if twice {
                        self.run_deathrattle(owner, &rattles, position, origin.as_ref(), events);
                    }
                }
                for (owner, card, position) in redemption {
                    self.death_secrets(owner, &card, position, events);
                }
                // Poison destruction only applies to the phase that recorded it.
                destroyed.clear();
            }
        } else {
            // Legacy levels: board order per player, active player first; no triggers.
            for p in [self.state.active, self.state.active.other()] {
                let dead: Vec<_> = self
                    .p(p)
                    .board
                    .iter()
                    .filter(|m| {
                        m.damage >= self.minion_max_health(m) || destroyed.contains(&m.card.id)
                    })
                    .map(|m| m.card.id)
                    .collect();
                for id in dead {
                    let i = self
                        .p(p)
                        .board
                        .iter()
                        .position(|m| m.card.id == id)
                        .unwrap();
                    let m = self.pm(p).board.remove(i);
                    self.record_minion_death(p, m.card, events);
                }
            }
        }
        let dead = [
            self.p(PlayerId::One).health <= 0,
            self.p(PlayerId::Two).health <= 0,
        ];
        match dead {
            [true, true] => self.finish(Outcome::Draw, events),
            [true, false] => self.finish(Outcome::Winner(PlayerId::Two), events),
            [false, true] => self.finish(Outcome::Winner(PlayerId::One), events),
            _ => {}
        }
    }
    fn finish(&mut self, outcome: Outcome, events: &mut Vec<Event>) {
        if self.state.outcome.is_none() {
            // A finished game cannot offer a private choice. Return all detached
            // candidates to the owner's private discarded zone without a reveal.
            if let Some((owner, cards)) = self.state.pending_tracking.take() {
                self.pm(owner).graveyard.extend(cards);
            }
            self.state.outcome = Some(outcome);
            self.state.phase = Phase::Finished;
            events.push(Event::Finished(outcome));
        }
    }
    /// Runs a captured deathrattle. Content validation restricts these to hero
    /// damage, draws and token summons, so this cannot recreate the dead source
    /// and cannot recurse into a checkpoint.
    fn run_deathrattle(
        &mut self,
        owner: PlayerId,
        effects: &[EffectOp],
        position: usize,
        origin: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        // Existing content encodes all-character damage as this exact typed
        // triple. With damage triggers its hits must form one batch: armor
        // earned from the minion hits cannot absorb the same wave's hero hit.
        // Keep the legacy event order and interpretation below level 35.
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 35)
        {
            if let [EffectOp::DamageMinions {
                amount,
                scope: MinionScope::All,
            }, EffectOp::Damage {
                amount: opposing,
                target: EffectTarget::OpposingHero,
            }, EffectOp::Damage {
                amount: acting,
                target: EffectTarget::ActingHero,
            }] = effects
            {
                if amount == opposing && amount == acting {
                    let mut targets: Vec<_> = [owner, owner.other()]
                        .into_iter()
                        .flat_map(|p| {
                            self.p(p)
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id))
                        })
                        .collect();
                    targets.extend([
                        InternalTarget::Hero(owner.other()),
                        InternalTarget::Hero(owner),
                    ]);
                    self.damage_batch(&targets, u32::from(*amount), origin, events);
                    return;
                }
            }
        }
        for effect in effects {
            match effect {
                EffectOp::Workshop { ability } => {
                    self.workshop_effect(owner, *ability, None, None, origin, events)
                }
                EffectOp::EquipWeapon { card } if self.paladin_rules() => {
                    let id = EntityId(self.state.next_entity);
                    self.state.next_entity += 1;
                    self.equip_weapon(
                        owner,
                        CardInstance {
                            cost_reduction: 0,
                            cost_increase: 0,
                            id,
                            card: card.clone(),
                        },
                        events,
                    );
                }
                EffectOp::Damage { amount, target } => {
                    let t = match target {
                        EffectTarget::ActingHero => InternalTarget::Hero(owner),
                        EffectTarget::OpposingHero => InternalTarget::Hero(owner.other()),
                        EffectTarget::Chosen => continue,
                    };
                    self.damage(t, u32::from(*amount), origin, events);
                }
                EffectOp::Draw { count } => {
                    for _ in 0..*count {
                        self.draw(owner, events);
                    }
                }
                EffectOp::Heal { amount, target } => {
                    let t = match target {
                        EffectTarget::ActingHero => InternalTarget::Hero(owner),
                        EffectTarget::OpposingHero => InternalTarget::Hero(owner.other()),
                        EffectTarget::Chosen => continue,
                    };
                    self.heal(t, *amount, origin, events);
                }
                // The opponent draws; lethal fatigue is resolved by the next
                // Death Phase like any other death in this batch.
                EffectOp::OpponentDraws { count } => {
                    for _ in 0..*count {
                        self.draw(owner.other(), events);
                    }
                }
                EffectOp::OpponentSummonsFromDeck => {
                    self.summon_opponent_from_deck(owner, events);
                }
                EffectOp::PutSecretFromDeck => self.pull_secret(owner, events),
                EffectOp::CreateRandomBeast => self.create_beast(owner, events),
                EffectOp::SummonHandDemon => self.pull_demon(owner, position, events),
                EffectOp::ReturnRandomFriend => {
                    if let Some(id) = self.random_living_friend(owner) {
                        self.return_minion_to_owner_hand(id, 0, events);
                    }
                }
                EffectOp::BuffRandomFriendlyMinion { attack, health } => {
                    if let Some(id) = self.random_living_friend(owner) {
                        self.grow_body(id, u32::from(*attack), u32::from(*health));
                    }
                }
                EffectOp::TakeControl => {
                    self.take_control(owner, events);
                }
                EffectOp::SummonToken { card, count } => {
                    for step in 0..*count {
                        let _ =
                            self.summon_token(owner, card, position + usize::from(step), events);
                    }
                }
                EffectOp::SummonTokenForOpponent { card, count } => {
                    let opponent = owner.other();
                    for _ in 0..*count {
                        let position = self.p(opponent).board.len();
                        let _ = self.summon_token(opponent, card, position, events);
                    }
                }
                // The pair's conditional body ignores the remembered position:
                // the rulebook lists Stalagg and Feugen among the deathrattles
                // that summon on the right side of the board.
                EffectOp::SummonTokenIfDied {
                    card,
                    count,
                    requires,
                } => {
                    if !self.state.death_event_cache.contains(requires) {
                        continue;
                    }
                    for _ in 0..*count {
                        let right_side = self.p(owner).board.len();
                        let _ = self.summon_token(owner, card, right_side, events);
                    }
                }
                // The candidate pool is the catalog's constructible minions of
                // that cost, walked in CardId order, so the RNG draw is stable.
                EffectOp::SummonRandomMinion { cost, rarity } => {
                    self.summon_random(owner, *cost, *rarity, position, events);
                }
                EffectOp::DamageMinions { amount, scope } => {
                    // Snapshot the batch; deaths wait for the next Death Phase.
                    let targets: Vec<_> = [owner, owner.other()]
                        .into_iter()
                        .filter(|p| *scope == MinionScope::All || *p != owner)
                        .flat_map(|p| {
                            self.p(p)
                                .board
                                .iter()
                                .map(|m| InternalTarget::Minion(m.card.id))
                        })
                        .collect();
                    self.damage_batch(&targets, u32::from(*amount), origin, events);
                }
                _ => {}
            }
        }
    }
    /// Faceless preserves its played entity, position and summoning age while
    /// adopting the target's current body and enchantments. Aura caches are
    /// positional, so they must be recomputed after the battlefield changes.
    fn copy_minion_state(&mut self, source: EntityId, target: EntityId, events: &mut Vec<Event>) {
        if source == target {
            return;
        }
        let Some((owner, index)) = self.locate(source) else {
            return;
        };
        let Some((other, target_index)) = self.locate(target) else {
            return;
        };
        let original = self.p(owner).board[index].clone();
        let mut copy = self.p(other).board[target_index].clone();
        copy.card.id = source;
        // Faceless keeps its own physical card, not the copied body's draw modifier.
        if self.shaman_rules() {
            copy.card.cost_reduction = original.card.cost_reduction;
        }
        copy.original_owner = original.original_owner;
        copy.summoned_turn = original.summoned_turn;
        copy.attacks = original.attacks;
        copy.play_order = original.play_order;
        copy.control_changed_this_turn = original.control_changed_this_turn;
        // Corruption is an enchantment of the copied target, not Faceless's
        // played entity. Preserve the legacy constructor path below level117.
        if !self.warlock_rules() {
            copy.corruption_casters = original.corruption_casters;
        }
        copy.temporary_control = original.temporary_control;
        copy.aura_attack_bonus = 0;
        copy.aura_health_bonus = 0;
        let into = copy.card.card.clone();
        self.pm(owner).board[index] = copy;
        events.push(Event::Transformed(owner, original.card.card, into));
    }
    /// Replaces a targeted minion in place. The rulebook treats transformation as
    /// neither a death nor a summon: no Died/Summoned event, no death counter, no
    /// graveyard entry, and every enchantment, trigger and deathrattle is dropped.
    /// The slot, the public play order and the swing history are inherited; the
    /// damage, silence and freeze of the old body are not.
    fn transform_minion(&mut self, target: InternalTarget, into: &CardId, events: &mut Vec<Event>) {
        let InternalTarget::Minion(id) = target else {
            return;
        };
        let Some((owner, index)) = self.locate(id) else {
            return;
        };
        self.state.shrink.remove(&id);
        let old = self.pm(owner).board.remove(index);
        let def = self.def(into).clone();
        let entity = EntityId(self.state.next_entity);
        self.state.next_entity += 1;
        self.pm(owner).board.insert(
            index,
            Minion {
                temporary_control: Vec::new(),
                granted_divine_shield: false,
                wisdom_casters: Vec::new(),
                original_owner: old.original_owner,
                corruption_casters: Vec::new(),
                nightmare_casters: Vec::new(),
                granted_windfury: false,
                copy_at_end: false,
                ancestral_spirits: 0,
                forest_deathrattles: 0,
                expires_this_turn: false,
                card: CardInstance {
                    cost_reduction: 0,
                    cost_increase: 0,
                    id: entity,
                    card: into.clone(),
                },
                damage: 0,
                attack_bonus: 0,
                attack_reduction: 0,
                temporary_attack_bonus: 0,
                immune_this_turn: false,
                set_max_health: None,
                aura_attack_bonus: 0,
                spell_damage_bonus: 0,
                aura_health_bonus: 0,
                health_bonus: 0,
                health_reduction: 0,
                minimum_health_one: false,
                granted_charge: false,
                granted_taunt: false,
                control_changed_this_turn: old.control_changed_this_turn,
                attacks: old.attacks,
                summoned_turn: old.summoned_turn,
                play_order: old.play_order,
                divine_shield: def.keywords.contains(&Keyword::DivineShield),
                frozen: false,
                silenced: false,
                stealth: def.keywords.contains(&Keyword::Stealth),
                concealed_until: None,
            },
        );
        events.push(Event::Transformed(owner, old.card.card, into.clone()));
    }
    /// Summons a random constructible minion matching the optional cost and
    /// rarity filters; a full board refuses before drawing, so refusal never
    /// consumes randomness. The pool is walked in CardId order for stable draws.
    fn summon_random(
        &mut self,
        owner: PlayerId,
        cost: Option<u8>,
        rarity: Option<Rarity>,
        position: usize,
        events: &mut Vec<Event>,
    ) {
        if self.p(owner).board.len() >= 7 {
            return;
        }
        let pool: Vec<CardId> = self
            .content
            .cards()
            .values()
            .filter(|c| {
                c.collectible
                    && c.kind == CardKind::Minion
                    && cost.is_none_or(|cost| c.cost == cost)
                    && rarity.is_none_or(|rarity| c.rarity == Some(rarity))
            })
            .map(|c| c.id.clone())
            .collect();
        if pool.is_empty() {
            return;
        }
        let pick = pool[self.state.rng.below(pool.len())].clone();
        let _ = self.summon_token(owner, &pick, position, events);
    }
    /// Summons a token at the remembered board position; a full board refuses
    /// the summon without creating an entity or event.
    fn summon_token(
        &mut self,
        owner: PlayerId,
        card: &CardId,
        position: usize,
        events: &mut Vec<Event>,
    ) -> Option<EntityId> {
        if self.p(owner).board.len() >= 7 {
            return None;
        }
        let id = EntityId(self.state.next_entity);
        self.state.next_entity += 1;
        self.summon_instance(
            owner,
            CardInstance {
                cost_reduction: 0,
                cost_increase: 0,
                id,
                card: card.clone(),
            },
            position,
            events,
        );
        Some(id)
    }
    /// Places an existing card on the board at `position` (clamped). A full
    /// board refuses before any entity or event is created.
    fn apply_shout_to_summon(&mut self, id: EntityId) {
        if let Some((p, i)) = self.locate(id) {
            let m = &self.p(p).board[i];
            if self.p(p).commanding_shout && m.damage < self.minion_max_health(m) {
                self.pm(p).board[i].minimum_health_one = true;
            }
        }
    }
    fn resolve_shout_summons(&mut self) {
        for id in std::mem::take(&mut self.state.pending_shout_summons) {
            self.apply_shout_to_summon(id);
        }
    }
    fn after_summon(&mut self, owner: PlayerId, id: EntityId, events: &mut Vec<Event>) {
        if self.workshop() {
            self.workshop_summon(owner, id, events);
        }
        let priest_wide_stats = self.priest_rules();
        self.paladin_summon_weapon(owner, id, events);
        if self.state.outcome.is_some()
            || rules_profile(&self.content.identity().ruleset_id)
                .is_none_or(|(level, _)| level < 72)
        {
            return;
        }
        let Some((actual, index)) = self.locate(id) else {
            return;
        };
        if actual != owner
            || self.p(owner).board[index].damage
                >= self.minion_max_health(&self.p(owner).board[index])
        {
            return;
        }
        // Summon triggers inspect the new minion's current stats before the
        // action-level checkpoint; an already-active aura applies immediately.
        self.recompute_auras();
        self.trigger_deathrattle_summon(owner, id);
        // v99 convention: the entering Buzzard is not its own summon watcher.
        // Watchers are ordered by play order and draw before other summon triggers.
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 108)
            && self.def(&self.p(owner).board[index].card.card).race == Some(Race::Beast)
        {
            let mut buzzards: Vec<_> = self
                .p(owner)
                .board
                .iter()
                .filter(|m| {
                    m.card.id != id
                        && !m.silenced
                        && m.damage < self.minion_max_health(m)
                        && self.def(&m.card.card).friendly_beast_summon_draw > 0
                })
                .map(|m| {
                    (
                        m.play_order,
                        m.card.id,
                        self.def(&m.card.card).friendly_beast_summon_draw,
                    )
                })
                .collect();
            buzzards.sort_by_key(|(order, id, _)| (*order, id.0));
            for (_, watcher, draws) in buzzards {
                if self.locate(watcher).is_some() {
                    for _ in 0..draws {
                        self.draw(owner, events);
                    }
                }
            }
        }
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 88)
            && self.def(&self.p(owner).board[index].card.card).race == Some(Race::Murloc)
        {
            let mut callers: Vec<_> = PlayerId::ALL
                .iter()
                .flat_map(|p| {
                    self.p(*p)
                        .board
                        .iter()
                        .filter(|m| {
                            m.card.id != id
                                && !m.silenced
                                && m.damage < self.minion_max_health(m)
                                && self.def(&m.card.card).murloc_summon_attack > 0
                        })
                        .map(|m| {
                            (
                                m.play_order,
                                m.card.id,
                                self.def(&m.card.card).murloc_summon_attack,
                            )
                        })
                })
                .collect();
            callers.sort_by_key(|(order, id, _)| (*order, id.0));
            for (_, caller, amount) in callers {
                if let Some((p, i)) = self.locate(caller) {
                    if priest_wide_stats {
                        self.pm(p).board[i].attack_bonus = self.pm(p).board[i]
                            .attack_bonus
                            .saturating_add(u32::from(amount));
                    } else {
                        self.pm(p).board[i].attack_bonus += u32::from(amount);
                    }
                    events.push(Event::AttackGained(
                        InternalTarget::Minion(caller),
                        amount,
                        self.card_of_target(InternalTarget::Minion(caller)),
                    ));
                }
            }
        }
        let attack = self.minion_attack(&self.p(owner).board[index]);
        let mut sources: Vec<_> = self
            .p(owner)
            .board
            .iter()
            .filter(|m| {
                m.card.id != id
                    && !m.silenced
                    && m.damage < self.minion_max_health(m)
                    && self.def(&m.card.card).friendly_summon_charge_max_attack > 0
                    && attack <= u32::from(self.def(&m.card.card).friendly_summon_charge_max_attack)
            })
            .map(|m| (m.play_order, m.card.id))
            .collect();
        sources.sort_by_key(|source| source.0);
        for _ in sources {
            let had = self.minion_charge(owner, &self.p(owner).board[index]);
            self.pm(owner).board[index].granted_charge = true;
            if !had {
                events.push(Event::ChargeGained(
                    InternalTarget::Minion(id),
                    self.card_of_target(InternalTarget::Minion(id)),
                ));
            }
        }
        let mut jugglers: Vec<(u32, EntityId)> = self
            .p(owner)
            .board
            .iter()
            .filter(|m| {
                m.card.id != id
                    && !m.silenced
                    && m.damage < self.minion_max_health(m)
                    && self.def(&m.card.card).summon_damage_random_enemy > 0
            })
            .map(|m| (m.play_order, m.card.id))
            .collect();
        jugglers.sort_by_key(|source| source.0);
        for (_, juggler) in jugglers {
            let enemy = owner.other();
            let mut pool = Vec::new();
            if self.p(enemy).health > 0 {
                pool.push(InternalTarget::Hero(enemy));
            }
            pool.extend(
                self.p(enemy)
                    .board
                    .iter()
                    .filter(|m| m.damage < self.minion_max_health(m))
                    .map(|m| InternalTarget::Minion(m.card.id)),
            );
            if pool.is_empty() {
                break;
            }
            let target = pool[self.state.rng.below(pool.len())];
            let origin = self
                .card_of_target(InternalTarget::Minion(juggler))
                .map(|card| LogSource::Card { owner, card });
            self.damage(target, 1, origin.as_ref(), events);
        }
    }
    fn summon_instance(
        &mut self,
        owner: PlayerId,
        card: CardInstance,
        position: usize,
        events: &mut Vec<Event>,
    ) {
        self.summon_instance_with_health(owner, card, position, None, events);
    }
    fn summon_instance_with_health(
        &mut self,
        owner: PlayerId,
        card: CardInstance,
        position: usize,
        initial_health: Option<u32>,
        events: &mut Vec<Event>,
    ) {
        if self.p(owner).board.len() >= 7 {
            return;
        }
        let (divine_shield, stealth) = {
            let def = self.def(&card.card);
            (
                def.keywords.contains(&Keyword::DivineShield),
                def.keywords.contains(&Keyword::Stealth),
            )
        };
        self.state.next_play_order += 1;
        let starting_damage = initial_health.map_or(0, |health| {
            u32::from(self.def(&card.card).health).saturating_sub(health)
        });
        let minion = Minion {
            temporary_control: Vec::new(),
            granted_divine_shield: false,
            wisdom_casters: Vec::new(),
            original_owner: None,
            corruption_casters: Vec::new(),
            nightmare_casters: Vec::new(),
            granted_windfury: false,
            copy_at_end: false,
            ancestral_spirits: 0,
            forest_deathrattles: 0,
            expires_this_turn: false,
            card: card.clone(),
            damage: starting_damage,
            attack_reduction: 0,
            health_reduction: 0,
            attack_bonus: 0,
            temporary_attack_bonus: 0,
            immune_this_turn: false,
            set_max_health: None,
            aura_attack_bonus: 0,
            spell_damage_bonus: 0,
            aura_health_bonus: 0,
            health_bonus: 0,
            minimum_health_one: false,
            granted_charge: false,
            granted_taunt: false,
            control_changed_this_turn: false,
            attacks: 0,
            summoned_turn: self.state.turn,
            play_order: self.state.next_play_order,
            divine_shield,
            frozen: false,
            silenced: false,
            stealth,
            concealed_until: None,
        };
        let at = position.min(self.p(owner).board.len());
        let entity = card.id;
        let card_id = card.card.clone();
        self.pm(owner).board.insert(at, minion);
        let (attack, health) = self.summon_stats_with_auras(entity);
        events.push(Event::Summoned(owner, card_id, attack, health));
        if self.state.players.iter().any(|p| p.commanding_shout) {
            self.state.pending_shout_summons.push(card.id);
        }
        self.after_summon(owner, card.id, events);
    }
    /// The opponent puts a random minion from their own deck into play at the
    /// right-most slot; a full board refuses before drawing.
    fn summon_opponent_from_deck(&mut self, owner: PlayerId, events: &mut Vec<Event>) {
        let other = owner.other();
        if self.p(other).board.len() >= 7 {
            return;
        }
        let candidates: Vec<usize> = {
            let content = self.content.clone();
            self.pm(other)
                .deck
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    content
                        .card(&c.card)
                        .is_some_and(|def| def.kind == CardKind::Minion)
                })
                .map(|(i, _)| i)
                .collect()
        };
        if candidates.is_empty() {
            return;
        }
        let pick = candidates[self.state.rng.below(candidates.len())];
        let card = self.pm(other).deck.remove(pick);
        let position = self.p(other).board.len();
        self.summon_instance(other, card, position, events);
    }
    /// Deathrattle control transfer (Sylvanas Windrunner): a random enemy
    /// minion changes controller. The rulebook's Controller rules treat this as
    /// neither a death nor a summon, so the same entity keeps its damage,
    /// attacks, freeze, silence, enchantment keywords and public play order, and
    /// no Died/Summoned event is emitted. It lands on the new controller's right
    /// edge. If that board is already full the transfer cannot happen: the
    /// minion leaves play immediately (full-zone instant removal) and, like any
    /// other death, its own deathrattle joins the running Death Phase. Whether
    /// that corner counts as the old or new controller's death is unverified
    /// against the target client, so it is recorded for the original owner.
    fn take_control(&mut self, owner: PlayerId, events: &mut Vec<Event>) {
        let other = owner.other();
        let candidates: Vec<EntityId> = self.p(other).board.iter().map(|m| m.card.id).collect();
        if candidates.is_empty() {
            return;
        }
        let pick = candidates[self.state.rng.below(candidates.len())];
        if self.priest_rules() {
            self.priest_transfer(pick, owner, true, true, events);
            return;
        }
        let Some((from, index)) = self.locate(pick) else {
            return;
        };
        if self.p(owner).board.len() >= 7 {
            let m = self.pm(from).board.remove(index);
            let rattles = if m.silenced {
                Vec::new()
            } else {
                self.def(&m.card.card).deathrattle.clone()
            };
            let order = m.play_order;
            // The discarded body owns its deathrattle exactly like a body that
            // died inside a Death Phase, so the delayed damage must blame this
            // card. Read it before the death record takes the instance; the
            // queue is drained inside the action that fills it, so the field
            // never reaches a state that can be digested or saved.
            let card = m.card.card.clone();
            self.record_minion_death(from, m.card, events);
            if !rattles.is_empty() {
                self.state.pending_rattles.push(PendingRattle {
                    order,
                    owner: from,
                    effects: rattles,
                    card: Some(card),
                });
            }
            return;
        }
        let mut minion = self.pm(from).board.remove(index);
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 92)
        {
            minion.original_owner.get_or_insert(from);
        }
        if rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 64)
        {
            minion.control_changed_this_turn = true;
        }
        let card = minion.card.card.clone();
        let position = self.p(owner).board.len();
        self.pm(owner).board.insert(position, minion);
        events.push(Event::ControlChanged(owner, from, card));
    }
    fn project_event(
        &self,
        e: &Event,
        viewer: PlayerId,
        old: &[BTreeMap<EntityId, EntityHandle>; 2],
        synthetic: &mut BTreeMap<EntityId, EntityHandle>,
        next_synthetic: &mut u32,
    ) -> PlayerEvent {
        let mut target = |t: InternalTarget| match t {
            InternalTarget::Hero(p) => Target::Hero(p),
            InternalTarget::Minion(id) => {
                let known = self.state.handles[viewer.index()]
                    .get(&id)
                    .or_else(|| old[viewer.index()].get(&id))
                    .copied();
                let handle = known.unwrap_or_else(|| {
                    *synthetic.entry(id).or_insert_with(|| {
                        let handle = EntityHandle(*next_synthetic);
                        *next_synthetic += 1;
                        handle
                    })
                });
                Target::Minion(handle)
            }
        };
        match e {
            Event::Discarded(player, card, hand_after) => PlayerEvent::Discarded {
                player: *player,
                card: card.clone(),
                hand_after: *hand_after,
            },
            Event::HeroReplaced(player, hero, hero_power) => PlayerEvent::HeroReplaced {
                player: *player,
                hero: hero.clone(),
                hero_power: hero_power.clone(),
                health: self.p(*player).health,
                max_health: self.hero_max_health(*player),
                race: Race::Demon,
            },
            Event::HeroDestroyed(player, hero) => PlayerEvent::HeroDestroyed {
                player: *player,
                hero: hero.clone(),
            },
            Event::SecretDestroyed(player, card) => PlayerEvent::SecretDestroyed {
                player: *player,
                card: card.clone(),
            },
            Event::SecretRevealed(player, card) => PlayerEvent::SecretRevealed {
                player: *player,
                card: card.clone(),
            },
            Event::TauntGained(t, card) => PlayerEvent::TauntGained {
                target: target(*t),
                target_card: card.clone(),
            },
            Event::ChargeGained(t, card) => PlayerEvent::ChargeGained {
                target: target(*t),
                target_card: card.clone(),
            },
            Event::Frozen(t, card) => PlayerEvent::Frozen {
                target: target(*t),
                target_card: card.clone(),
            },
            Event::Thawed(t, card) => PlayerEvent::Thawed {
                target: target(*t),
                target_card: card.clone(),
            },
            Event::AttackGained(t, amount, card) => PlayerEvent::AttackGained {
                target: target(*t),
                amount: *amount,
                target_card: card.clone(),
            },
            Event::Silenced(t, card) => PlayerEvent::Silenced {
                target: target(*t),
                target_card: card.clone(),
            },
            Event::Revealed(t, card) => PlayerEvent::Revealed {
                target: target(*t),
                target_card: card.clone(),
            },
            Event::Transformed(owner, from, to) => PlayerEvent::Transformed {
                owner: *owner,
                from: from.clone(),
                to: to.clone(),
            },
            Event::ControlChanged(to, from, card) => PlayerEvent::ControlChanged {
                card: card.clone(),
                from: *from,
                to: *to,
            },
            Event::Created(p, c) => PlayerEvent::Created {
                player: *p,
                card: (*p == viewer).then(|| c.clone()),
            },
            Event::CopiedSpell(p, c) => PlayerEvent::CopiedSpell {
                player: *p,
                card: c.clone(),
            },
            Event::CreationFailed(p) => PlayerEvent::CreationFailed { player: *p },
            Event::Returned(owner, card) => PlayerEvent::Returned {
                owner: *owner,
                card: card.clone(),
            },
            Event::Drawn(p, c, hand_after, deck_after) => PlayerEvent::Drawn {
                player: *p,
                card: (*p == viewer).then(|| c.clone()),
                hand_after: Some(*hand_after),
                deck_after: Some(*deck_after),
            },
            Event::Burned(p, c, hand_after, deck_after) => PlayerEvent::Burned {
                player: *p,
                card: c.clone(),
                hand_after: Some(*hand_after),
                deck_after: Some(*deck_after),
            },
            Event::Mulligan(p, n) => PlayerEvent::MulliganDone {
                player: *p,
                count: *n,
            },
            Event::Played(p, c, attack, health) => {
                if self.def(c).secret.is_some() {
                    PlayerEvent::SecretPlayed {
                        player: *p,
                        card: (*p == viewer).then(|| c.clone()),
                    }
                } else {
                    PlayerEvent::Played {
                        player: *p,
                        card: c.clone(),
                        attack: *attack,
                        health: *health,
                    }
                }
            }
            Event::AttackRedirected {
                attacker,
                original_defender,
                defender,
                attacker_card,
                defender_card,
                attacker_owner,
                defender_owner,
            } => PlayerEvent::AttackRedirected {
                attacker: target(*attacker),
                original_defender: target(*original_defender),
                defender: target(*defender),
                attacker_card: attacker_card.clone(),
                defender_card: defender_card.clone(),
                attacker_owner: *attacker_owner,
                defender_owner: *defender_owner,
            },
            Event::Attack {
                player,
                attacker,
                defender,
                attacker_card,
                defender_card,
            } => PlayerEvent::Attacked {
                player: *player,
                attacker: target(*attacker),
                defender: target(*defender),
                attacker_card: attacker_card.clone(),
                defender_card: defender_card.clone(),
            },
            Event::Damage {
                source,
                target: hit,
                target_card,
                target_owner,
                amount,
                life_before,
                life_after,
                armor_absorbed,
            } => PlayerEvent::Damaged {
                target: target(*hit),
                amount: *amount,
                target_card: target_card.clone(),
                target_owner: *target_owner,
                source: source.clone(),
                life_before: Some(*life_before),
                life_after: Some(*life_after),
                armor_absorbed: *armor_absorbed,
            },
            Event::Prevented {
                source,
                target: hit,
                target_card,
                target_owner,
                amount,
                cause,
            } => PlayerEvent::DamagePrevented {
                target: target(*hit),
                amount: *amount,
                target_card: target_card.clone(),
                target_owner: *target_owner,
                source: source.clone(),
                cause: cause.clone(),
            },
            Event::ShieldLost(t, card, absorbed) => PlayerEvent::ShieldLost {
                target: target(*t),
                target_card: card.clone(),
                amount: *absorbed,
            },
            Event::HeroHealthSet(player, health) => PlayerEvent::HeroHealthSet {
                player: *player,
                health: *health,
            },
            Event::Heal {
                source,
                target: healed,
                target_card,
                target_owner,
                amount,
                life_before,
                life_after,
            } => PlayerEvent::Healed {
                target: target(*healed),
                amount: *amount,
                target_card: target_card.clone(),
                target_owner: *target_owner,
                source: source.clone(),
                life_before: Some(*life_before),
                life_after: Some(*life_after),
            },
            Event::Armor(p, n) => PlayerEvent::ArmorGained {
                player: *p,
                amount: *n,
            },
            Event::Died(p, c) => PlayerEvent::Died {
                owner: *p,
                card: c.clone(),
            },
            Event::Summoned(p, c, attack, health) => PlayerEvent::Summoned {
                owner: *p,
                card: c.clone(),
                attack: *attack,
                health: *health,
            },
            Event::WeaponBroken(p) => PlayerEvent::WeaponBroken { player: *p },
            Event::WeaponUpgraded(p) => PlayerEvent::WeaponUpgraded { player: *p },
            Event::WeaponEquipped(p, card) => PlayerEvent::WeaponEquipped {
                player: *p,
                card: card.clone(),
            },
            Event::Power(p) => PlayerEvent::HeroPower { player: *p },
            Event::Turn(p, n) => PlayerEvent::TurnStarted {
                player: *p,
                turn: *n,
            },
            Event::Finished(o) => PlayerEvent::Finished { outcome: *o },
        }
    }
    /// Secret-bearing diagnostic digest: only offline tests/full-information replay.
    pub fn full_information_digest(&self) -> String {
        let bytes = serde_json::to_vec(&(
            semantics_for(&self.content).expect("validated rules"),
            self.content.identity(),
            &self.state,
        ))
        .expect("state encodes");
        format!("sha256:{:x}", Sha256::digest(bytes))
    }
}

/// Offline all-information replay only: contains seed and both initial decks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FullReplay {
    pub schema_version: u32,
    pub semantics_version: String,
    pub release: ReleaseIdentity,
    pub config: GameConfig,
    pub initial_digest: String,
    pub steps: Vec<ReplayStep>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayStep {
    pub actor: PlayerId,
    pub request: ActionRequest,
    pub digest: String,
}
impl FullReplay {
    pub fn new(game: &Game, config: GameConfig) -> Result<Self, RuleError> {
        let initial = Game::new(game.content.clone(), config.clone())?;
        if initial.full_information_digest() != game.full_information_digest() {
            return Err(RuleError::InvalidReplay);
        }
        Ok(Self {
            schema_version: 1,
            semantics_version: semantics_for(&game.content)
                .expect("validated rules")
                .into(),
            release: game.content.identity().clone(),
            config,
            initial_digest: game.full_information_digest(),
            steps: vec![],
        })
    }
    pub fn apply_and_record(
        &mut self,
        game: &mut Game,
        actor: PlayerId,
        action: Action,
    ) -> Result<Transition, RuleError> {
        let expected = self
            .steps
            .last()
            .map_or(&self.initial_digest, |s| &s.digest);
        if game.full_information_digest() != *expected {
            return Err(RuleError::InvalidReplay);
        }
        let request = ActionRequest {
            expected_revision: game.revision(),
            action,
        };
        let result = game.apply(actor, request.clone())?;
        self.steps.push(ReplayStep {
            actor,
            request,
            digest: game.full_information_digest(),
        });
        Ok(result)
    }
    pub fn replay(&self, content: Arc<ContentCatalog>) -> Result<Game, RuleError> {
        if self.schema_version != 1
            || semantics_for(&content) != Some(self.semantics_version.as_str())
            || &self.release != content.identity()
        {
            return Err(RuleError::InvalidReplay);
        }
        let mut game = Game::new(content, self.config.clone())?;
        if game.full_information_digest() != self.initial_digest {
            return Err(RuleError::InvalidReplay);
        }
        for s in &self.steps {
            game.apply(s.actor, s.request.clone())?;
            if game.full_information_digest() != s.digest {
                return Err(RuleError::InvalidReplay);
            }
        }
        Ok(game)
    }
}

#[cfg(test)]
mod alarmo_tests;
#[cfg(test)]
mod battlecry_tests;
#[cfg(test)]
mod blood_knight_tests;
#[cfg(test)]
mod bomber_tests;
#[cfg(test)]
mod classes_tests;
#[cfg(test)]
mod classic_neutral_tests;
#[cfg(test)]
mod classic_v78_tests;
#[cfg(test)]
mod classic_v79_tests;
#[cfg(test)]
mod classic_v80_tests;
#[cfg(test)]
mod classic_v81_tests;
#[cfg(test)]
mod classic_v82_tests;
#[cfg(test)]
mod classic_v83_tests;
#[cfg(test)]
mod classic_v84_tests;
#[cfg(test)]
mod classic_v85_tests;
#[cfg(test)]
mod classic_v86_tests;
#[cfg(test)]
mod control_mage_tests;
#[cfg(test)]
mod cost_tests;
#[cfg(test)]
mod deathwing_mukla_tests;
#[cfg(test)]
mod elusive_tests;
#[cfg(test)]
mod freeze_tests;
#[cfg(test)]
mod gvg_tests;
#[cfg(test)]
mod illidan_smith_tests;
#[cfg(test)]
mod minion_cost_aura_tests;
#[cfg(test)]
mod public_stat_trigger_tests;
#[cfg(test)]
mod random_destroy_tests;
#[cfg(test)]
mod silence_tests;
#[cfg(test)]
mod spell_damage_tests;
#[cfg(test)]
mod start_turn_tests;
#[cfg(test)]
mod stealth_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tgt_expanded_tests;
#[cfg(test)]
mod tgt_tests;
#[cfg(test)]
mod warlock_bounce_tests;
#[cfg(test)]
mod warlock_boundary_tests;
#[cfg(test)]
mod warlock_test_support;
#[cfg(test)]
mod warlock_tests;
#[cfg(test)]
mod windfury_tests;

#[cfg(test)]
mod projection_tests;

#[cfg(test)]
mod fatigue_tests;

#[cfg(test)]
mod poisonous_tests;

#[cfg(test)]
mod legendary_tests;

#[cfg(test)]
mod deathrattle_tests;
#[cfg(test)]
mod summon_tests;

#[cfg(test)]
mod aoe_tests;

#[cfg(test)]
mod weapon_break_tests;
#[cfg(test)]
mod weapon_draw_tests;
#[cfg(test)]
mod weapon_tests;

#[cfg(test)]
mod polymorph_tests;

#[cfg(test)]
mod random_summon_tests;

#[cfg(test)]
mod drawback_tests;

#[cfg(test)]
mod control_tests;

#[cfg(test)]
mod pair_tests;

#[cfg(test)]
mod resurrect_tests;

#[cfg(test)]
mod class_minion_tests;

#[cfg(test)]
mod rarity_fix_tests;

#[cfg(test)]
mod cost_aura_tests;
#[cfg(test)]
mod equip_tests;
#[cfg(test)]
mod spell_summon_tests;
#[cfg(test)]
mod spell_trigger_tests;

#[cfg(test)]
mod water_elemental_tests;

#[cfg(test)]
mod finishers_tests;

#[cfg(test)]
mod cleave_tests;

#[cfg(test)]
mod battle_rage_tests;

#[cfg(test)]
mod damage_trigger_tests;

#[cfg(test)]
mod conditional_damage_tests;

#[cfg(test)]
mod slam_tests;

#[cfg(test)]
mod rage_buff_tests;

#[cfg(test)]
mod enrage_tests;

#[cfg(test)]
mod ice_lance_tests;

#[cfg(test)]
mod arcane_missiles_tests;

#[cfg(test)]
mod cone_of_cold_tests;

#[cfg(test)]
mod gorehowl_tests;

#[cfg(test)]
mod brawl_tests;

#[cfg(test)]
mod charge_spell_tests;

#[cfg(test)]
mod rampage_tests;

#[cfg(test)]
mod shattered_sun_tests;

#[cfg(test)]
mod thalnos_tests;

#[cfg(test)]
mod shield_bodies_tests;

#[cfg(test)]
mod alexstrasza_tests;

#[cfg(test)]
mod big_game_hunter_tests;

#[cfg(test)]
mod black_knight_tests;

#[cfg(test)]
mod raging_worgen_tests;

#[cfg(test)]
mod self_damage_tests;

#[cfg(test)]
mod enrage_bodies_tests;

#[cfg(test)]
mod group_heal_tests;

#[cfg(test)]
mod auctioneer_tests;

#[cfg(test)]
mod blademaster_tests;

#[cfg(test)]
mod battlecry_summon_tests;

#[cfg(test)]
mod frostwolf_tests;

#[cfg(test)]
mod bloodsail_raider_tests;

#[cfg(test)]
mod deckhand_tests;

#[cfg(test)]
mod corsair_tests;

#[cfg(test)]
mod adjacent_taunt_tests;
#[cfg(test)]
mod coldlight_tests;
#[cfg(test)]
mod dread_corsair_tests;
#[cfg(test)]
mod giants_tests;
#[cfg(test)]
mod heroic_strike_tests;
#[cfg(test)]
mod mountain_giant_tests;
#[cfg(test)]
mod upgrade_tests;
#[cfg(test)]
mod warsong_tests;
#[cfg(test)]
mod watcher_tests;

#[cfg(test)]
mod questing_tests;

#[cfg(test)]
mod control_charge_fix_tests;
