//! Content IO/normalization. The engine never reads these files itself.
use game_model::{CardDef, CardId, Class, ContentCatalog, ReleaseManifest};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub fn load_json(manifest: &str, cards: &str) -> Result<ContentCatalog, String> {
    if manifest.len() > 64 * 1024 || cards.len() > 4 * 1024 * 1024 {
        return Err("content exceeds size limit".into());
    }
    let manifest: ReleaseManifest = serde_json::from_str(manifest).map_err(|e| e.to_string())?;
    let definitions: Vec<CardDef> = serde_json::from_str(cards).map_err(|e| e.to_string())?;
    let mut cards: BTreeMap<CardId, CardDef> = BTreeMap::new();
    for definition in definitions {
        if cards.insert(definition.id.clone(), definition).is_some() {
            return Err("duplicate card ID".into());
        }
    }
    // BTreeMap ordering and struct field order form the v1 canonical encoding.
    let canonical = serde_json::to_vec(&(&manifest, &cards)).map_err(|e| e.to_string())?;
    let digest = format!("sha256:{:x}", Sha256::digest(canonical));
    ContentCatalog::checked_parts(manifest, cards, digest)
}

pub fn classic_slice() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-slice-v1.json"),
        include_str!("../../../content/cards/classic-4944-slice-v1.json"),
    )
}
pub fn classic_expanded() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-expanded-v1.json"),
        include_str!("../../../content/cards/classic-4944-expanded-v1.json"),
    )
}
pub fn classic_expanded_v2() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-expanded-v2.json"),
        include_str!("../../../content/cards/classic-4944-expanded-v2.json"),
    )
}
pub fn classic_batch() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-batch-v1.json"),
        include_str!("../../../content/cards/classic-4944-batch-v1.json"),
    )
}
pub fn classic_shield() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-shield-v1.json"),
        include_str!("../../../content/cards/classic-4944-shield-v1.json"),
    )
}
pub fn classic_freeze() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-freeze-v1.json"),
        include_str!("../../../content/cards/classic-4944-freeze-v1.json"),
    )
}
/// Coverage snapshots of the same historical patch, not different historical patches.
pub fn classic_silence() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-silence-v1.json"),
        include_str!("../../../content/cards/classic-4944-silence-v1.json"),
    )
}
pub fn classic_windfury() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-windfury-v1.json"),
        include_str!("../../../content/cards/classic-4944-windfury-v1.json"),
    )
}
pub fn classic_stealth() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-stealth-v1.json"),
        include_str!("../../../content/cards/classic-4944-stealth-v1.json"),
    )
}
pub fn classic_spell_damage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-spell-damage-v1.json"),
        include_str!("../../../content/cards/classic-4944-spell-damage-v1.json"),
    )
}
pub fn classic_random_destroy() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-random-destroy-v1.json"),
        include_str!("../../../content/cards/classic-4944-random-destroy-v1.json"),
    )
}
pub fn brm_slice() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/brm-8416-slice-v1.json"),
        include_str!("../../../content/cards/brm-8416-slice-v1.json"),
    )
}
pub fn naxx_slice() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/naxx-6284-slice-v1.json"),
        include_str!("../../../content/cards/naxx-6284-slice-v1.json"),
    )
}
pub fn gvg_slice() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/gvg-7234-slice-v1.json"),
        include_str!("../../../content/cards/gvg-7234-slice-v1.json"),
    )
}
pub fn gvg_shredder() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/gvg-7234-slice-v2.json"),
        include_str!("../../../content/cards/gvg-7234-slice-v2.json"),
    )
}
pub fn classic_weapon_break() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-weapon-break-v1.json"),
        include_str!("../../../content/cards/classic-4944-weapon-break-v1.json"),
    )
}
pub fn classic_weapon_draw() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-weapon-draw-v1.json"),
        include_str!("../../../content/cards/classic-4944-weapon-draw-v1.json"),
    )
}
pub fn tgt_weapon_draw() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-weapon-draw-v1.json"),
        include_str!("../../../content/cards/tgt-9786-weapon-draw-v1.json"),
    )
}
pub fn classic_deathrattle() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-deathrattle-v1.json"),
        include_str!("../../../content/cards/classic-4944-deathrattle-v1.json"),
    )
}
pub fn tgt_deathrattle() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-deathrattle-v1.json"),
        include_str!("../../../content/cards/tgt-9786-deathrattle-v1.json"),
    )
}
pub fn classic_summon() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-summon-v1.json"),
        include_str!("../../../content/cards/classic-4944-summon-v1.json"),
    )
}
pub fn tgt_summon() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-summon-v1.json"),
        include_str!("../../../content/cards/tgt-9786-summon-v1.json"),
    )
}
pub fn classic_summon2() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-summon-v2.json"),
        include_str!("../../../content/cards/classic-4944-summon-v2.json"),
    )
}
pub fn tgt_summon2() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-summon-v2.json"),
        include_str!("../../../content/cards/tgt-9786-summon-v2.json"),
    )
}
pub fn tgt_aoe() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-deathrattle-aoe-v1.json"),
        include_str!("../../../content/cards/tgt-9786-deathrattle-aoe-v1.json"),
    )
}
pub fn tgt_weapon_deathrattle() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-weapon-deathrattle-v1.json"),
        include_str!("../../../content/cards/tgt-9786-weapon-deathrattle-v1.json"),
    )
}
pub fn classic_polymorph() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-polymorph-v1.json"),
        include_str!("../../../content/cards/classic-4944-polymorph-v1.json"),
    )
}
pub fn tgt_polymorph() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-polymorph-v1.json"),
        include_str!("../../../content/cards/tgt-9786-polymorph-v1.json"),
    )
}
pub fn tgt_random_summon() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-random-summon-v1.json"),
        include_str!("../../../content/cards/tgt-9786-random-summon-v1.json"),
    )
}
pub fn tgt_random_summon2() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-random-summon2-v1.json"),
        include_str!("../../../content/cards/tgt-9786-random-summon2-v1.json"),
    )
}
pub fn tgt_drawback() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-deathrattle-drawback-v1.json"),
        include_str!("../../../content/cards/tgt-9786-deathrattle-drawback-v1.json"),
    )
}
pub fn classic_control() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-control-v1.json"),
        include_str!("../../../content/cards/classic-4944-control-v1.json"),
    )
}
pub fn tgt_control() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-control-v1.json"),
        include_str!("../../../content/cards/tgt-9786-control-v1.json"),
    )
}
pub fn tgt_pair() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-deathrattle-pair-v1.json"),
        include_str!("../../../content/cards/tgt-9786-deathrattle-pair-v1.json"),
    )
}
pub fn tgt_resurrect() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-resurrect-v1.json"),
        include_str!("../../../content/cards/tgt-9786-resurrect-v1.json"),
    )
}
pub fn classic_class_minion() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-class-minion-v1.json"),
        include_str!("../../../content/cards/classic-4944-class-minion-v1.json"),
    )
}
pub fn tgt_class_minion() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-class-minion-v1.json"),
        include_str!("../../../content/cards/tgt-9786-class-minion-v1.json"),
    )
}
pub fn classic_class_minion_v2() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-class-minion-v2.json"),
        include_str!("../../../content/cards/classic-4944-class-minion-v2.json"),
    )
}
#[cfg(test)]
mod class_spell_tests {
    use super::*;
    use game_model::{Keyword, Rarity};
    #[test]
    fn apprentice_keeps_old_definitions_and_mage_synergy_presets() {
        for (new, old) in [
            (
                classic_cost_aura().unwrap(),
                classic_spell_trigger().unwrap(),
            ),
            (tgt_cost_aura().unwrap(), tgt_spell_trigger().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            let card = new.card(&"EX1_608".into()).unwrap();
            assert_eq!(
                (
                    card.cost,
                    card.attack,
                    card.health,
                    card.rarity,
                    card.spell_cost_discount
                ),
                (2, 3, 2, Some(Rarity::Common), 1)
            );
            let deck = fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["EX1_608", "NEW1_012", "CS2_027"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 2);
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Warrior).unwrap()
            );
        }
    }
    #[test]
    fn mana_wyrm_preserves_preceding_definitions_and_updates_only_mage_presets() {
        for (new, old) in [
            (
                classic_spell_trigger().unwrap(),
                classic_class_spells().unwrap(),
            ),
            (tgt_spell_trigger().unwrap(), tgt_class_spells().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            let wyrm = new.card(&"NEW1_012".into()).unwrap();
            assert_eq!(
                (
                    wyrm.cost,
                    wyrm.attack,
                    wyrm.health,
                    wyrm.rarity,
                    wyrm.spell_cast_attack
                ),
                (1, 1, 3, Some(Rarity::Common), 1)
            );
            let mage = fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap();
            assert_eq!(mage.len(), 30);
            assert_eq!(mage.iter().filter(|id| id.0 == "NEW1_012").count(), 2);
            assert_eq!(mage.iter().filter(|id| id.0 == "CS2_027").count(), 2);
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Warrior).unwrap()
            );
        }
    }
    #[test]
    fn historical_class_spells_keep_old_cards_and_make_only_the_spells_constructible() {
        for (new, old) in [
            (classic_class_spells().unwrap(), classic_equip().unwrap()),
            (tgt_class_spells().unwrap(), tgt_equip().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 3);
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            let mirror = new.card(&"CS2_027".into()).unwrap();
            let token = new.card(&"CS2_mirror".into()).unwrap();
            let execute = new.card(&"CS2_108".into()).unwrap();
            assert_eq!((mirror.cost, mirror.rarity), (1, Some(Rarity::Common)));
            assert_eq!(
                (token.attack, token.health, token.collectible),
                (0, 2, false)
            );
            assert!(token.keywords.contains(&Keyword::Taunt));
            assert_eq!((execute.cost, execute.rarity), (1, Some(Rarity::Free)));
            for (class, id) in [(Class::Mage, "CS2_027"), (Class::Warrior, "CS2_108")] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 2);
                assert!(!deck.iter().any(|c| c.0 == "CS2_mirror"));
            }
        }
    }
}
pub fn classic_control_charge_fix() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-self-damage-decks-v2.json"),
        include_str!("../../../content/cards/classic-4944-self-damage-decks-v2.json"),
    )
}
pub fn classic_antonidas() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-antonidas-v1.json"),
        include_str!("../../../content/cards/classic-4944-antonidas-v1.json"),
    )
}
pub fn classic_ice_barrier() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-ice-barrier-v1.json"),
        include_str!("../../../content/cards/classic-4944-ice-barrier-v1.json"),
    )
}
pub fn classic_classes_v1() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v1.json"),
        include_str!("../../../content/cards/classic-4944-classes-v1.json"),
    )
}
pub fn classic_classes_v2() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v2.json"),
        include_str!("../../../content/cards/classic-4944-classes-v2.json"),
    )
}
pub fn classic_classes_v3() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v3.json"),
        include_str!("../../../content/cards/classic-4944-classes-v3.json"),
    )
}
pub fn classic_classes_v4() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v4.json"),
        include_str!("../../../content/cards/classic-4944-classes-v4.json"),
    )
}
pub fn classic_classes_v5() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v5.json"),
        include_str!("../../../content/cards/classic-4944-classes-v5.json"),
    )
}
pub fn classic_classes_v6() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v6.json"),
        include_str!("../../../content/cards/classic-4944-classes-v6.json"),
    )
}
pub fn classic_classes_v7() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v7.json"),
        include_str!("../../../content/cards/classic-4944-classes-v7.json"),
    )
}
pub fn classic_classes_v8() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v8.json"),
        include_str!("../../../content/cards/classic-4944-classes-v8.json"),
    )
}
pub fn classic_classes_v9() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v9.json"),
        include_str!("../../../content/cards/classic-4944-classes-v9.json"),
    )
}
pub fn classic_classes_v10() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v10.json"),
        include_str!("../../../content/cards/classic-4944-classes-v10.json"),
    )
}
pub fn classic_classes_v11() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v11.json"),
        include_str!("../../../content/cards/classic-4944-classes-v11.json"),
    )
}
pub fn classic_classes_v12() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v12.json"),
        include_str!("../../../content/cards/classic-4944-classes-v12.json"),
    )
}
pub fn classic_classes_v13() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v13.json"),
        include_str!("../../../content/cards/classic-4944-classes-v13.json"),
    )
}
pub fn classic_classes_v14() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v14.json"),
        include_str!("../../../content/cards/classic-4944-classes-v14.json"),
    )
}
pub fn classic_classes_v15() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v15.json"),
        include_str!("../../../content/cards/classic-4944-classes-v15.json"),
    )
}
pub fn classic_classes_v16() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v16.json"),
        include_str!("../../../content/cards/classic-4944-classes-v16.json"),
    )
}
pub fn classic_classes_v17() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v17.json"),
        include_str!("../../../content/cards/classic-4944-classes-v17.json"),
    )
}
pub fn classic_classes_v18() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v18.json"),
        include_str!("../../../content/cards/classic-4944-classes-v18.json"),
    )
}
pub fn classic_classes_v19() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v19.json"),
        include_str!("../../../content/cards/classic-4944-classes-v19.json"),
    )
}
/// One ready-made deck shipped with the client. Lists stay as stable
/// card IDs and are validated by tests and by the desktop layer before seating.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetDeck {
    pub id: String,
    pub name: String,
    pub class: Class,
    pub cards: Vec<CardId>,
}
pub fn preset_decks() -> Result<Vec<PresetDeck>, String> {
    serde_json::from_str(include_str!(
        "../../../content/decks/classic-4944-presets.json"
    ))
    .map_err(|error| error.to_string())
}
pub const NAXX_RELEASE: &str = "naxx-6284-classes-v2";
pub const GVG_RELEASE: &str = "gvg-7234-classes-v1";
/// Exact catalog for replaying saves predating flanking Boom Bots.
/// Only the ruleset changed. Keep the historical digest pinned in tests.
pub fn legacy_gvg_catalog() -> Result<ContentCatalog, String> {
    let mut manifest: ReleaseManifest = serde_json::from_str(include_str!(
        "../../../content/history/0.60.18/releases/gvg-7234-classes-v1.json"
    ))
    .map_err(|e| e.to_string())?;
    manifest.ruleset_id = "gvg-7234-rules-v1".into();
    load_json(
        &serde_json::to_string(&manifest).map_err(|e| e.to_string())?,
        include_str!("../../../content/history/0.60.18/cards/gvg-7234-classes-v1.json"),
    )
}
/// Exact pre-revision identities for saved games. Never offered in the new-game selector.
pub fn archived_catalogs() -> Result<Vec<ContentCatalog>, String> {
    Ok(vec![
        load_json(
            include_str!("../../../content/history/0.60.18/releases/classic-4944-classes-v48.json"),
            include_str!("../../../content/history/0.60.18/cards/classic-4944-classes-v48.json"),
        )?,
        load_json(
            include_str!("../../../content/history/0.60.18/releases/naxx-6284-classes-v2.json"),
            include_str!("../../../content/history/0.60.18/cards/naxx-6284-classes-v2.json"),
        )?,
        load_json(
            include_str!("../../../content/history/0.60.18/releases/gvg-7234-classes-v1.json"),
            include_str!("../../../content/history/0.60.18/cards/gvg-7234-classes-v1.json"),
        )?,
        legacy_gvg_catalog()?,
    ])
}
pub fn gvg_classes_v1() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/gvg-7234-classes-v1.json"),
        include_str!("../../../content/cards/gvg-7234-classes-v1.json"),
    )
}

/// Historical Classic slices continue to filter the Classic presets by availability.
pub fn preset_decks_for(release: &str) -> Result<Vec<PresetDeck>, String> {
    match release {
        GVG_RELEASE => {
            #[derive(serde::Deserialize)]
            struct Reference {
                decks: Vec<Entry>,
            }
            #[derive(serde::Deserialize)]
            struct Entry {
                id: String,
                name: String,
                class: Class,
                cards: Vec<CardId>,
            }
            let data: Reference =
                serde_json::from_str(include_str!("../../../content/decks/gvg-7234-preview.json"))
                    .map_err(|e| e.to_string())?;
            Ok(data
                .decks
                .into_iter()
                .map(|d| PresetDeck {
                    id: d.id,
                    name: d.name,
                    class: d.class,
                    cards: d.cards,
                })
                .collect())
        }
        NAXX_RELEASE => serde_json::from_str(include_str!(
            "../../../content/decks/naxx-6284-presets.json"
        ))
        .map_err(|error| error.to_string()),
        _ => preset_decks(),
    }
}
pub fn classic_classes_v20() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v20.json"),
        include_str!("../../../content/cards/classic-4944-classes-v20.json"),
    )
}
pub fn classic_classes_v21() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v21.json"),
        include_str!("../../../content/cards/classic-4944-classes-v21.json"),
    )
}
pub fn classic_classes_v22() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v22.json"),
        include_str!("../../../content/cards/classic-4944-classes-v22.json"),
    )
}
pub fn classic_classes_v23() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v23.json"),
        include_str!("../../../content/cards/classic-4944-classes-v23.json"),
    )
}
pub fn classic_classes_v24() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v24.json"),
        include_str!("../../../content/cards/classic-4944-classes-v24.json"),
    )
}
pub fn classic_classes_v25() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v25.json"),
        include_str!("../../../content/cards/classic-4944-classes-v25.json"),
    )
}
pub fn classic_classes_v26() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v26.json"),
        include_str!("../../../content/cards/classic-4944-classes-v26.json"),
    )
}
pub fn classic_classes_v27() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v27.json"),
        include_str!("../../../content/cards/classic-4944-classes-v27.json"),
    )
}
pub fn classic_classes_v28() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v28.json"),
        include_str!("../../../content/cards/classic-4944-classes-v28.json"),
    )
}
pub fn classic_classes_v29() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v29.json"),
        include_str!("../../../content/cards/classic-4944-classes-v29.json"),
    )
}
pub fn classic_classes_v30() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v30.json"),
        include_str!("../../../content/cards/classic-4944-classes-v30.json"),
    )
}
pub fn classic_classes_v31() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v31.json"),
        include_str!("../../../content/cards/classic-4944-classes-v31.json"),
    )
}
pub fn classic_classes_v32() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v32.json"),
        include_str!("../../../content/cards/classic-4944-classes-v32.json"),
    )
}
#[cfg(test)]
mod classic_v30_content_tests;
#[cfg(test)]
mod classic_v31_content_tests;
#[cfg(test)]
mod classic_v32_content_tests;

pub fn classic_classes_v33() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v33.json"),
        include_str!("../../../content/cards/classic-4944-classes-v33.json"),
    )
}
#[cfg(test)]
mod classic_v33_content_tests;

pub fn classic_classes_v34() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v34.json"),
        include_str!("../../../content/cards/classic-4944-classes-v34.json"),
    )
}
#[cfg(test)]
mod classic_v34_content_tests;

pub fn classic_classes_v35() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v35.json"),
        include_str!("../../../content/cards/classic-4944-classes-v35.json"),
    )
}
#[cfg(test)]
mod classic_v35_content_tests;

pub fn classic_classes_v36() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v36.json"),
        include_str!("../../../content/cards/classic-4944-classes-v36.json"),
    )
}
#[cfg(test)]
mod classic_v36_content_tests;

pub fn classic_classes_v37() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v37.json"),
        include_str!("../../../content/cards/classic-4944-classes-v37.json"),
    )
}
#[cfg(test)]
mod classic_v37_content_tests;

pub fn classic_classes_v38() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v38.json"),
        include_str!("../../../content/cards/classic-4944-classes-v38.json"),
    )
}
#[cfg(test)]
mod classic_v38_content_tests;

#[cfg(test)]
mod classic_v39_content_tests;

pub fn classic_classes_v39() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v39.json"),
        include_str!("../../../content/cards/classic-4944-classes-v39.json"),
    )
}

pub fn classic_classes_v40() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v40.json"),
        include_str!("../../../content/cards/classic-4944-classes-v40.json"),
    )
}
#[cfg(test)]
mod classic_v40_content_tests;

pub fn classic_classes_v41() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v41.json"),
        include_str!("../../../content/cards/classic-4944-classes-v41.json"),
    )
}
#[cfg(test)]
mod classic_v41_content_tests;
pub fn classic_classes_v42() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v42.json"),
        include_str!("../../../content/cards/classic-4944-classes-v42.json"),
    )
}
#[cfg(test)]
mod classic_v42_content_tests;
pub fn classic_classes_v43() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v43.json"),
        include_str!("../../../content/cards/classic-4944-classes-v43.json"),
    )
}
#[cfg(test)]
mod classic_v43_content_tests;
pub fn classic_classes_v44() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v44.json"),
        include_str!("../../../content/cards/classic-4944-classes-v44.json"),
    )
}
#[cfg(test)]
mod classic_v44_content_tests;
pub fn classic_classes_v45() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v45.json"),
        include_str!("../../../content/cards/classic-4944-classes-v45.json"),
    )
}
#[cfg(test)]
mod classic_v45_content_tests;
pub fn classic_classes_v46() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v46.json"),
        include_str!("../../../content/cards/classic-4944-classes-v46.json"),
    )
}
#[cfg(test)]
mod classic_v46_content_tests;
pub fn classic_classes_v47() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v47.json"),
        include_str!("../../../content/cards/classic-4944-classes-v47.json"),
    )
}
#[cfg(test)]
mod classic_v47_content_tests;
pub fn naxx_classes_v2() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/naxx-6284-classes-v2.json"),
        include_str!("../../../content/cards/naxx-6284-classes-v2.json"),
    )
}
pub fn naxx_classes_v1() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/naxx-6284-classes-v1.json"),
        include_str!("../../../content/cards/naxx-6284-classes-v1.json"),
    )
}
pub fn classic_classes_v48() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-classes-v48.json"),
        include_str!("../../../content/cards/classic-4944-classes-v48.json"),
    )
}
pub fn classic_classes() -> Result<ContentCatalog, String> {
    classic_classes_v48()
}
pub fn tgt_ice_barrier() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-ice-barrier-v1.json"),
        include_str!("../../../content/cards/tgt-9786-ice-barrier-v1.json"),
    )
}
pub fn tgt_antonidas() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-antonidas-v1.json"),
        include_str!("../../../content/cards/tgt-9786-antonidas-v1.json"),
    )
}
pub fn classic_commanding_shout() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-commanding-shout-v1.json"),
        include_str!("../../../content/cards/classic-4944-commanding-shout-v1.json"),
    )
}
pub fn tgt_commanding_shout() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-commanding-shout-v1.json"),
        include_str!("../../../content/cards/tgt-9786-commanding-shout-v1.json"),
    )
}
pub fn classic_warsong() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-warsong-v1.json"),
        include_str!("../../../content/cards/classic-4944-warsong-v1.json"),
    )
}
pub fn tgt_warsong() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-warsong-v1.json"),
        include_str!("../../../content/cards/tgt-9786-warsong-v1.json"),
    )
}
pub fn classic_upgrade() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-upgrade-v1.json"),
        include_str!("../../../content/cards/classic-4944-upgrade-v1.json"),
    )
}
pub fn tgt_upgrade() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-upgrade-v1.json"),
        include_str!("../../../content/cards/tgt-9786-upgrade-v1.json"),
    )
}
pub fn classic_heroic_strike() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-heroic-strike-v1.json"),
        include_str!("../../../content/cards/classic-4944-heroic-strike-v1.json"),
    )
}
pub fn tgt_heroic_strike() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-heroic-strike-v1.json"),
        include_str!("../../../content/cards/tgt-9786-heroic-strike-v1.json"),
    )
}
pub fn classic_watcher() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-watcher-v1.json"),
        include_str!("../../../content/cards/classic-4944-watcher-v1.json"),
    )
}
pub fn tgt_watcher() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-watcher-v1.json"),
        include_str!("../../../content/cards/tgt-9786-watcher-v1.json"),
    )
}
pub fn classic_warden() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-warden-v1.json"),
        include_str!("../../../content/cards/classic-4944-warden-v1.json"),
    )
}
pub fn tgt_warden() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-warden-v1.json"),
        include_str!("../../../content/cards/tgt-9786-warden-v1.json"),
    )
}
pub fn classic_coldlight() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-coldlight-v1.json"),
        include_str!("../../../content/cards/classic-4944-coldlight-v1.json"),
    )
}
pub fn tgt_coldlight() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-coldlight-v1.json"),
        include_str!("../../../content/cards/tgt-9786-coldlight-v1.json"),
    )
}
pub fn classic_adjacent_taunt() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-adjacent-taunt-v1.json"),
        include_str!("../../../content/cards/classic-4944-adjacent-taunt-v1.json"),
    )
}
pub fn tgt_adjacent_taunt() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-adjacent-taunt-v1.json"),
        include_str!("../../../content/cards/tgt-9786-adjacent-taunt-v1.json"),
    )
}
pub fn classic_mountain_giant() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-mountain-giant-v1.json"),
        include_str!("../../../content/cards/classic-4944-mountain-giant-v1.json"),
    )
}
pub fn tgt_mountain_giant() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-mountain-giant-v1.json"),
        include_str!("../../../content/cards/tgt-9786-mountain-giant-v1.json"),
    )
}
pub fn classic_giants() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-giants-v1.json"),
        include_str!("../../../content/cards/classic-4944-giants-v1.json"),
    )
}
pub fn tgt_giants() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-giants-v1.json"),
        include_str!("../../../content/cards/tgt-9786-giants-v1.json"),
    )
}
pub fn classic_questing_control_fix() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-questing-control-v1.json"),
        include_str!("../../../content/cards/classic-4944-questing-control-v1.json"),
    )
}
pub fn tgt_control_charge_fix() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-self-damage-decks-v2.json"),
        include_str!("../../../content/cards/tgt-9786-self-damage-decks-v2.json"),
    )
}
pub fn tgt_questing_control_fix() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-questing-control-v1.json"),
        include_str!("../../../content/cards/tgt-9786-questing-control-v1.json"),
    )
}
pub fn classic_questing() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-questing-v1.json"),
        include_str!("../../../content/cards/classic-4944-questing-v1.json"),
    )
}
pub fn tgt_questing() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-questing-v1.json"),
        include_str!("../../../content/cards/tgt-9786-questing-v1.json"),
    )
}
pub fn classic_dread_corsair() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-dread-corsair-v1.json"),
        include_str!("../../../content/cards/classic-4944-dread-corsair-v1.json"),
    )
}
pub fn tgt_dread_corsair() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-dread-corsair-v1.json"),
        include_str!("../../../content/cards/tgt-9786-dread-corsair-v1.json"),
    )
}
pub fn classic_corsair() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-corsair-v1.json"),
        include_str!("../../../content/cards/classic-4944-corsair-v1.json"),
    )
}
pub fn tgt_corsair() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-corsair-v1.json"),
        include_str!("../../../content/cards/tgt-9786-corsair-v1.json"),
    )
}
pub fn classic_deckhand() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-deckhand-v1.json"),
        include_str!("../../../content/cards/classic-4944-deckhand-v1.json"),
    )
}
pub fn tgt_deckhand() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-deckhand-v1.json"),
        include_str!("../../../content/cards/tgt-9786-deckhand-v1.json"),
    )
}
pub fn classic_bloodsail_raider() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-bloodsail-raider-v1.json"),
        include_str!("../../../content/cards/classic-4944-bloodsail-raider-v1.json"),
    )
}
pub fn tgt_bloodsail_raider() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-bloodsail-raider-v1.json"),
        include_str!("../../../content/cards/tgt-9786-bloodsail-raider-v1.json"),
    )
}
pub fn classic_frostwolf() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-frostwolf-v1.json"),
        include_str!("../../../content/cards/classic-4944-frostwolf-v1.json"),
    )
}
pub fn tgt_frostwolf() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-frostwolf-v1.json"),
        include_str!("../../../content/cards/tgt-9786-frostwolf-v1.json"),
    )
}
pub fn classic_battlecry_summon_bodies() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-battlecry-summon-bodies-v1.json"),
        include_str!("../../../content/cards/classic-4944-battlecry-summon-bodies-v1.json"),
    )
}
pub fn tgt_battlecry_summon_bodies() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-battlecry-summon-bodies-v1.json"),
        include_str!("../../../content/cards/tgt-9786-battlecry-summon-bodies-v1.json"),
    )
}
pub fn classic_battlecry_summon() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-battlecry-summon-v1.json"),
        include_str!("../../../content/cards/classic-4944-battlecry-summon-v1.json"),
    )
}
pub fn tgt_battlecry_summon() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-battlecry-summon-v1.json"),
        include_str!("../../../content/cards/tgt-9786-battlecry-summon-v1.json"),
    )
}
pub fn classic_self_damage_decks() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-self-damage-decks-v1.json"),
        include_str!("../../../content/cards/classic-4944-self-damage-decks-v1.json"),
    )
}
pub fn tgt_self_damage_decks() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-self-damage-decks-v1.json"),
        include_str!("../../../content/cards/tgt-9786-self-damage-decks-v1.json"),
    )
}
pub fn classic_blademaster() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-blademaster-v1.json"),
        include_str!("../../../content/cards/classic-4944-blademaster-v1.json"),
    )
}
pub fn tgt_blademaster() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-blademaster-v1.json"),
        include_str!("../../../content/cards/tgt-9786-blademaster-v1.json"),
    )
}
pub fn classic_auctioneer() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-auctioneer-v1.json"),
        include_str!("../../../content/cards/classic-4944-auctioneer-v1.json"),
    )
}
pub fn tgt_auctioneer() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-auctioneer-v1.json"),
        include_str!("../../../content/cards/tgt-9786-auctioneer-v1.json"),
    )
}
pub fn classic_group_heal() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-group-heal-v1.json"),
        include_str!("../../../content/cards/classic-4944-group-heal-v1.json"),
    )
}
pub fn tgt_group_heal() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-group-heal-v1.json"),
        include_str!("../../../content/cards/tgt-9786-group-heal-v1.json"),
    )
}
pub fn classic_enrage_bodies() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-enrage-bodies-v1.json"),
        include_str!("../../../content/cards/classic-4944-enrage-bodies-v1.json"),
    )
}
pub fn tgt_enrage_bodies() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-enrage-bodies-v1.json"),
        include_str!("../../../content/cards/tgt-9786-enrage-bodies-v1.json"),
    )
}
pub fn classic_gurubashi() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-gurubashi-v1.json"),
        include_str!("../../../content/cards/classic-4944-gurubashi-v1.json"),
    )
}
pub fn tgt_gurubashi() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-gurubashi-v1.json"),
        include_str!("../../../content/cards/tgt-9786-gurubashi-v1.json"),
    )
}
pub fn classic_acolyte() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-acolyte-v1.json"),
        include_str!("../../../content/cards/classic-4944-acolyte-v1.json"),
    )
}
pub fn tgt_acolyte() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-acolyte-v1.json"),
        include_str!("../../../content/cards/tgt-9786-acolyte-v1.json"),
    )
}
pub fn classic_raging_worgen() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-raging-worgen-v1.json"),
        include_str!("../../../content/cards/classic-4944-raging-worgen-v1.json"),
    )
}
pub fn tgt_raging_worgen() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-raging-worgen-v1.json"),
        include_str!("../../../content/cards/tgt-9786-raging-worgen-v1.json"),
    )
}
pub fn classic_black_knight() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-black-knight-v1.json"),
        include_str!("../../../content/cards/classic-4944-black-knight-v1.json"),
    )
}
pub fn tgt_black_knight() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-black-knight-v1.json"),
        include_str!("../../../content/cards/tgt-9786-black-knight-v1.json"),
    )
}
pub fn classic_big_game_hunter() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-big-game-hunter-v1.json"),
        include_str!("../../../content/cards/classic-4944-big-game-hunter-v1.json"),
    )
}
pub fn tgt_big_game_hunter() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-big-game-hunter-v1.json"),
        include_str!("../../../content/cards/tgt-9786-big-game-hunter-v1.json"),
    )
}
pub fn classic_alexstrasza() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-alexstrasza-v1.json"),
        include_str!("../../../content/cards/classic-4944-alexstrasza-v1.json"),
    )
}
pub fn tgt_alexstrasza() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-alexstrasza-v1.json"),
        include_str!("../../../content/cards/tgt-9786-alexstrasza-v1.json"),
    )
}
pub fn classic_shield_bodies() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-shield-bodies-v1.json"),
        include_str!("../../../content/cards/classic-4944-shield-bodies-v1.json"),
    )
}
pub fn tgt_shield_bodies() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-shield-bodies-v1.json"),
        include_str!("../../../content/cards/tgt-9786-shield-bodies-v1.json"),
    )
}
pub fn classic_thalnos() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-thalnos-v1.json"),
        include_str!("../../../content/cards/classic-4944-thalnos-v1.json"),
    )
}
pub fn tgt_thalnos() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-thalnos-v1.json"),
        include_str!("../../../content/cards/tgt-9786-thalnos-v1.json"),
    )
}
pub fn classic_shattered_sun() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-shattered-sun-v1.json"),
        include_str!("../../../content/cards/classic-4944-shattered-sun-v1.json"),
    )
}
pub fn tgt_shattered_sun() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-shattered-sun-v1.json"),
        include_str!("../../../content/cards/tgt-9786-shattered-sun-v1.json"),
    )
}
pub fn classic_rampage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-rampage-v1.json"),
        include_str!("../../../content/cards/classic-4944-rampage-v1.json"),
    )
}
pub fn tgt_rampage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-rampage-v1.json"),
        include_str!("../../../content/cards/tgt-9786-rampage-v1.json"),
    )
}
pub fn classic_charge_spell() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-charge-spell-v1.json"),
        include_str!("../../../content/cards/classic-4944-charge-spell-v1.json"),
    )
}
pub fn tgt_charge_spell() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-charge-spell-v1.json"),
        include_str!("../../../content/cards/tgt-9786-charge-spell-v1.json"),
    )
}
pub fn classic_brawl() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-brawl-v1.json"),
        include_str!("../../../content/cards/classic-4944-brawl-v1.json"),
    )
}
pub fn tgt_brawl() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-brawl-v1.json"),
        include_str!("../../../content/cards/tgt-9786-brawl-v1.json"),
    )
}
pub fn classic_gorehowl() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-gorehowl-v1.json"),
        include_str!("../../../content/cards/classic-4944-gorehowl-v1.json"),
    )
}
pub fn tgt_gorehowl() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-gorehowl-v1.json"),
        include_str!("../../../content/cards/tgt-9786-gorehowl-v1.json"),
    )
}
pub fn classic_cone_of_cold() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-cone-of-cold-v1.json"),
        include_str!("../../../content/cards/classic-4944-cone-of-cold-v1.json"),
    )
}
pub fn tgt_cone_of_cold() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-cone-of-cold-v1.json"),
        include_str!("../../../content/cards/tgt-9786-cone-of-cold-v1.json"),
    )
}
pub fn classic_arcane_missiles() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-arcane-missiles-v1.json"),
        include_str!("../../../content/cards/classic-4944-arcane-missiles-v1.json"),
    )
}
pub fn tgt_arcane_missiles() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-arcane-missiles-v1.json"),
        include_str!("../../../content/cards/tgt-9786-arcane-missiles-v1.json"),
    )
}
pub fn classic_ice_lance() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-ice-lance-v1.json"),
        include_str!("../../../content/cards/classic-4944-ice-lance-v1.json"),
    )
}
pub fn tgt_ice_lance() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-ice-lance-v1.json"),
        include_str!("../../../content/cards/tgt-9786-ice-lance-v1.json"),
    )
}
pub fn classic_enrage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-enrage-v1.json"),
        include_str!("../../../content/cards/classic-4944-enrage-v1.json"),
    )
}
pub fn tgt_enrage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-enrage-v1.json"),
        include_str!("../../../content/cards/tgt-9786-enrage-v1.json"),
    )
}
pub fn classic_rage_buff() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-rage-buff-v1.json"),
        include_str!("../../../content/cards/classic-4944-rage-buff-v1.json"),
    )
}
pub fn tgt_rage_buff() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-rage-buff-v1.json"),
        include_str!("../../../content/cards/tgt-9786-rage-buff-v1.json"),
    )
}
pub fn classic_slam() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-slam-v1.json"),
        include_str!("../../../content/cards/classic-4944-slam-v1.json"),
    )
}
pub fn tgt_slam() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-slam-v1.json"),
        include_str!("../../../content/cards/tgt-9786-slam-v1.json"),
    )
}
pub fn classic_conditional_damage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-conditional-damage-v1.json"),
        include_str!("../../../content/cards/classic-4944-conditional-damage-v1.json"),
    )
}
pub fn tgt_conditional_damage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-conditional-damage-v1.json"),
        include_str!("../../../content/cards/tgt-9786-conditional-damage-v1.json"),
    )
}
pub fn classic_damage_triggers() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-damage-triggers-v1.json"),
        include_str!("../../../content/cards/classic-4944-damage-triggers-v1.json"),
    )
}
pub fn tgt_damage_triggers() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-damage-triggers-v1.json"),
        include_str!("../../../content/cards/tgt-9786-damage-triggers-v1.json"),
    )
}
pub fn classic_battle_rage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-battle-rage-v1.json"),
        include_str!("../../../content/cards/classic-4944-battle-rage-v1.json"),
    )
}
pub fn tgt_battle_rage() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-battle-rage-v1.json"),
        include_str!("../../../content/cards/tgt-9786-battle-rage-v1.json"),
    )
}
pub fn classic_cleave() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-cleave-v1.json"),
        include_str!("../../../content/cards/classic-4944-cleave-v1.json"),
    )
}
pub fn tgt_cleave() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-cleave-v1.json"),
        include_str!("../../../content/cards/tgt-9786-cleave-v1.json"),
    )
}
pub fn classic_finishers() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-finishers-v1.json"),
        include_str!("../../../content/cards/classic-4944-finishers-v1.json"),
    )
}
pub fn tgt_finishers() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-finishers-v1.json"),
        include_str!("../../../content/cards/tgt-9786-finishers-v1.json"),
    )
}
pub fn classic_water_elemental() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-water-elemental-v1.json"),
        include_str!("../../../content/cards/classic-4944-water-elemental-v1.json"),
    )
}
pub fn tgt_water_elemental() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-water-elemental-v1.json"),
        include_str!("../../../content/cards/tgt-9786-water-elemental-v1.json"),
    )
}
pub fn classic_cost_aura() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-cost-aura-v1.json"),
        include_str!("../../../content/cards/classic-4944-cost-aura-v1.json"),
    )
}
pub fn tgt_cost_aura() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-cost-aura-v1.json"),
        include_str!("../../../content/cards/tgt-9786-cost-aura-v1.json"),
    )
}
pub fn classic_spell_trigger() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-spell-trigger-v1.json"),
        include_str!("../../../content/cards/classic-4944-spell-trigger-v1.json"),
    )
}
pub fn tgt_spell_trigger() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-spell-trigger-v1.json"),
        include_str!("../../../content/cards/tgt-9786-spell-trigger-v1.json"),
    )
}
pub fn classic_class_spells() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-class-spells-v1.json"),
        include_str!("../../../content/cards/classic-4944-class-spells-v1.json"),
    )
}
pub fn tgt_class_spells() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-class-spells-v1.json"),
        include_str!("../../../content/cards/tgt-9786-class-spells-v1.json"),
    )
}
pub fn classic_equip() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-equip-v1.json"),
        include_str!("../../../content/cards/classic-4944-equip-v1.json"),
    )
}
pub fn tgt_equip() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-equip-v1.json"),
        include_str!("../../../content/cards/tgt-9786-equip-v1.json"),
    )
}
pub fn tgt_class_minion_v2() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-class-minion-v2.json"),
        include_str!("../../../content/cards/tgt-9786-class-minion-v2.json"),
    )
}
pub fn tgt_weapon_break() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-weapon-break-v1.json"),
        include_str!("../../../content/cards/tgt-9786-weapon-break-v1.json"),
    )
}
pub fn classic_legendary() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-legendary-v1.json"),
        include_str!("../../../content/cards/classic-4944-legendary-v1.json"),
    )
}
pub fn tgt_legendary() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-legendary-v1.json"),
        include_str!("../../../content/cards/tgt-9786-legendary-v1.json"),
    )
}
pub fn classic_poisonous() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-poisonous-v1.json"),
        include_str!("../../../content/cards/classic-4944-poisonous-v1.json"),
    )
}
pub fn tgt_poisonous() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-poisonous-v1.json"),
        include_str!("../../../content/cards/tgt-9786-poisonous-v1.json"),
    )
}
pub fn classic_battlecry() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/classic-4944-battlecry-v1.json"),
        include_str!("../../../content/cards/classic-4944-battlecry-v1.json"),
    )
}
pub fn tgt_battlecry() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-battlecry-v1.json"),
        include_str!("../../../content/cards/tgt-9786-battlecry-v1.json"),
    )
}
pub fn tgt_expanded() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-expanded-v1.json"),
        include_str!("../../../content/cards/tgt-9786-expanded-v1.json"),
    )
}
pub fn tgt_slice() -> Result<ContentCatalog, String> {
    load_json(
        include_str!("../../../content/releases/tgt-9786-slice-v1.json"),
        include_str!("../../../content/cards/tgt-9786-slice-v1.json"),
    )
}
pub fn available_catalogs() -> Result<Vec<ContentCatalog>, String> {
    Ok(vec![
        classic_slice()?,
        classic_expanded()?,
        classic_expanded_v2()?,
        classic_batch()?,
        classic_shield()?,
        classic_freeze()?,
        classic_silence()?,
        classic_windfury()?,
        classic_stealth()?,
        classic_spell_damage()?,
        classic_random_destroy()?,
        classic_battlecry()?,
        classic_poisonous()?,
        classic_legendary()?,
        classic_weapon_break()?,
        classic_weapon_draw()?,
        classic_deathrattle()?,
        classic_summon()?,
        classic_summon2()?,
        naxx_slice()?,
        naxx_classes_v1()?,
        naxx_classes_v2()?,
        gvg_classes_v1()?,
        gvg_slice()?,
        gvg_shredder()?,
        brm_slice()?,
        tgt_slice()?,
        tgt_expanded()?,
        tgt_battlecry()?,
        tgt_poisonous()?,
        tgt_legendary()?,
        tgt_weapon_break()?,
        tgt_weapon_draw()?,
        tgt_deathrattle()?,
        tgt_summon()?,
        tgt_summon2()?,
        tgt_aoe()?,
        tgt_weapon_deathrattle()?,
        classic_polymorph()?,
        tgt_polymorph()?,
        tgt_random_summon()?,
        tgt_random_summon2()?,
        tgt_drawback()?,
        classic_control()?,
        tgt_control()?,
        tgt_pair()?,
        tgt_resurrect()?,
        classic_class_minion()?,
        tgt_class_minion()?,
        classic_class_minion_v2()?,
        tgt_class_minion_v2()?,
        classic_equip()?,
        tgt_equip()?,
        classic_class_spells()?,
        tgt_class_spells()?,
        classic_spell_trigger()?,
        tgt_spell_trigger()?,
        classic_cost_aura()?,
        tgt_cost_aura()?,
        classic_water_elemental()?,
        tgt_water_elemental()?,
        classic_finishers()?,
        tgt_finishers()?,
        classic_cleave()?,
        tgt_cleave()?,
        classic_control_charge_fix()?,
        tgt_control_charge_fix()?,
        classic_antonidas()?,
        tgt_antonidas()?,
        classic_ice_barrier()?,
        classic_classes_v1()?,
        classic_classes_v2()?,
        classic_classes_v3()?,
        classic_classes_v4()?,
        classic_classes_v5()?,
        classic_classes_v6()?,
        classic_classes_v7()?,
        classic_classes_v8()?,
        classic_classes_v9()?,
        classic_classes_v10()?,
        classic_classes_v11()?,
        classic_classes_v12()?,
        classic_classes_v13()?,
        classic_classes_v14()?,
        classic_classes_v15()?,
        classic_classes_v16()?,
        classic_classes_v17()?,
        classic_classes_v18()?,
        classic_classes_v19()?,
        classic_classes_v20()?,
        classic_classes_v21()?,
        classic_classes_v22()?,
        classic_classes_v23()?,
        classic_classes_v24()?,
        classic_classes_v25()?,
        classic_classes_v26()?,
        classic_classes_v27()?,
        classic_classes_v28()?,
        classic_classes_v29()?,
        classic_classes_v30()?,
        classic_classes_v31()?,
        classic_classes_v32()?,
        classic_classes_v33()?,
        classic_classes_v34()?,
        classic_classes_v35()?,
        classic_classes_v36()?,
        classic_classes_v37()?,
        classic_classes_v38()?,
        classic_classes_v39()?,
        classic_classes_v40()?,
        classic_classes_v41()?,
        classic_classes_v42()?,
        classic_classes_v43()?,
        classic_classes_v44()?,
        classic_classes_v45()?,
        classic_classes_v46()?,
        classic_classes_v47()?,
        classic_classes()?,
        tgt_ice_barrier()?,
        classic_commanding_shout()?,
        tgt_commanding_shout()?,
        classic_warsong()?,
        tgt_warsong()?,
        classic_upgrade()?,
        tgt_upgrade()?,
        classic_heroic_strike()?,
        tgt_heroic_strike()?,
        classic_watcher()?,
        tgt_watcher()?,
        classic_warden()?,
        tgt_warden()?,
        classic_coldlight()?,
        tgt_coldlight()?,
        classic_adjacent_taunt()?,
        tgt_adjacent_taunt()?,
        classic_mountain_giant()?,
        tgt_mountain_giant()?,
        classic_giants()?,
        tgt_giants()?,
        classic_questing_control_fix()?,
        tgt_questing_control_fix()?,
        classic_questing()?,
        tgt_questing()?,
        classic_dread_corsair()?,
        tgt_dread_corsair()?,
        classic_corsair()?,
        tgt_corsair()?,
        classic_deckhand()?,
        tgt_deckhand()?,
        classic_bloodsail_raider()?,
        tgt_bloodsail_raider()?,
        classic_frostwolf()?,
        tgt_frostwolf()?,
        classic_battlecry_summon_bodies()?,
        tgt_battlecry_summon_bodies()?,
        classic_battlecry_summon()?,
        tgt_battlecry_summon()?,
        classic_self_damage_decks()?,
        tgt_self_damage_decks()?,
        classic_blademaster()?,
        tgt_blademaster()?,
        classic_auctioneer()?,
        tgt_auctioneer()?,
        classic_group_heal()?,
        tgt_group_heal()?,
        classic_enrage_bodies()?,
        tgt_enrage_bodies()?,
        classic_gurubashi()?,
        tgt_gurubashi()?,
        classic_acolyte()?,
        tgt_acolyte()?,
        classic_raging_worgen()?,
        tgt_raging_worgen()?,
        classic_black_knight()?,
        tgt_black_knight()?,
        classic_big_game_hunter()?,
        tgt_big_game_hunter()?,
        classic_alexstrasza()?,
        tgt_alexstrasza()?,
        classic_shield_bodies()?,
        tgt_shield_bodies()?,
        classic_thalnos()?,
        tgt_thalnos()?,
        classic_shattered_sun()?,
        tgt_shattered_sun()?,
        classic_rampage()?,
        tgt_rampage()?,
        classic_charge_spell()?,
        tgt_charge_spell()?,
        classic_brawl()?,
        tgt_brawl()?,
        classic_gorehowl()?,
        tgt_gorehowl()?,
        classic_cone_of_cold()?,
        tgt_cone_of_cold()?,
        classic_arcane_missiles()?,
        tgt_arcane_missiles()?,
        classic_ice_lance()?,
        tgt_ice_lance()?,
        classic_enrage()?,
        tgt_enrage()?,
        classic_rage_buff()?,
        tgt_rage_buff()?,
        classic_slam()?,
        tgt_slam()?,
        classic_conditional_damage()?,
        tgt_conditional_damage()?,
        classic_damage_triggers()?,
        tgt_damage_triggers()?,
        classic_battle_rage()?,
        tgt_battle_rage()?,
    ])
}
#[derive(Clone, Copy)]
enum PresetPatch {
    SelfDamageDecks,
    Unchanged,
    RagingWorgen,
    BlackKnight,
    BigGameHunter,
    Alexstrasza,
    ShieldBodies,
    Thalnos,
    ShatteredSun,
    Rampage,
    Charge,
    Brawl,
    Gorehowl,
    ConeOfCold,
    ArcaneMissiles,
}
fn preset_parent(release: &str) -> Option<(&'static str, PresetPatch)> {
    match release {
        "classic-4944-ice-barrier-v1" => {
            Some(("classic-4944-antonidas-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-ice-barrier-v1" => Some(("tgt-9786-antonidas-v1", PresetPatch::Unchanged)),
        "classic-4944-antonidas-v1" => {
            Some(("classic-4944-commanding-shout-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-antonidas-v1" => Some(("tgt-9786-commanding-shout-v1", PresetPatch::Unchanged)),
        "classic-4944-commanding-shout-v1" => {
            Some(("classic-4944-warsong-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-commanding-shout-v1" => Some(("tgt-9786-warsong-v1", PresetPatch::Unchanged)),
        "classic-4944-warsong-v1" => Some(("classic-4944-upgrade-v1", PresetPatch::Unchanged)),
        "tgt-9786-warsong-v1" => Some(("tgt-9786-upgrade-v1", PresetPatch::Unchanged)),
        "classic-4944-upgrade-v1" => {
            Some(("classic-4944-heroic-strike-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-upgrade-v1" => Some(("tgt-9786-heroic-strike-v1", PresetPatch::Unchanged)),
        "classic-4944-heroic-strike-v1" => {
            Some(("classic-4944-watcher-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-heroic-strike-v1" => Some(("tgt-9786-watcher-v1", PresetPatch::Unchanged)),
        "classic-4944-watcher-v1" => Some(("classic-4944-warden-v1", PresetPatch::Unchanged)),
        "tgt-9786-watcher-v1" => Some(("tgt-9786-warden-v1", PresetPatch::Unchanged)),
        "classic-4944-warden-v1" => Some(("classic-4944-coldlight-v1", PresetPatch::Unchanged)),
        "tgt-9786-warden-v1" => Some(("tgt-9786-coldlight-v1", PresetPatch::Unchanged)),
        "classic-4944-coldlight-v1" => {
            Some(("classic-4944-adjacent-taunt-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-coldlight-v1" => Some(("tgt-9786-adjacent-taunt-v1", PresetPatch::Unchanged)),
        "classic-4944-adjacent-taunt-v1" => {
            Some(("classic-4944-mountain-giant-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-adjacent-taunt-v1" => {
            Some(("tgt-9786-mountain-giant-v1", PresetPatch::Unchanged))
        }
        "classic-4944-mountain-giant-v1" => {
            Some(("classic-4944-giants-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-mountain-giant-v1" => Some(("tgt-9786-giants-v1", PresetPatch::Unchanged)),
        "classic-4944-giants-v1" => {
            Some(("classic-4944-questing-control-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-giants-v1" => Some(("tgt-9786-questing-control-v1", PresetPatch::Unchanged)),
        "classic-4944-self-damage-decks-v2" => {
            Some(("classic-4944-self-damage-decks-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-self-damage-decks-v2" => {
            Some(("tgt-9786-self-damage-decks-v1", PresetPatch::Unchanged))
        }
        "classic-4944-questing-control-v1" => {
            Some(("classic-4944-questing-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-questing-control-v1" => Some(("tgt-9786-questing-v1", PresetPatch::Unchanged)),
        "classic-4944-questing-v1" => {
            Some(("classic-4944-dread-corsair-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-questing-v1" => Some(("tgt-9786-dread-corsair-v1", PresetPatch::Unchanged)),
        "classic-4944-dread-corsair-v1" => {
            Some(("classic-4944-corsair-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-dread-corsair-v1" => Some(("tgt-9786-corsair-v1", PresetPatch::Unchanged)),
        "classic-4944-corsair-v1" => Some(("classic-4944-deckhand-v1", PresetPatch::Unchanged)),
        "tgt-9786-corsair-v1" => Some(("tgt-9786-deckhand-v1", PresetPatch::Unchanged)),
        "classic-4944-deckhand-v1" => {
            Some(("classic-4944-bloodsail-raider-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-deckhand-v1" => Some(("tgt-9786-bloodsail-raider-v1", PresetPatch::Unchanged)),
        "classic-4944-bloodsail-raider-v1" => {
            Some(("classic-4944-frostwolf-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-bloodsail-raider-v1" => Some(("tgt-9786-frostwolf-v1", PresetPatch::Unchanged)),
        "classic-4944-frostwolf-v1" => Some((
            "classic-4944-battlecry-summon-bodies-v1",
            PresetPatch::Unchanged,
        )),
        "tgt-9786-frostwolf-v1" => Some((
            "tgt-9786-battlecry-summon-bodies-v1",
            PresetPatch::Unchanged,
        )),
        "classic-4944-battlecry-summon-bodies-v1" => {
            Some(("classic-4944-battlecry-summon-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-battlecry-summon-bodies-v1" => {
            Some(("tgt-9786-battlecry-summon-v1", PresetPatch::Unchanged))
        }
        "classic-4944-battlecry-summon-v1" => {
            Some(("classic-4944-self-damage-decks-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-battlecry-summon-v1" => {
            Some(("tgt-9786-self-damage-decks-v1", PresetPatch::Unchanged))
        }
        "classic-4944-self-damage-decks-v1" => {
            Some(("classic-4944-blademaster-v1", PresetPatch::SelfDamageDecks))
        }
        "tgt-9786-self-damage-decks-v1" => {
            Some(("tgt-9786-blademaster-v1", PresetPatch::SelfDamageDecks))
        }

        "classic-4944-blademaster-v1" => {
            Some(("classic-4944-auctioneer-v1", PresetPatch::Unchanged))
        }
        "classic-4944-auctioneer-v1" => {
            Some(("classic-4944-group-heal-v1", PresetPatch::Unchanged))
        }
        "classic-4944-group-heal-v1" => {
            Some(("classic-4944-enrage-bodies-v1", PresetPatch::Unchanged))
        }
        "classic-4944-enrage-bodies-v1" => {
            Some(("classic-4944-gurubashi-v1", PresetPatch::Unchanged))
        }
        "classic-4944-gurubashi-v1" => Some(("classic-4944-acolyte-v1", PresetPatch::Unchanged)),
        "classic-4944-acolyte-v1" => {
            Some(("classic-4944-raging-worgen-v1", PresetPatch::Unchanged))
        }
        "tgt-9786-blademaster-v1" => Some(("tgt-9786-auctioneer-v1", PresetPatch::Unchanged)),
        "tgt-9786-auctioneer-v1" => Some(("tgt-9786-group-heal-v1", PresetPatch::Unchanged)),
        "tgt-9786-group-heal-v1" => Some(("tgt-9786-enrage-bodies-v1", PresetPatch::Unchanged)),
        "tgt-9786-enrage-bodies-v1" => Some(("tgt-9786-gurubashi-v1", PresetPatch::Unchanged)),
        "tgt-9786-gurubashi-v1" => Some(("tgt-9786-acolyte-v1", PresetPatch::Unchanged)),
        "tgt-9786-acolyte-v1" => Some(("tgt-9786-raging-worgen-v1", PresetPatch::Unchanged)),
        "classic-4944-raging-worgen-v1" => {
            Some(("classic-4944-black-knight-v1", PresetPatch::RagingWorgen))
        }
        "tgt-9786-raging-worgen-v1" => {
            Some(("tgt-9786-black-knight-v1", PresetPatch::RagingWorgen))
        }
        "classic-4944-black-knight-v1" => {
            Some(("classic-4944-big-game-hunter-v1", PresetPatch::BlackKnight))
        }
        "tgt-9786-black-knight-v1" => {
            Some(("tgt-9786-big-game-hunter-v1", PresetPatch::BlackKnight))
        }
        "classic-4944-big-game-hunter-v1" => {
            Some(("classic-4944-alexstrasza-v1", PresetPatch::BigGameHunter))
        }
        "tgt-9786-big-game-hunter-v1" => {
            Some(("tgt-9786-alexstrasza-v1", PresetPatch::BigGameHunter))
        }
        "classic-4944-alexstrasza-v1" => {
            Some(("classic-4944-shield-bodies-v1", PresetPatch::Alexstrasza))
        }
        "tgt-9786-alexstrasza-v1" => Some(("tgt-9786-shield-bodies-v1", PresetPatch::Alexstrasza)),
        "classic-4944-shield-bodies-v1" => {
            Some(("classic-4944-thalnos-v1", PresetPatch::ShieldBodies))
        }
        "tgt-9786-shield-bodies-v1" => Some(("tgt-9786-thalnos-v1", PresetPatch::ShieldBodies)),
        "classic-4944-thalnos-v1" => Some(("classic-4944-shattered-sun-v1", PresetPatch::Thalnos)),
        "tgt-9786-thalnos-v1" => Some(("tgt-9786-shattered-sun-v1", PresetPatch::Thalnos)),
        "classic-4944-shattered-sun-v1" => {
            Some(("classic-4944-rampage-v1", PresetPatch::ShatteredSun))
        }
        "tgt-9786-shattered-sun-v1" => Some(("tgt-9786-rampage-v1", PresetPatch::ShatteredSun)),
        "classic-4944-rampage-v1" => Some(("classic-4944-charge-spell-v1", PresetPatch::Rampage)),
        "tgt-9786-rampage-v1" => Some(("tgt-9786-charge-spell-v1", PresetPatch::Rampage)),
        "classic-4944-charge-spell-v1" => Some(("classic-4944-brawl-v1", PresetPatch::Charge)),
        "tgt-9786-charge-spell-v1" => Some(("tgt-9786-brawl-v1", PresetPatch::Charge)),
        "classic-4944-brawl-v1" => Some(("classic-4944-gorehowl-v1", PresetPatch::Brawl)),
        "tgt-9786-brawl-v1" => Some(("tgt-9786-gorehowl-v1", PresetPatch::Brawl)),
        "classic-4944-gorehowl-v1" => Some(("classic-4944-cone-of-cold-v1", PresetPatch::Gorehowl)),
        "tgt-9786-gorehowl-v1" => Some(("tgt-9786-cone-of-cold-v1", PresetPatch::Gorehowl)),
        "classic-4944-cone-of-cold-v1" => {
            Some(("classic-4944-arcane-missiles-v1", PresetPatch::ConeOfCold))
        }
        "tgt-9786-cone-of-cold-v1" => {
            Some(("tgt-9786-arcane-missiles-v1", PresetPatch::ConeOfCold))
        }
        "classic-4944-arcane-missiles-v1" => {
            Some(("classic-4944-ice-lance-v1", PresetPatch::ArcaneMissiles))
        }
        "tgt-9786-arcane-missiles-v1" => {
            Some(("tgt-9786-ice-lance-v1", PresetPatch::ArcaneMissiles))
        }
        _ => None,
    }
}
/// Classes with a fixed preset in this catalog. The nine-class catalogs expose
/// all nine; historical two-class slices expose Mage and Warrior only.
pub fn playable_classes(release_id: &str) -> Vec<Class> {
    if matches!(
        release_id,
        "classic-4944-classes-v1"
            | "classic-4944-classes-v2"
            | "classic-4944-classes-v3"
            | "classic-4944-classes-v4"
            | "classic-4944-classes-v5"
            | "classic-4944-classes-v6"
            | "classic-4944-classes-v7"
            | "classic-4944-classes-v8"
            | "classic-4944-classes-v9"
            | "classic-4944-classes-v10"
            | "classic-4944-classes-v11"
            | "classic-4944-classes-v12"
            | "classic-4944-classes-v13"
            | "classic-4944-classes-v14"
            | "classic-4944-classes-v15"
            | "classic-4944-classes-v16"
            | "classic-4944-classes-v17"
            | "classic-4944-classes-v18"
            | "classic-4944-classes-v19"
            | "classic-4944-classes-v20"
            | "classic-4944-classes-v21"
            | "classic-4944-classes-v22"
            | "classic-4944-classes-v23"
            | "classic-4944-classes-v24"
            | "classic-4944-classes-v25"
            | "classic-4944-classes-v26"
            | "classic-4944-classes-v27"
            | "classic-4944-classes-v28"
            | "classic-4944-classes-v29"
            | "classic-4944-classes-v30"
            | "classic-4944-classes-v31"
            | "classic-4944-classes-v32"
            | "classic-4944-classes-v33"
            | "classic-4944-classes-v34"
            | "classic-4944-classes-v35"
            | "classic-4944-classes-v36"
            | "classic-4944-classes-v37"
            | "classic-4944-classes-v38"
            | "classic-4944-classes-v39"
            | "classic-4944-classes-v40"
            | "classic-4944-classes-v41"
            | "classic-4944-classes-v42"
            | "classic-4944-classes-v43"
            | "classic-4944-classes-v44"
            | "classic-4944-classes-v45"
            | "classic-4944-classes-v46"
            | "classic-4944-classes-v47"
            | "classic-4944-classes-v48"
            | "naxx-6284-classes-v1"
            | "naxx-6284-classes-v2"
            | GVG_RELEASE
    ) {
        Class::ALL.to_vec()
    } else {
        vec![Class::Mage, Class::Warrior]
    }
}

/// Picks the opponent. `requested` is the player's explicit choice; `roll` is
/// the AI's seat draw when the player leaves the opponent open. Mirror matches
/// are allowed, matching the client's "any class" option.
pub fn choose_opponent(
    release_id: &str,
    requested: Option<Class>,
    roll: u64,
) -> Result<Class, String> {
    let options = playable_classes(release_id);
    match requested {
        Some(class) if options.contains(&class) => Ok(class),
        Some(class) => Err(format!("当前卡池不支持对手职业 {class:?}")),
        None => Ok(options[(roll % options.len() as u64) as usize]),
    }
}
pub fn fixed_deck_for(release_id: &str, class: Class) -> Result<Vec<CardId>, String> {
    match release_id {
        NAXX_RELEASE | GVG_RELEASE => {
            return preset_decks_for(release_id)?
                .into_iter()
                .find(|deck| deck.class == class)
                .map(|deck| deck.cards)
                .ok_or_else(|| format!("Missing preset for {release_id} {class:?}"));
        }
        "naxx-6284-classes-v1" => {
            let mut deck = fixed_deck_for("classic-4944-classes-v48", class)?;
            // Dedicated test decks exercise the new neutrals with all nine classes.
            deck.truncate(24);
            deck.extend(
                [
                    "FP1_002", "FP1_007", "FP1_008", "FP1_010", "FP1_012", "FP1_024",
                ]
                .map(CardId::from),
            );
            return Ok(deck);
        }
        "classic-4944-classes-v1" | "classic-4944-classes-v2" => return classes_deck(class),
        "classic-4944-classes-v3" => return classes_deck_v3(class),
        "classic-4944-classes-v4" => return classes_deck_v4(class),
        "classic-4944-classes-v5" => return classes_deck_v5(class),
        "classic-4944-classes-v6" => return classes_deck_v6(class),
        "classic-4944-classes-v7" => return classes_deck_v7(class),
        "classic-4944-classes-v8" => return classes_deck_v8(class),
        "classic-4944-classes-v9" => return classes_deck_v9(class),
        "classic-4944-classes-v10" => return classes_deck_v10(class),
        "classic-4944-classes-v11" => return classes_deck_v11(class),
        "classic-4944-classes-v12" => return classes_deck_v12(class),
        "classic-4944-classes-v13" => return classes_deck_v13(class),
        "classic-4944-classes-v14" => return classes_deck_v14(class),
        "classic-4944-classes-v15" => return classes_deck_v15(class),
        "classic-4944-classes-v16" => return classes_deck_v16(class),
        "classic-4944-classes-v17" => return classes_deck_v17(class),
        "classic-4944-classes-v18" => return classes_deck_v18(class),
        "classic-4944-classes-v19" => return classes_deck_v19(class),
        "classic-4944-classes-v20" => return classes_deck_v20(class),
        "classic-4944-classes-v21" => return classes_deck_v21(class),
        "classic-4944-classes-v22" => return classes_deck_v22(class),
        "classic-4944-classes-v23" => return classes_deck_v23(class),
        "classic-4944-classes-v24" => return classes_deck_v24(class),
        "classic-4944-classes-v25" => return classes_deck_v25(class),
        "classic-4944-classes-v26" => return classes_deck_v26(class),
        "classic-4944-classes-v27" => return classes_deck_v27(class),
        "classic-4944-classes-v28" => return classes_deck_v28(class),
        "classic-4944-classes-v29" => return classes_deck_v29(class),
        "classic-4944-classes-v30" => return classes_deck_v30(class),
        "classic-4944-classes-v31" => return classes_deck_v31(class),
        "classic-4944-classes-v32" => return classes_deck_v31(class),
        "classic-4944-classes-v33" => return classes_deck_v33(class),
        "classic-4944-classes-v34" => return classes_deck_v34(class),
        "classic-4944-classes-v35" => return classes_deck_v35(class),
        "classic-4944-classes-v36" => return classes_deck_v36(class),
        "classic-4944-classes-v37" => return classes_deck_v37(class),
        "classic-4944-classes-v38" => return classes_deck_v38(class),
        "classic-4944-classes-v39" => return classes_deck_v39(class),
        "classic-4944-classes-v41" => return classes_deck_v41(class),
        "classic-4944-classes-v42" => return classes_deck_v42(class),
        "classic-4944-classes-v43" => return classes_deck_v43(class),
        "classic-4944-classes-v44" => return classes_deck_v44(class),
        "classic-4944-classes-v45" => return classes_deck_v45(class),
        "classic-4944-classes-v46" => return classes_deck_v46(class),
        "classic-4944-classes-v47" => return classes_deck_v47(class),
        "classic-4944-classes-v48" if class == Class::Rogue => {
            return Ok([
                "CS2_072", "CS2_073", "CS2_074", "CS2_075", "CS2_076", "CS2_077", "CS2_080",
                "CS2_233", "EX1_124", "EX1_126", "EX1_128", "EX1_129", "EX1_131", "EX1_133",
                "EX1_134", "EX1_137", "EX1_144", "EX1_145", "EX1_278", "EX1_522", "EX1_581",
                "EX1_613", "NEW1_004", "NEW1_005", "NEW1_006", "NEW1_014", "CS2_072", "EX1_124",
                "EX1_129", "EX1_134",
            ]
            .into_iter()
            .map(CardId::from)
            .collect())
        }
        "classic-4944-classes-v48" => return classes_deck_v47(class),
        "classic-4944-classes-v40" => return classes_deck_v40(class),
        _ => {}
    }
    // Resolve additions before calling the legacy builder. No extension frame
    // remains recursively active while the large published match executes.
    let mut base = release_id;
    let mut patches = Vec::new();
    while let Some((parent, patch)) = preset_parent(base) {
        patches.push((parent, patch));
        base = parent;
    }
    let mut deck = fixed_deck_for_published_profiles(base, class)?;
    for (parent, patch) in patches.into_iter().rev() {
        apply_preset_patch(&mut deck, class, parent, patch)?;
    }
    Ok(deck)
}
fn preset_catalog(release: &str) -> Result<ContentCatalog, String> {
    match release {
        "classic-4944-ice-lance-v1" => classic_ice_lance(),
        "tgt-9786-ice-lance-v1" => tgt_ice_lance(),
        "classic-4944-arcane-missiles-v1" => classic_arcane_missiles(),
        "tgt-9786-arcane-missiles-v1" => tgt_arcane_missiles(),
        "classic-4944-brawl-v1" => classic_brawl(),
        "tgt-9786-brawl-v1" => tgt_brawl(),
        "classic-4944-rampage-v1" => classic_rampage(),
        "tgt-9786-rampage-v1" => tgt_rampage(),
        "classic-4944-shattered-sun-v1" => classic_shattered_sun(),
        "tgt-9786-shattered-sun-v1" => tgt_shattered_sun(),
        _ => Err("unsupported preset data parent".into()),
    }
}
fn apply_preset_patch(
    deck: &mut [CardId],
    class: Class,
    parent: &str,
    patch: PresetPatch,
) -> Result<(), String> {
    use PresetPatch::*;
    match patch {
        SelfDamageDecks => {
            let swaps: &[(&str, &str)] = match (class, parent.starts_with("classic-")) {
                (Class::Mage, true) => &[
                    ("NEW1_012", "EX1_095"),
                    ("EX1_029", "CS2_181"),
                    ("EX1_002", "DS1_055"),
                    ("EX1_067", "EX1_007"),
                ],
                (Class::Warrior, true) => &[
                    ("EX1_561", "EX1_399"),
                    ("EX1_029", "CS2_181"),
                    ("EX1_029", "DS1_055"),
                    ("EX1_002", "EX1_007"),
                    ("EX1_067", "EX1_390"),
                    ("EX1_398", "EX1_007"),
                    ("EX1_606", "EX1_400"),
                ],
                (Class::Mage, false) => &[
                    ("FP1_014", "EX1_095"),
                    ("EX1_020", "CS2_181"),
                    ("EX1_002", "DS1_055"),
                    ("EX1_067", "EX1_007"),
                ],
                (Class::Warrior, false) => &[
                    ("EX1_561", "EX1_399"),
                    ("FP1_014", "CS2_181"),
                    ("FP1_015", "DS1_055"),
                    ("EX1_002", "EX1_007"),
                    ("EX1_067", "EX1_390"),
                    ("EX1_398", "EX1_007"),
                    ("EX1_606", "EX1_400"),
                ],
                _ => return Err("this preset only supports Mage and Warrior".into()),
            };
            for (old, new) in swaps {
                let i = deck
                    .iter()
                    .position(|id| id.0 == *old)
                    .ok_or("curated preset parent card missing")?;
                deck[i] = (*new).into();
            }
            return Ok(());
        }

        Unchanged => return Ok(()),
        ArcaneMissiles | ConeOfCold if class != Class::Mage => return Ok(()),
        Gorehowl | Brawl | Charge | Rampage if class != Class::Warrior => return Ok(()),
        _ => {}
    }
    if matches!(patch, BlackKnight) {
        let catalog = match parent {
            "classic-4944-big-game-hunter-v1" => classic_big_game_hunter()?,
            "tgt-9786-big-game-hunter-v1" => tgt_big_game_hunter()?,
            _ => return Err("unsupported enemy taunt preset parent".into()),
        };
        let duplicate = |id: &CardId| deck.iter().filter(|other| *other == id).count() > 1;
        let choose = |minions_only: bool| {
            deck.iter()
                .enumerate()
                .filter_map(|(i, id)| {
                    catalog
                        .card(id)
                        .filter(|c| {
                            duplicate(id)
                                && (!minions_only || c.kind == game_model::CardKind::Minion)
                        })
                        .map(|c| (i, c.cost))
                })
                .max_by_key(|(_, cost)| *cost)
                .map(|(i, _)| i)
        };
        let index = choose(true)
            .or_else(|| choose(false))
            .ok_or("enemy taunt preset replacement missing")?;
        deck[index] = "EX1_002".into();
        return Ok(());
    }
    if matches!(patch, BigGameHunter) {
        let catalog = match parent {
            "classic-4944-alexstrasza-v1" => classic_alexstrasza()?,
            "tgt-9786-alexstrasza-v1" => tgt_alexstrasza()?,
            _ => return Err("unsupported threshold destroy preset parent".into()),
        };
        let index = deck
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                catalog
                    .card(id)
                    .filter(|c| {
                        c.class == Class::Neutral
                            && c.kind == game_model::CardKind::Minion
                            && c.rarity != Some(game_model::Rarity::Legendary)
                            && !["EX1_019", "EX1_067", "EX1_020"].contains(&c.id.0.as_str())
                    })
                    .map(|c| (i, c.cost))
            })
            .max_by_key(|(_, cost)| *cost)
            .map(|(i, _)| i)
            .or_else(|| {
                deck.iter()
                    .enumerate()
                    .filter_map(|(i, id)| {
                        catalog
                            .card(id)
                            .filter(|c| {
                                c.kind == game_model::CardKind::Minion
                                    && deck.iter().filter(|other| *other == id).count() > 1
                            })
                            .map(|c| (i, c.cost))
                    })
                    .max_by_key(|(_, cost)| *cost)
                    .map(|(i, _)| i)
            })
            .ok_or("threshold preset replacement missing")?;
        deck[index] = "EX1_005".into();
        return Ok(());
    }
    if matches!(patch, Alexstrasza) {
        let catalog = match parent {
            "classic-4944-shield-bodies-v1" => classic_shield_bodies()?,
            "tgt-9786-shield-bodies-v1" => tgt_shield_bodies()?,
            _ => return Err("unsupported hero health preset parent".into()),
        };
        let index = deck
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                catalog
                    .card(id)
                    .filter(|c| {
                        c.class == Class::Neutral
                            && c.kind == game_model::CardKind::Minion
                            && c.rarity != Some(game_model::Rarity::Legendary)
                            && !["EX1_019", "EX1_067"].contains(&c.id.0.as_str())
                    })
                    .map(|c| (i, c.cost))
            })
            .max_by_key(|(_, cost)| *cost)
            .map(|(i, _)| i)
            .ok_or("hero health preset replacement missing")?;
        deck[index] = "EX1_561".into();
        return Ok(());
    }
    if matches!(patch, ShieldBodies) {
        let catalog = match parent {
            "classic-4944-thalnos-v1" => classic_thalnos()?,
            "tgt-9786-thalnos-v1" => tgt_thalnos()?,
            _ => return Err("unsupported shield preset parent".into()),
        };
        for (new, highest) in [("EX1_067", true), ("EX1_020", false)] {
            let candidates = deck.iter().enumerate().filter_map(|(i, id)| {
                catalog
                    .card(id)
                    .filter(|c| {
                        c.class == Class::Neutral
                            && c.kind == game_model::CardKind::Minion
                            && c.rarity != Some(game_model::Rarity::Legendary)
                            && c.id.0 != "EX1_019"
                    })
                    .map(|c| (i, c.cost))
            });
            let index = if highest {
                candidates.max_by_key(|(_, cost)| *cost)
            } else {
                candidates.min_by_key(|(_, cost)| *cost)
            }
            .map(|(i, _)| i)
            .ok_or("shield preset replacement missing")?;
            deck[index] = new.into();
        }
        return Ok(());
    }
    let fixed = match patch {
        RagingWorgen => Some(("EX1_005", "EX1_412")),
        Gorehowl => Some(("CS2_112", "EX1_411")),
        Brawl => Some(("EX1_400", "EX1_407")),
        Rampage => Some(("EX1_408", "CS2_104")),
        _ => None,
    };
    if let Some((old, new)) = fixed {
        let index = deck
            .iter()
            .position(|id| id.0 == old)
            .ok_or("preset replacement missing")?;
        deck[index] = new.into();
        return Ok(());
    }
    let catalog = preset_catalog(parent)?;
    let neutral = |id: &CardId| {
        catalog
            .card(id)
            .filter(|c| c.class == Class::Neutral && c.kind == game_model::CardKind::Minion)
    };
    let highest = || {
        deck.iter()
            .enumerate()
            .filter_map(|(i, id)| neutral(id).map(|c| (i, c.cost)))
            .max_by_key(|(_, cost)| *cost)
            .map(|(i, _)| i)
    };
    let index = match patch {
        Thalnos => deck
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                neutral(id)
                    .filter(|c| c.spell_damage > 0)
                    .map(|c| (i, c.cost))
            })
            .min_by_key(|(_, cost)| *cost)
            .map(|(i, _)| i)
            .or_else(highest),
        ShatteredSun => highest(),
        _ => deck
            .iter()
            .position(|id| neutral(id).is_some_and(|c| c.cost <= 4)),
    }
    .ok_or("neutral preset replacement missing")?;
    let new = match patch {
        Thalnos => "EX1_012",
        ShatteredSun => "EX1_019",
        Charge => "CS2_103",
        ConeOfCold => "EX1_275",
        ArcaneMissiles => "EX1_277",
        _ => unreachable!(),
    };
    deck[index] = new.into();
    Ok(())
}
fn fixed_deck_for_published_profiles(
    release_id: &str,
    class: Class,
) -> Result<Vec<CardId>, String> {
    match release_id {
        "classic-4944-ice-lance-v1" | "tgt-9786-ice-lance-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-enrage-v1" | "tgt-9786-enrage-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-rage-buff-v1" | "tgt-9786-rage-buff-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-slam-v1" | "tgt-9786-slam-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-conditional-damage-v1" | "tgt-9786-conditional-damage-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-damage-triggers-v1" | "tgt-9786-damage-triggers-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-battle-rage-v1" | "tgt-9786-battle-rage-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-cleave-v1" | "tgt-9786-cleave-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-finishers-v1" | "tgt-9786-finishers-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-water-elemental-v1" | "tgt-9786-water-elemental-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-cost-aura-v1" | "tgt-9786-cost-aura-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-spell-trigger-v1" | "tgt-9786-spell-trigger-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-class-spells-v1" | "tgt-9786-class-spells-v1" => {
            published_class_spells_and_triggers(release_id, class)
        }
        "classic-4944-equip-v1" | "tgt-9786-equip-v1" => {
            published_summons_and_control(release_id, class)
        }
        "classic-4944-class-minion-v2" => published_summons_and_control(release_id, class),
        "tgt-9786-class-minion-v2" => published_summons_and_control(release_id, class),
        "classic-4944-class-minion-v1" | "tgt-9786-class-minion-v1" => {
            published_summons_and_control(release_id, class)
        }
        "classic-4944-summon-v1" => published_summons_and_control(release_id, class),
        "classic-4944-summon-v2" => published_summons_and_control(release_id, class),
        "tgt-9786-summon-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-summon-v2" => published_summons_and_control(release_id, class),
        "tgt-9786-deathrattle-aoe-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-weapon-deathrattle-v1" => published_summons_and_control(release_id, class),
        "classic-4944-polymorph-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-polymorph-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-random-summon-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-random-summon2-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-deathrattle-drawback-v1" => published_summons_and_control(release_id, class),
        "classic-4944-control-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-control-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-deathrattle-pair-v1" => published_summons_and_control(release_id, class),
        "tgt-9786-resurrect-v1" => published_summons_and_control(release_id, class),
        "classic-4944-deathrattle-v1" => published_early_expansions(release_id, class),
        "tgt-9786-deathrattle-v1" => published_early_expansions(release_id, class),
        "classic-4944-weapon-draw-v1" => published_early_expansions(release_id, class),
        "tgt-9786-weapon-draw-v1" => published_early_expansions(release_id, class),
        "classic-4944-weapon-break-v1" | "tgt-9786-weapon-break-v1" => {
            published_early_expansions(release_id, class)
        }
        "classic-4944-legendary-v1" => published_early_expansions(release_id, class),
        "tgt-9786-legendary-v1" => published_early_expansions(release_id, class),
        "classic-4944-poisonous-v1" | "tgt-9786-poisonous-v1" => {
            published_early_expansions(release_id, class)
        }
        "classic-4944-battlecry-v1" => published_early_expansions(release_id, class),
        "tgt-9786-battlecry-v1" => published_early_expansions(release_id, class),
        "tgt-9786-expanded-v1" => published_early_expansions(release_id, class),
        "brm-8416-slice-v1" => published_early_expansions(release_id, class),
        "naxx-6284-slice-v1" => published_early_expansions(release_id, class),
        "gvg-7234-slice-v1" | "gvg-7234-slice-v2" => published_early_expansions(release_id, class),
        "tgt-9786-slice-v1" => published_early_expansions(release_id, class),
        "classic-4944-random-destroy-v1" => published_classic_base(release_id, class),
        "classic-4944-spell-damage-v1" => published_classic_base(release_id, class),
        "classic-4944-stealth-v1" => published_classic_base(release_id, class),
        "classic-4944-windfury-v1" => published_classic_base(release_id, class),
        "classic-4944-silence-v1" => published_classic_base(release_id, class),
        "classic-4944-freeze-v1" => published_classic_base(release_id, class),
        "classic-4944-shield-v1" => published_classic_base(release_id, class),
        "classic-4944-batch-v1" => published_classic_base(release_id, class),
        "classic-4944-slice-v1" => published_classic_base(release_id, class),
        "classic-4944-expanded-v1" | "classic-4944-expanded-v2" => {
            published_classic_base(release_id, class)
        }
        _ => Err("Unknown release".into()),
    }
}

// Separate the historical builders to bound debug stack frames; card choices stay unchanged.
fn published_class_spells_and_triggers(
    release_id: &str,
    class: Class,
) -> Result<Vec<CardId>, String> {
    match release_id {
        "classic-4944-ice-lance-v1" | "tgt-9786-ice-lance-v1" => {
            let (base, catalog) = if release_id.starts_with("classic-") {
                ("classic-4944-enrage-v1", classic_enrage()?)
            } else {
                ("tgt-9786-enrage-v1", tgt_enrage()?)
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Mage {
                let index = deck
                    .iter()
                    .position(|id| {
                        catalog.card(id).is_some_and(|c| {
                            c.class == Class::Neutral && c.kind == game_model::CardKind::Minion
                        })
                    })
                    .unwrap();
                deck[index] = "CS2_031".into();
            }
            Ok(deck)
        }

        "classic-4944-enrage-v1" | "tgt-9786-enrage-v1" => {
            let (base, catalog) = if release_id.starts_with("classic-") {
                ("classic-4944-rage-buff-v1", classic_rage_buff()?)
            } else {
                ("tgt-9786-rage-buff-v1", tgt_rage_buff()?)
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                for new in ["EX1_414", "EX1_393"] {
                    let index = deck
                        .iter()
                        .position(|id| {
                            catalog.card(id).is_some_and(|c| {
                                c.kind == game_model::CardKind::Minion && c.class == Class::Neutral
                            })
                        })
                        .ok_or("missing enrage replacement")?;
                    deck[index] = new.into();
                }
            }
            Ok(deck)
        }
        "classic-4944-rage-buff-v1" | "tgt-9786-rage-buff-v1" => {
            let (base, catalog) = if release_id.starts_with("classic-") {
                ("classic-4944-slam-v1", classic_slam()?)
            } else {
                ("tgt-9786-slam-v1", tgt_slam()?)
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                for new in ["EX1_607", "EX1_603"] {
                    let index = deck
                        .iter()
                        .position(|id| {
                            catalog.card(id).is_some_and(|c| {
                                c.kind == game_model::CardKind::Minion
                                    && c.class == Class::Neutral
                                    && c.cost <= 4
                            })
                        })
                        .ok_or("missing rage buff replacement")?;
                    deck[index] = new.into();
                }
            }
            Ok(deck)
        }
        "classic-4944-slam-v1" | "tgt-9786-slam-v1" => {
            let (base, catalog) = if release_id.starts_with("classic-") {
                (
                    "classic-4944-conditional-damage-v1",
                    classic_conditional_damage()?,
                )
            } else {
                ("tgt-9786-conditional-damage-v1", tgt_conditional_damage()?)
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                let index = deck
                    .iter()
                    .position(|id| {
                        catalog.card(id).is_some_and(|c| {
                            c.kind == game_model::CardKind::Minion
                                && c.class == Class::Neutral
                                && c.cost <= 4
                        })
                    })
                    .ok_or("missing Slam replacement")?;
                deck[index] = "EX1_391".into();
            }
            Ok(deck)
        }
        "classic-4944-conditional-damage-v1" | "tgt-9786-conditional-damage-v1" => {
            let (base, catalog) = if release_id.starts_with("classic-") {
                (
                    "classic-4944-damage-triggers-v1",
                    classic_damage_triggers()?,
                )
            } else {
                ("tgt-9786-damage-triggers-v1", tgt_damage_triggers()?)
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                for new in ["EX1_410", "EX1_408"] {
                    let index = deck
                        .iter()
                        .position(|id| {
                            catalog.card(id).is_some_and(|c| {
                                c.kind == game_model::CardKind::Minion
                                    && c.class == Class::Neutral
                                    && c.cost <= 4
                            })
                        })
                        .ok_or("missing conditional damage replacement")?;
                    deck[index] = new.into();
                }
            }
            Ok(deck)
        }
        "classic-4944-damage-triggers-v1" | "tgt-9786-damage-triggers-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-battle-rage-v1"
            } else {
                "tgt-9786-battle-rage-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                let catalog = if release_id.starts_with("classic-") {
                    classic_battle_rage()?
                } else {
                    tgt_battle_rage()?
                };
                for new in ["EX1_402", "EX1_604"] {
                    let index = deck
                        .iter()
                        .position(|id| {
                            catalog.card(id).is_some_and(|c| {
                                c.kind == game_model::CardKind::Minion
                                    && c.class == Class::Neutral
                                    && c.cost <= 4
                            })
                        })
                        .ok_or("missing damage trigger replacement")?;
                    deck[index] = new.into();
                }
            }
            Ok(deck)
        }
        "classic-4944-battle-rage-v1" | "tgt-9786-battle-rage-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-cleave-v1"
            } else {
                "tgt-9786-cleave-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                let index = deck
                    .iter()
                    .position(|id| id.0 == "EX1_020")
                    .ok_or("missing battle rage replacement")?;
                deck[index] = "EX1_392".into();
            }
            Ok(deck)
        }
        "classic-4944-cleave-v1" | "tgt-9786-cleave-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-finishers-v1"
            } else {
                "tgt-9786-finishers-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                let index = deck
                    .iter()
                    .position(|id| id.0 == "EX1_400")
                    .ok_or("missing cleave replacement")?;
                deck[index] = "CS2_114".into();
            }
            Ok(deck)
        }
        "classic-4944-finishers-v1" | "tgt-9786-finishers-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-water-elemental-v1"
            } else {
                "tgt-9786-water-elemental-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            let (old, new) = match class {
                Class::Mage => ("CS2_032", "EX1_279"),
                Class::Warrior => ("EX1_563", "CS2_112"),
                _ => return Err("unsupported preset class".into()),
            };
            let index = deck
                .iter()
                .position(|id| id.0 == old)
                .ok_or("missing finisher preset replacement")?;
            deck[index] = new.into();
            Ok(deck)
        }
        "classic-4944-water-elemental-v1" | "tgt-9786-water-elemental-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-cost-aura-v1"
            } else {
                "tgt-9786-cost-aura-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Mage {
                let catalog = if release_id.starts_with("classic-") {
                    classic_cost_aura()?
                } else {
                    tgt_cost_aura()?
                };
                let index = deck
                    .iter()
                    .position(|id| {
                        catalog.card(id).is_some_and(|c| {
                            c.kind == game_model::CardKind::Minion
                                && c.class == Class::Neutral
                                && c.cost >= 4
                        })
                    })
                    .ok_or("missing water-elemental preset replacement")?;
                deck[index] = "CS2_033".into();
            }
            Ok(deck)
        }
        "classic-4944-cost-aura-v1" | "tgt-9786-cost-aura-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-spell-trigger-v1"
            } else {
                "tgt-9786-spell-trigger-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Mage {
                for removed in ["EX1_558", "EX1_016"] {
                    let index = deck
                        .iter()
                        .position(|id| id.0 == removed)
                        .ok_or("missing cost-aura preset replacement")?;
                    deck[index] = "EX1_608".into();
                }
            }
            Ok(deck)
        }
        "classic-4944-spell-trigger-v1" | "tgt-9786-spell-trigger-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-class-spells-v1"
            } else {
                "tgt-9786-class-spells-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Mage {
                for removed in ["EX1_563", "EX1_110"] {
                    let index = deck
                        .iter()
                        .position(|id| id.0 == removed)
                        .ok_or("missing spell-trigger preset replacement")?;
                    deck[index] = "NEW1_012".into();
                }
            }
            Ok(deck)
        }
        "classic-4944-class-spells-v1" | "tgt-9786-class-spells-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-equip-v1"
            } else {
                "tgt-9786-equip-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            let card = match class {
                Class::Mage => "CS2_027",
                Class::Warrior => "CS2_108",
                _ => return Err("unsupported preset class".into()),
            };
            deck[0] = card.into();
            deck[1] = card.into();
            Ok(deck)
        }
        _ => Err("Unknown release".into()),
    }
}

// Separate the historical builders to bound debug stack frames; card choices stay unchanged.
fn published_summons_and_control(release_id: &str, class: Class) -> Result<Vec<CardId>, String> {
    match release_id {
        "classic-4944-equip-v1" | "tgt-9786-equip-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-class-minion-v2"
            } else {
                "tgt-9786-class-minion-v2"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                for card in &mut deck {
                    if card.0 == "NEW1_011" {
                        *card = "EX1_398".into();
                    }
                }
            }
            Ok(deck)
        }
        "classic-4944-class-minion-v2" => {
            fixed_deck_for_published_profiles("classic-4944-class-minion-v1", class)
        }
        "tgt-9786-class-minion-v2" => {
            fixed_deck_for_published_profiles("tgt-9786-class-minion-v1", class)
        }
        "classic-4944-class-minion-v1" | "tgt-9786-class-minion-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-control-v1"
            } else {
                "tgt-9786-resurrect-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            if class == Class::Warrior {
                for card in &mut deck {
                    if card.0 == "CS2_120" {
                        *card = "NEW1_011".into();
                    }
                }
            }
            Ok(deck)
        }
        "classic-4944-summon-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-deathrattle-v1", class)?;
            deck.retain(|c| c.0 != "CS2_169");
            deck.extend([CardId::from("EX1_556"), CardId::from("EX1_556")]);
            Ok(deck)
        }
        "classic-4944-summon-v2" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-summon-v1", class)?;
            let index = deck
                .iter()
                .position(|c| c.0 == "CS2_197")
                .expect("fixed replacement");
            deck[index] = "EX1_110".into();
            Ok(deck)
        }
        "tgt-9786-summon-v1" => {
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-deathrattle-v1", class)?;
            deck.retain(|c| !["EX1_066", "CS2_203", "BRM_025"].contains(&c.0.as_str()));
            deck.extend(
                [
                    "EX1_556", "EX1_556", "FP1_002", "FP1_002", "FP1_012", "FP1_012",
                ]
                .into_iter()
                .map(CardId::from),
            );
            Ok(deck)
        }
        "tgt-9786-summon-v2" => {
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-summon-v1", class)?;
            deck.retain(|c| c.0 != "GVG_091");
            let index = deck
                .iter()
                .position(|c| c.0 == "EX1_556")
                .expect("fixed replacement");
            deck[index] = "EX1_110".into();
            deck.extend([CardId::from("FP1_007"), CardId::from("FP1_007")]);
            Ok(deck)
        }
        "tgt-9786-deathrattle-aoe-v1" => {
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-summon-v2", class)?;
            deck.retain(|c| !["EX1_029", "EX1_096"].contains(&c.0.as_str()));
            deck.extend(
                ["FP1_024", "FP1_024", "GVG_076", "GVG_076"]
                    .into_iter()
                    .map(CardId::from),
            );
            Ok(deck)
        }
        "tgt-9786-weapon-deathrattle-v1" => {
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-deathrattle-aoe-v1", class)?;
            deck.retain(|c| c.0 != "GVG_076");
            match class {
                Class::Warrior => deck.extend([CardId::from("FP1_021"), CardId::from("FP1_021")]),
                Class::Mage => deck.extend([CardId::from("EX1_029"), CardId::from("EX1_029")]),
                _ => return Err("this preset only supports Mage and Warrior".into()),
            }
            Ok(deck)
        }
        "classic-4944-polymorph-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-summon-v2", class)?;
            match class {
                // Polymorph is a Mage card; the Warrior keeps a plain taunt body.
                Class::Mage => deck.extend([CardId::from("CS2_022"), CardId::from("CS2_022")]),
                Class::Warrior => deck.extend([CardId::from("CS2_231"), CardId::from("CS2_231")]),
                _ => return Err("this preset only supports Mage and Warrior".into()),
            }
            deck.retain(|c| c.0 != "EX1_096");
            Ok(deck)
        }
        "tgt-9786-polymorph-v1" => {
            let mut deck =
                fixed_deck_for_published_profiles("tgt-9786-weapon-deathrattle-v1", class)?;
            // The egg leaves the recommended list so the Mage can carry its two
            // Polymorphs and the Warrior the leper gnomes the sweep batch dropped.
            deck.retain(|c| c.0 != "FP1_007");
            match class {
                Class::Mage => deck.extend([CardId::from("CS2_022"), CardId::from("CS2_022")]),
                Class::Warrior => deck.extend([CardId::from("EX1_029"), CardId::from("EX1_029")]),
                _ => return Err("this preset only supports Mage and Warrior".into()),
            }
            Ok(deck)
        }
        "tgt-9786-random-summon-v1" => {
            // The shredder is neutral, so both classes trade in the creepers.
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-polymorph-v1", class)?;
            deck.retain(|c| c.0 != "FP1_002");
            deck.extend([CardId::from("GVG_096"), CardId::from("GVG_096")]);
            Ok(deck)
        }
        "tgt-9786-random-summon2-v1" => {
            // Sky golems are a two-of and Sneed's is the deck's only legendary.
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-random-summon-v1", class)?;
            deck.retain(|c| c.0 != "EX1_029");
            let index = deck
                .iter()
                .position(|c| c.0 == "FP1_024")
                .expect("fixed replacement");
            deck.remove(index);
            deck.extend(
                ["GVG_105", "GVG_105", "GVG_114"]
                    .into_iter()
                    .map(CardId::from),
            );
            Ok(deck)
        }
        "tgt-9786-deathrattle-drawback-v1" => {
            // Both sky golems and one golem neighbour leave for the drawback bodies.
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-random-summon2-v1", class)?;
            deck.retain(|c| c.0 != "GVG_105");
            for id in ["EX1_556", "FP1_024"] {
                let index = deck
                    .iter()
                    .position(|c| c.0 == id)
                    .expect("fixed replacement");
                deck.remove(index);
            }
            deck.extend(
                ["FP1_001", "FP1_009", "FP1_029", "EX1_097"]
                    .into_iter()
                    .map(CardId::from),
            );
            Ok(deck)
        }
        "classic-4944-control-v1" => {
            // Sylvanas is the deck's only legendary, so one body leaves; the
            // golem gives up a copy because both classes carry it.
            let mut deck = fixed_deck_for_published_profiles("classic-4944-polymorph-v1", class)?;
            let index = deck
                .iter()
                .position(|c| c.0 == "EX1_556")
                .expect("fixed replacement");
            deck.remove(index);
            deck.extend([CardId::from("EX1_016")]);
            Ok(deck)
        }
        "tgt-9786-control-v1" => {
            let mut deck =
                fixed_deck_for_published_profiles("tgt-9786-deathrattle-drawback-v1", class)?;
            let index = deck
                .iter()
                .position(|c| c.0 == "FP1_012")
                .expect("fixed replacement");
            deck.remove(index);
            deck.extend([CardId::from("EX1_016")]);
            Ok(deck)
        }
        "tgt-9786-deathrattle-pair-v1" => {
            // Both shredders leave so the pair can bring two legendaries.
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-control-v1", class)?;
            deck.retain(|c| c.0 != "GVG_096");
            deck.extend([CardId::from("FP1_014"), CardId::from("FP1_015")]);
            Ok(deck)
        }
        "tgt-9786-resurrect-v1" => {
            // The shredder leaves so the revive trigger can join the pair.
            let mut deck =
                fixed_deck_for_published_profiles("tgt-9786-deathrattle-pair-v1", class)?;
            let index = deck
                .iter()
                .position(|c| c.0 == "GVG_114")
                .expect("fixed replacement");
            deck.remove(index);
            deck.extend([CardId::from("FP1_013")]);
            Ok(deck)
        }
        _ => Err("Unknown release".into()),
    }
}

// Separate the historical builders to bound debug stack frames; card choices stay unchanged.
fn published_early_expansions(release_id: &str, class: Class) -> Result<Vec<CardId>, String> {
    match release_id {
        "classic-4944-deathrattle-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-weapon-draw-v1", class)?;
            deck.retain(|c| !["EX1_170", "CS2_161"].contains(&c.0.as_str()));
            deck.extend(
                ["EX1_029", "EX1_029", "EX1_096", "EX1_096"]
                    .into_iter()
                    .map(CardId::from),
            );
            Ok(deck)
        }
        "tgt-9786-deathrattle-v1" => {
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-weapon-draw-v1", class)?;
            deck.retain(|c| !["AT_095", "AT_087"].contains(&c.0.as_str()));
            deck.extend(
                ["EX1_029", "EX1_029", "EX1_096", "EX1_096"]
                    .into_iter()
                    .map(CardId::from),
            );
            Ok(deck)
        }
        "classic-4944-weapon-draw-v1" => {
            let mut deck =
                fixed_deck_for_published_profiles("classic-4944-weapon-break-v1", class)?;
            let index = deck
                .iter()
                .position(|c| c.0 == "EX1_283")
                .expect("fixed replacement");
            deck[index] = "EX1_558".into();
            Ok(deck)
        }
        "tgt-9786-weapon-draw-v1" => {
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-weapon-break-v1", class)?;
            deck.retain(|c| c.0 != "EX1_170");
            deck.extend([CardId::from("EX1_170"), CardId::from("EX1_558")]);
            Ok(deck)
        }
        "classic-4944-weapon-break-v1" | "tgt-9786-weapon-break-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-legendary-v1"
            } else {
                "tgt-9786-legendary-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            deck.retain(|id| id.0 != "NEW1_041");
            deck.extend([CardId::from("EX1_066"), CardId::from("EX1_066")]);
            Ok(deck)
        }
        "classic-4944-legendary-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-poisonous-v1", class)?;
            let index = deck
                .iter()
                .position(|c| c.0 == "EX1_283")
                .expect("fixed replacement");
            deck[index] = "EX1_563".into();
            Ok(deck)
        }
        "tgt-9786-legendary-v1" => {
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-poisonous-v1", class)?;
            deck.retain(|c| c.0 != "EX1_283");
            deck.extend([CardId::from("EX1_563"), CardId::from("FP1_010")]);
            Ok(deck)
        }
        "classic-4944-poisonous-v1" | "tgt-9786-poisonous-v1" => {
            let base = if release_id.starts_with("classic-") {
                "classic-4944-battlecry-v1"
            } else {
                "tgt-9786-battlecry-v1"
            };
            let mut deck = fixed_deck_for_published_profiles(base, class)?;
            deck.retain(|id| id.0 != "EX1_593");
            deck.extend([CardId::from("EX1_170"), CardId::from("EX1_170")]);
            Ok(deck)
        }
        "classic-4944-battlecry-v1" => {
            let mut deck =
                fixed_deck_for_published_profiles("classic-4944-random-destroy-v1", class)?;
            deck.retain(|id| !["EX1_010", "EX1_017"].contains(&id.0.as_str()));
            deck.extend(
                ["EX1_593", "EX1_283"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "tgt-9786-battlecry-v1" => {
            let mut deck = fixed_deck_for_published_profiles("tgt-9786-expanded-v1", class)?;
            deck.retain(|id| !["AT_102", "AT_114"].contains(&id.0.as_str()));
            deck.extend(
                ["EX1_593", "EX1_283"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "tgt-9786-expanded-v1" => {
            let mut deck = fixed_deck_for_published_profiles("brm-8416-slice-v1", class)?;
            deck.retain(|id| {
                !["GVG_044", "GVG_070", "GVG_071", "GVG_081", "FP1_008"].contains(&id.0.as_str())
            });
            deck.extend(
                ["AT_087", "AT_095", "AT_102", "AT_114", "GVG_091"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "brm-8416-slice-v1" => {
            let mut deck = fixed_deck_for_published_profiles("naxx-6284-slice-v1", class)?;
            deck.retain(|id| {
                !["CS2_142", "CS2_197", "EX1_010", "EX1_017", "NEW1_023"].contains(&id.0.as_str())
            });
            deck.extend(
                ["GVG_044", "GVG_070", "GVG_071", "GVG_081", "BRM_025"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            if class == Class::Mage {
                deck.retain(|id| id.0 != "CS2_025");
                deck.extend([CardId::from("BRM_003"), CardId::from("BRM_003")]);
            }
            Ok(deck)
        }
        "naxx-6284-slice-v1" => {
            let mut deck =
                fixed_deck_for_published_profiles("classic-4944-random-destroy-v1", class)?;
            deck.retain(|id| !["CS2_169", "CS2_161"].contains(&id.0.as_str()));
            deck.extend(
                ["NEW1_023", "FP1_008"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "gvg-7234-slice-v2" => {
            let mut deck = fixed_deck_for_published_profiles("gvg-7234-slice-v1", class)?;
            let replaced = deck.iter().filter(|card| card.0 == "GVG_071").count();
            if replaced != 2 {
                return Err(format!("Expected two GVG_071 in GvG v1 {class:?} preset"));
            }
            deck.retain(|card| card.0 != "GVG_071");
            deck.extend([CardId::from("GVG_096"), CardId::from("GVG_096")]);
            Ok(deck)
        }
        "gvg-7234-slice-v1" => {
            let mut deck =
                fixed_deck_for_published_profiles("classic-4944-random-destroy-v1", class)?;
            deck.retain(|id| {
                !["EX1_010", "CS2_169", "EX1_017", "CS2_161"].contains(&id.0.as_str())
            });
            deck.extend(
                ["GVG_044", "GVG_070", "GVG_071", "GVG_081"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "tgt-9786-slice-v1" => {
            let mut deck =
                fixed_deck_for_published_profiles("classic-4944-random-destroy-v1", class)?;
            deck.retain(|id| {
                !["EX1_010", "CS2_169", "EX1_017", "CS2_161"].contains(&id.0.as_str())
            });
            deck.extend(
                ["AT_087", "AT_095", "AT_102", "AT_114"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        _ => Err("Unknown release".into()),
    }
}

// Separate the historical builders to bound debug stack frames; card choices stay unchanged.
fn published_classic_base(release_id: &str, class: Class) -> Result<Vec<CardId>, String> {
    match release_id {
        "classic-4944-random-destroy-v1" => {
            let mut deck =
                fixed_deck_for_published_profiles("classic-4944-spell-damage-v1", class)?;
            deck.retain(|id| id.0 != "EX1_284");
            deck.extend([CardId::from("NEW1_041"), CardId::from("NEW1_041")]);
            Ok(deck)
        }
        "classic-4944-spell-damage-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-stealth-v1", class)?;
            deck.retain(|id| !["EX1_032", "EX1_021", "EX1_028"].contains(&id.0.as_str()));
            deck.extend(
                ["CS2_142", "CS2_197", "EX1_284"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "classic-4944-stealth-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-windfury-v1", class)?;
            deck.retain(|id| {
                !["EX1_008", "CS2_182", "EX1_048", "EX1_033"].contains(&id.0.as_str())
            });
            deck.extend(
                ["EX1_010", "EX1_017", "EX1_028", "CS2_161"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "classic-4944-windfury-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-silence-v1", class)?;
            deck.retain(|id| !["CS2_117", "CS2_213", "CS1_069"].contains(&id.0.as_str()));
            deck.extend(
                ["CS2_169", "EX1_021", "EX1_033"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "classic-4944-silence-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-freeze-v1", class)?;
            deck.retain(|id| !["CS2_179", "CS2_150"].contains(&id.0.as_str()));
            deck.extend(
                ["CS2_203", "EX1_048"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "classic-4944-freeze-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-shield-v1", class)?;
            if class == Class::Mage {
                deck.retain(|id| !["CS2_120", "EX1_020", "EX1_015"].contains(&id.0.as_str()));
                deck.extend(
                    ["CS2_024", "CS2_026", "CS2_028"]
                        .into_iter()
                        .flat_map(|id| [CardId::from(id), CardId::from(id)]),
                );
            }
            Ok(deck)
        }
        "classic-4944-shield-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-batch-v1", class)?;
            deck.retain(|id| !["CS2_172", "CS2_131", "EX1_583"].contains(&id.0.as_str()));
            deck.extend(
                ["EX1_008", "EX1_020", "EX1_032"]
                    .into_iter()
                    .flat_map(|id| [CardId::from(id), CardId::from(id)]),
            );
            Ok(deck)
        }
        "classic-4944-batch-v1" => {
            let mut deck = fixed_deck_for_published_profiles("classic-4944-expanded-v2", class)?;
            deck.retain(|id| id.0 != "CS1_042" && (class != Class::Mage || id.0 != "CS2_173"));
            let added: &[&str] = if class == Class::Mage {
                &["CS2_025", "CS2_032"]
            } else {
                &["EX1_400"]
            };
            deck.extend(
                added
                    .iter()
                    .flat_map(|id| [CardId::from(*id), CardId::from(*id)]),
            );
            Ok(deck)
        }
        "classic-4944-slice-v1" => fixed_deck(class),
        "classic-4944-expanded-v1" | "classic-4944-expanded-v2" => {
            let neutral = if release_id == "classic-4944-expanded-v2" {
                [
                    "CS2_173", "CS1_042", "CS2_172", "CS2_120", "EX1_015", "CS2_117", "CS2_131",
                    "CS2_179", "CS2_182", "CS2_150", "CS2_213", "CS1_069", "EX1_583",
                ]
            } else {
                [
                    "CS2_231", "CS1_042", "CS2_172", "CS2_120", "EX1_015", "CS2_125", "CS2_131",
                    "CS2_179", "CS2_182", "CS2_147", "CS2_213", "CS2_187", "CS2_186",
                ]
            };
            let extra = match class {
                Class::Mage => ["CS2_029", "CS2_023"],
                Class::Warrior => ["CS2_106", "EX1_606"],
                _ => ["CS2_131", "CS2_150"],
            };
            Ok(neutral
                .into_iter()
                .chain(extra)
                .flat_map(|id| [CardId::from(id), CardId::from(id)])
                .collect())
        }
        _ => Err("Unknown release".into()),
    }
}

/// Nine-class framework deck. Mage gets the new secret shell; everyone else
/// starts from the neutral teaching deck plus the basic Warrior pair.
fn classes_deck(class: Class) -> Result<Vec<CardId>, String> {
    if class == Class::Mage {
        return Ok([
            "CS2_029", "CS2_024", "EX1_277", "CS2_033", "NEW1_012", "EX1_612", "EX1_287",
            "EX1_294", "EX1_289", "EX1_295", "EX1_594", "EX1_274", "tt_010", "CS2_022", "CS2_032",
        ]
        .into_iter()
        .flat_map(|id| [CardId::from(id), CardId::from(id)])
        .collect());
    }
    fixed_deck(class)
}

/// v68 recommends the four new Classic neutrals: two deck slots per class are
/// traded for one copy each of Pyromancer, Teacher, Addict and Ragnaros.
fn classes_deck_v3(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["CS2_033", "EX1_274"]
    } else {
        &["CS2_231", "CS2_200"]
    };
    for id in replaced {
        let before = deck.len();
        deck.retain(|card| card.0 != *id);
        if before - deck.len() != 2 {
            return Err(format!("Expected two {id} in v68 {class:?} preset"));
        }
    }
    deck.extend(
        ["NEW1_020", "NEW1_026", "EX1_055", "EX1_298"]
            .into_iter()
            .map(CardId::from),
    );
    Ok(deck)
}

/// v69 seats each new start-of-turn minion in the recommended nine-class deck
/// while the immutable v68 preset remains unchanged.
fn classes_deck_v4(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v3(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["CS2_029", "CS2_024", "EX1_277"]
    } else {
        &["CS2_168", "CS2_171", "CS2_172"]
    };
    for id in replaced {
        let at = deck
            .iter()
            .position(|card| card.0 == *id)
            .ok_or_else(|| format!("Missing {id} in v69 {class:?} preset"))?;
        deck.remove(at);
    }
    deck.extend(["EX1_102", "EX1_557", "NEW1_021"].map(CardId::from));
    Ok(deck)
}

/// v70 trades two original slots for the cost auras; old decks are immutable.
fn classes_deck_v5(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v4(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["EX1_612", "CS2_032"]
    } else {
        &["CS2_120", "CS2_125"]
    };
    for id in replaced {
        let at = deck
            .iter()
            .position(|card| card.0 == *id)
            .ok_or_else(|| format!("Missing {id} in v70 {class:?} preset"))?;
        deck.remove(at);
    }
    deck.extend(["EX1_616", "CS2_227"].map(CardId::from));
    Ok(deck)
}

/// v71 includes an existing Divine Shield body so the Blood Knight battlecry
/// can actually be exercised by the recommended nine-class games.
fn classes_deck_v6(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v5(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["CS2_029", "CS2_022"]
    } else {
        &["CS2_168", "CS2_171"]
    };
    for id in replaced {
        let at = deck
            .iter()
            .position(|card| card.0 == *id)
            .ok_or_else(|| format!("Missing {id} in v71 {class:?} preset"))?;
        deck.remove(at);
    }
    deck.extend(["EX1_590", "EX1_023"].map(CardId::from));
    Ok(deck)
}

/// v72 brings both new triggers into each nine-class preset without changing v71.
/// Mage's preset is spell-only and never held the neutral teaching deck, so its
/// two slots must come from cards that preset actually contains.
fn classes_deck_v7(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v6(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["EX1_289", "EX1_594"]
    } else {
        &["CS2_172", "CS2_182"]
    };
    for old in replaced {
        let index = deck
            .iter()
            .position(|card| card.0 == *old)
            .ok_or_else(|| format!("Missing {old} in v72 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(["EX1_001", "EX1_080"].map(CardId::from));
    Ok(deck)
}

/// v26 seats both Choose One Druid spells, leaving v25 presets unchanged.
fn classes_deck_v26(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v25(class)?;
    if class != Class::Druid {
        return Ok(deck);
    }
    // The Druid preset repeats no card, so two neutral teaching bodies make room.
    for old in ["EX1_006", "EX1_014"] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v26 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(["EX1_154", "EX1_164"].into_iter().map(CardId::from));
    Ok(deck)
}

/// v27 seats the two Choose One Druid cards, leaving v26 presets unchanged.
fn classes_deck_v27(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v26(class)?;
    if class != Class::Druid {
        return Ok(deck);
    }
    for old in ["EX1_023", "EX1_100"] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v27 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(["NEW1_007", "EX1_166"].into_iter().map(CardId::from));
    Ok(deck)
}

/// v28 seats the three new Druid choices, without changing the frozen v27 preset.
fn classes_deck_v28(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v27(class)?;
    if class == Class::Druid {
        for old in ["NEW1_020", "NEW1_026", "EX1_055"] {
            let index = deck
                .iter()
                .position(|card| card.0 == old)
                .ok_or_else(|| format!("Missing {old} in v28 Druid preset"))?;
            deck.remove(index);
        }
        deck.extend(
            ["EX1_160", "EX1_155", "NEW1_008"]
                .into_iter()
                .map(CardId::from),
        );
    }
    Ok(deck)
}

/// v29 seats the two new collectible Druid bodies only.
fn classes_deck_v29(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v28(class)?;
    if class == Class::Druid {
        for old in ["EX1_590", "EX1_001"] {
            let index = deck
                .iter()
                .position(|card| card.0 == old)
                .ok_or_else(|| format!("Missing {old} in v29 Druid preset"))?;
            deck.remove(index);
        }
        deck.extend(["EX1_165", "EX1_178"].into_iter().map(CardId::from));
    }
    Ok(deck)
}

/// v30 seats both spells; noncollectible treants never enter decks.
fn classes_deck_v30(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v29(class)?;
    if class == Class::Druid {
        for (old, new) in [("EX1_298", "EX1_158"), ("EX1_102", "EX1_571")] {
            let index = deck
                .iter()
                .position(|card| card.0 == old)
                .ok_or_else(|| format!("Missing {old} in v30 Druid preset"))?;
            deck[index] = new.into();
        }
    }
    Ok(deck)
}

/// v31 seats the final collectible Classic Druid card; branch options and tokens are not deck cards.
fn classes_deck_v31(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v30(class)?;
    if class == Class::Druid {
        let index = deck
            .iter()
            .position(|id| id.0 == "EX1_557")
            .ok_or("Missing EX1_557 in v31 Druid preset")?;
        deck[index] = "EX1_573".into();
    }
    Ok(deck)
}

/// v33 adds two Arcane Shots and one King Krush only to the Hunter teaching deck.
fn classes_deck_v33(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v31(class)?;
    if class == Class::Hunter {
        for (old, new) in [
            ("EX1_298", "DS1_185"),
            ("NEW1_026", "DS1_185"),
            ("EX1_055", "EX1_543"),
        ] {
            let index = deck
                .iter()
                .position(|card| card.0 == old)
                .ok_or_else(|| format!("Missing {old} in v33 Hunter preset"))?;
            deck[index] = new.into();
        }
    }
    Ok(deck)
}

/// v34 replaces three Hunter teaching cards with archive-backed spells and Beast.
fn classes_deck_v34(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v33(class)?;
    if class == Class::Hunter {
        for (old, new) in [
            ("NEW1_020", "DS1_183"),
            ("EX1_616", "EX1_617"),
            ("EX1_590", "EX1_534"),
        ] {
            let index = deck
                .iter()
                .position(|card| card.0 == old)
                .ok_or_else(|| format!("Missing {old} in v34 Hunter preset"))?;
            deck[index] = new.into();
        }
    }
    Ok(deck)
}

/// v38 adds three Hunter mechanics without modifying older presets.
fn classes_deck_v38(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v37(class)?;
    if class == Class::Hunter {
        for (index, new) in ["CS2_084", "EX1_549", "DS1_188"].into_iter().enumerate() {
            deck[index + 9] = new.into();
        }
    }
    Ok(deck)
}

/// v47 exposes all 25 Shaman collectibles, without altering older presets.
fn classes_deck_v47(class: Class) -> Result<Vec<CardId>, String> {
    if class != Class::Shaman {
        return classes_deck_v46(class);
    }
    Ok([
        "CS2_037", "CS2_038", "CS2_039", "CS2_041", "CS2_042", "CS2_045", "CS2_046", "CS2_053",
        "EX1_238", "EX1_241", "EX1_243", "EX1_244", "EX1_245", "EX1_246", "EX1_247", "EX1_248",
        "EX1_250", "EX1_251", "EX1_258", "EX1_259", "EX1_565", "EX1_567", "EX1_575", "EX1_587",
        "NEW1_010", "CS2_045", "EX1_245", "EX1_238", "EX1_248", "EX1_258",
    ]
    .into_iter()
    .map(CardId::from)
    .collect())
}

/// v46 exposes every Warlock collectible once, with five low-cost duplicates.
/// Eight other class decks keep their v45 card IDs and ordering unchanged.
fn classes_deck_v46(class: Class) -> Result<Vec<CardId>, String> {
    if class != Class::Warlock {
        return classes_deck_v45(class);
    }
    Ok([
        "CS2_057", "CS2_059", "CS2_061", "CS2_062", "CS2_063", "CS2_064", "CS2_065", "EX1_301",
        "EX1_302", "EX1_303", "EX1_304", "EX1_306", "EX1_308", "EX1_309", "EX1_310", "EX1_312",
        "EX1_313", "EX1_315", "EX1_316", "EX1_317", "EX1_319", "EX1_320", "EX1_323", "EX1_596",
        "NEW1_003", "CS2_065", "EX1_319", "EX1_302", "EX1_308", "CS2_057",
    ]
    .into_iter()
    .map(CardId::from)
    .collect())
}

/// v45 adds a practical Priest teaching deck without changing any older preset.
fn classes_deck_v45(class: Class) -> Result<Vec<CardId>, String> {
    if class != Class::Priest {
        return classes_deck_v44(class);
    }
    Ok([
        "CS1_130", "CS2_004", "CS2_234", "CS2_235", "CS2_236", "EX1_339", "EX1_341", "EX1_335",
        "EX1_591", "CS1_112", "EX1_622", "EX1_623", "EX1_624", "CS1_113", "EX1_091",
    ]
    .into_iter()
    .flat_map(|id| [CardId::from(id), CardId::from(id)])
    .collect())
}

/// v44 seats a full Paladin teaching deck; older class presets stay unchanged.
fn classes_deck_v44(class: Class) -> Result<Vec<CardId>, String> {
    if class != Class::Paladin {
        return classes_deck_v43(class);
    }
    Ok([
        "CS2_087", "CS2_088", "CS2_089", "CS2_091", "CS2_092", "CS2_093", "CS2_094", "CS2_097",
        "EX1_130", "EX1_132", "EX1_136", "EX1_349", "EX1_362", "EX1_382", "EX1_619",
    ]
    .into_iter()
    .flat_map(|id| [CardId::from(id), CardId::from(id)])
    .collect())
}

fn classes_deck_v43(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v42(class)?;
    if class == Class::Hunter {
        deck[19] = "EX1_533".into();
    }
    Ok(deck)
}
fn classes_deck_v42(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v41(class)?;
    if class == Class::Hunter {
        deck[17] = "EX1_544".into();
        deck[18] = "EX1_536".into();
    }
    Ok(deck)
}
fn classes_deck_v41(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v40(class)?;
    if class == Class::Hunter {
        deck[15] = "EX1_554".into();
        deck[16] = "EX1_611".into();
    }
    Ok(deck)
}
fn classes_deck_v40(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v39(class)?;
    if class == Class::Hunter {
        deck[13] = "EX1_609".into();
        deck[14] = "EX1_610".into();
    }
    Ok(deck)
}

/// v39 seats Tracking without modifying the v38 teaching deck.
fn classes_deck_v39(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v38(class)?;
    if class == Class::Hunter {
        deck[12] = "DS1_184".into();
    }
    Ok(deck)
}

/// v37 seats all three new Hunter Beast mechanisms without migrating old decks.
fn classes_deck_v37(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v36(class)?;
    if class == Class::Hunter {
        for (index, new) in ["EX1_531", "CS2_237", "DS1_178"].into_iter().enumerate() {
            deck[index + 6] = new.into();
        }
    }
    Ok(deck)
}

/// v36 only replaces three neutral Hunter teaching slots; old decks stay frozen.
fn classes_deck_v36(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v35(class)?;
    if class == Class::Hunter {
        for (index, new) in ["EX1_539", "DS1_070", "EX1_537"].into_iter().enumerate() {
            deck[index + 3] = new.into();
        }
    }
    Ok(deck)
}

/// v35 keeps old presets immutable and seats three new Hunter cards.
fn classes_deck_v35(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v34(class)?;
    if class == Class::Hunter {
        for (index, new) in ["DS1_175", "NEW1_031", "EX1_538"].into_iter().enumerate() {
            deck[index] = new.into();
        }
    }
    Ok(deck)
}

/// v25 seats Swipe only in Druid decks, leaving v24 presets unchanged.
fn classes_deck_v25(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v24(class)?;
    if class == Class::Druid {
        let index = deck
            .iter()
            .position(|card| card.0 == "CS2_013")
            .ok_or("Missing Wild Growth in v25 Druid preset")?;
        deck[index] = "CS2_012".into();
    }
    Ok(deck)
}

/// v24 seats Savagery only in Druid decks.
fn classes_deck_v24(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v23(class)?;
    if class == Class::Druid {
        let index = deck
            .iter()
            .position(|card| card.0 == "CS2_008")
            .ok_or("Missing Moonfire in v24 Druid preset")?;
        deck[index] = "EX1_578".into();
    }
    Ok(deck)
}

/// v23 seats Starfire and Ironbark Protector only in Druid decks.
fn classes_deck_v23(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v22(class)?;
    if class == Class::Druid {
        for old in ["CS2_005", "CS2_007"] {
            let index = deck
                .iter()
                .position(|card| card.0 == old)
                .ok_or_else(|| format!("Missing {old} in v23 {class:?} preset"))?;
            deck.remove(index);
        }
        deck.extend(["CS2_232", "EX1_173"].map(CardId::from));
    }
    Ok(deck)
}

/// v87 adds Nozdormu; the nine preset deck lists are unchanged from v86.
fn classes_deck_v22(class: Class) -> Result<Vec<CardId>, String> {
    classes_deck_v21(class)
}

/// v86 seats Bite and Savage Roar, again only for Druid.
fn classes_deck_v21(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v20(class)?;
    if class != Class::Druid {
        return Ok(deck);
    }
    for old in ["CS2_131", "NEW1_021"] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v86 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(["EX1_570", "CS2_011"].into_iter().map(CardId::from));
    Ok(deck)
}

/// v85 seats the three new Druid spells, again only for Druid. Every other
/// class preset stays byte-identical to v84.
fn classes_deck_v20(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v19(class)?;
    if class != Class::Druid {
        return Ok(deck);
    }
    for old in ["CS2_189", "EX1_011", "CS2_150"] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v85 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(
        ["CS2_009", "CS2_013", "EX1_161"]
            .into_iter()
            .map(CardId::from),
    );
    Ok(deck)
}

/// v84 recommends the four archived Druid spells and leaves the other eight
/// classes exactly as v83 built them. Old presets remain untouched.
fn classes_deck_v19(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v18(class)?;
    if class != Class::Druid {
        return Ok(deck);
    }
    // The neutral teaching shell only repeats CS2_131 and CS2_150, so one copy
    // of each plus two singletons make room for one copy of every new spell.
    for old in ["CS2_131", "CS2_150", "CS1_042", "CS2_179"] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v84 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(
        ["CS2_005", "CS2_007", "CS2_008", "EX1_169"]
            .into_iter()
            .map(CardId::from),
    );
    Ok(deck)
}

/// v83 seats Ysera and Elite Tauren Chieftain for all nine classes without changing v82.
fn classes_deck_v18(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v17(class)?;
    for (old, new) in [("EX1_564", "EX1_572"), ("EX1_112", "PRO_001")] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v83 {class:?} preset"))?;
        deck[index] = new.into();
    }
    Ok(deck)
}

/// v82 seats the new epic and promotional legendary without changing v81.
fn classes_deck_v17(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v16(class)?;
    for (old, new) in [("EX1_062", "EX1_564"), ("NEW1_027", "EX1_112")] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v82 {class:?} preset"))?;
        deck[index] = new.into();
    }
    Ok(deck)
}

/// v81 seats three neutral legends in every class without changing v80.
fn classes_deck_v16(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v15(class)?;
    for (old, new) in [
        ("NEW1_016", "EX1_100"),
        ("NEW1_017", "NEW1_029"),
        ("EX1_076", "EX1_083"),
    ] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v81 {class:?} preset"))?;
        deck[index] = new.into();
    }
    Ok(deck)
}

/// v80 seats four additional neutral minions in every class without changing v79.
fn classes_deck_v15(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v14(class)?;
    for (old, new) in [
        ("EX1_508", "NEW1_016"),
        ("EX1_509", "NEW1_017"),
        ("EX1_507", "EX1_062"),
        ("EX1_103", "EX1_076"),
    ] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v80 {class:?} preset"))?;
        deck[index] = new.into();
    }
    Ok(deck)
}

/// v79 seats the five tribal minions in every class while preserving 30 cards.
fn classes_deck_v14(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v13(class)?;
    for (old, new) in [
        ("EX1_595", "EX1_508"),
        ("EX1_059", "EX1_509"),
        ("EX1_089", "EX1_507"),
        ("EX1_049", "EX1_103"),
        ("EX1_057", "NEW1_027"),
    ] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v79 {class:?} preset"))?;
        deck[index] = new.into();
    }
    Ok(deck)
}

/// v78 exchanges five guaranteed older cards for the five new neutral minions.
/// Reject missing slots rather than silently shortening a class preset.
fn classes_deck_v13(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v12(class)?;
    for (old, new) in [
        ("EX1_614", "EX1_595"),
        ("CS2_221", "EX1_059"),
        ("EX1_085", "EX1_089"),
        ("EX1_584", "EX1_049"),
        ("EX1_082", "EX1_057"),
    ] {
        let index = deck
            .iter()
            .position(|card| card.0 == old)
            .ok_or_else(|| format!("Missing {old} in v78 {class:?} preset"))?;
        deck[index] = new.into();
    }
    Ok(deck)
}

/// v77 seats Alarm-o-Bot and Flesheating Ghoul in every recommended preset.
fn classes_deck_v12(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v11(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["CS2_024", "EX1_277"]
    } else {
        &["CS2_124", "CS2_125"]
    };
    for old in replaced {
        let index = deck
            .iter()
            .position(|card| card.0 == *old)
            .ok_or_else(|| format!("Missing {old} in v77 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(["EX1_006", "tt_004"].map(CardId::from));
    Ok(deck)
}

/// v76 seats Deathwing and King Mukla in every recommended preset.
fn classes_deck_v11(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v10(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["EX1_287", "NEW1_012"]
    } else {
        &["EX1_011", "CS2_120"]
    };
    for old in replaced {
        let index = deck
            .iter()
            .position(|card| card.0 == *old)
            .ok_or_else(|| format!("Missing {old} in v76 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(["NEW1_030", "EX1_014"].map(CardId::from));
    Ok(deck)
}

/// v75 seats the Mad Bomber while keeping the preset at thirty cards.
fn classes_deck_v10(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v9(class)?;
    let replaced = if class == Class::Mage {
        "tt_010"
    } else {
        "CS1_042"
    };
    let index = deck
        .iter()
        .position(|card| card.0 == replaced)
        .ok_or_else(|| format!("Missing {replaced} in v75 {class:?} preset"))?;
    deck.remove(index);
    deck.push(CardId::from("EX1_082"));
    Ok(deck)
}

/// v74 seats Mind Control Tech and Ancient Mage in every recommended preset.
fn classes_deck_v9(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v8(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["EX1_295", "EX1_294"]
    } else {
        &["CS2_179", "CS2_124"]
    };
    for old in replaced {
        let index = deck
            .iter()
            .position(|card| card.0 == *old)
            .ok_or_else(|| format!("Missing {old} in v74 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(["EX1_085", "EX1_584"].map(CardId::from));
    Ok(deck)
}

/// v73 seats Illidan and Spiteful Smith in every recommended preset. Mage's
/// spell-only preset needs different slots than the neutral teaching deck.
fn classes_deck_v8(class: Class) -> Result<Vec<CardId>, String> {
    let mut deck = classes_deck_v7(class)?;
    let replaced: &[&str] = if class == Class::Mage {
        &["NEW1_012", "EX1_287"]
    } else {
        &["CS2_182", "CS2_189"]
    };
    for old in replaced {
        let index = deck
            .iter()
            .position(|card| card.0 == *old)
            .ok_or_else(|| format!("Missing {old} in v73 {class:?} preset"))?;
        deck.remove(index);
    }
    deck.extend(["EX1_614", "CS2_221"].map(CardId::from));
    Ok(deck)
}

/// Two copies each: 13 neutral cards plus two class cards. All 30 are validated by engine.
pub fn fixed_deck(class: Class) -> Result<Vec<CardId>, String> {
    let neutral = [
        "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120", "CS2_125", "CS2_124",
        "CS2_182", "CS2_179", "CS2_200", "CS2_189", "EX1_011",
    ];
    let extra = match class {
        Class::Mage => ["CS2_029", "CS2_023"],
        Class::Warrior => ["CS2_106", "EX1_606"],
        _ => ["CS2_131", "CS2_150"],
    };
    Ok(neutral
        .into_iter()
        .chain(extra)
        .flat_map(|id| [CardId::from(id), CardId::from(id)])
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weapon_break_coverage_preserves_old_definitions_and_declares_automatic_common_battlecry() {
        for (new, old, count, digest) in [
            (
                classic_weapon_break().unwrap(),
                classic_legendary().unwrap(),
                69,
                "sha256:08ff31298dc71181b212281647bc4369addaecf7dcd714ffc09082b4ad6b543e",
            ),
            (
                tgt_weapon_break().unwrap(),
                tgt_legendary().unwrap(),
                83,
                "sha256:96f9b2b11567393b9b32789db2515d5c2d4abb7f8e923a275b0ddb3d29da42bd",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let ooze = new.card(&"EX1_066".into()).unwrap();
            assert_eq!((ooze.cost, ooze.attack, ooze.health), (2, 3, 2));
            assert_eq!(ooze.revision, "4944-r1");
            assert_eq!(ooze.rarity, Some(game_model::Rarity::Common));
            assert_eq!(ooze.effects, [game_model::EffectOp::DestroyOpposingWeapon]);
            assert!(!ooze.needs_target());
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_066").count(), 2);
                assert!(!deck.iter().any(|c| c.0 == "NEW1_041"));
            }
        }
    }

    #[test]
    fn weapon_draw_coverage_adds_verified_legendary_and_preserves_old_definitions() {
        for (new, old, count, digest) in [
            (
                classic_weapon_draw().unwrap(),
                classic_weapon_break().unwrap(),
                70,
                "sha256:09fb873d499341f52eaca3f7e2b936ab483df4a77cc1ca44f08646009c0cdb41",
            ),
            (
                tgt_weapon_draw().unwrap(),
                tgt_weapon_break().unwrap(),
                84,
                "sha256:24514951a01bb83edb92106da4905ffa525a31234aec4061ae8f943b235a0628",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let h = new.card(&"EX1_558".into()).unwrap();
            assert_eq!((h.cost, h.attack, h.health), (5, 5, 4));
            assert_eq!(h.rarity, Some(game_model::Rarity::Legendary));
            assert_eq!(h.revision, "4944-r1");
            assert_eq!(
                h.effects,
                [game_model::EffectOp::DestroyOpposingWeaponAndDraw]
            );
            assert!(!h.needs_target());
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_558").count(), 1);
            }
        }
    }

    #[test]
    fn drawback_coverage_adds_verified_drawback_deathrattles() {
        use game_model::{CardKind, EffectOp, EffectTarget, MinionScope, Rarity};
        let new = tgt_drawback().unwrap();
        let old = tgt_random_summon2().unwrap();
        assert_eq!(new.cards().len(), 108);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 99);
        assert_eq!(
            new.identity().content_digest,
            "sha256:c385dda8d35d4c9969e0169814edeb115c1d8df5977c1d5589cc93a369565abf"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        let chow = new.card(&"FP1_001".into()).unwrap();
        assert_eq!((chow.cost, chow.attack, chow.health), (1, 2, 3));
        assert_eq!(
            chow.deathrattle,
            [EffectOp::Heal {
                amount: 5,
                target: EffectTarget::OpposingHero
            }]
        );
        let deathlord = new.card(&"FP1_009".into()).unwrap();
        assert_eq!(deathlord.kind, CardKind::Minion);
        assert_eq!(
            (deathlord.cost, deathlord.attack, deathlord.health),
            (3, 2, 8)
        );
        assert_eq!(deathlord.rarity, Some(Rarity::Rare));
        assert_eq!(deathlord.keywords, [game_model::Keyword::Taunt]);
        assert_eq!(deathlord.deathrattle, [EffectOp::OpponentSummonsFromDeck]);
        let swords = new.card(&"FP1_029".into()).unwrap();
        assert_eq!((swords.cost, swords.attack, swords.health), (3, 4, 4));
        assert_eq!(swords.deathrattle, [EffectOp::OpponentDraws { count: 1 }]);
        let abomination = new.card(&"EX1_097".into()).unwrap();
        assert_eq!(abomination.revision, "4944-r1");
        assert_eq!(
            (abomination.cost, abomination.attack, abomination.health),
            (5, 4, 4)
        );
        assert_eq!(abomination.keywords, [game_model::Keyword::Taunt]);
        assert_eq!(
            abomination.deathrattle,
            [
                EffectOp::DamageMinions {
                    amount: 2,
                    scope: MinionScope::All
                },
                EffectOp::Damage {
                    amount: 2,
                    target: EffectTarget::OpposingHero
                },
                EffectOp::Damage {
                    amount: 2,
                    target: EffectTarget::ActingHero
                },
            ]
        );
        for class in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["FP1_001", "FP1_009", "FP1_029", "EX1_097"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1, "{id}");
            }
        }
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = new.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        // The new effects stay deathrattle-only and cannot ask for a target.
        reject(&|cards| {
            cards.get_mut(&"FP1_029".into()).unwrap().effects =
                vec![EffectOp::OpponentDraws { count: 1 }];
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_009".into()).unwrap().effects =
                vec![EffectOp::OpponentSummonsFromDeck];
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_001".into()).unwrap().deathrattle = vec![EffectOp::Heal {
                amount: 5,
                target: EffectTarget::Chosen,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_029".into()).unwrap().deathrattle =
                vec![EffectOp::OpponentDraws { count: 0 }];
        });
    }

    #[test]
    fn random_summon_two_coverage_adds_cost_and_rarity_filters() {
        use game_model::{CardKind, EffectOp, Rarity};
        let new = tgt_random_summon2().unwrap();
        let old = tgt_random_summon().unwrap();
        assert_eq!(new.cards().len(), 104);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 95);
        assert_eq!(
            new.identity().content_digest,
            "sha256:b782444d14326f8c952c221ba1ab582167e4f6b03bc765131f4b724a97b89dc8"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        let sky = new.card(&"GVG_105".into()).unwrap();
        assert_eq!((sky.cost, sky.attack, sky.health), (6, 6, 4));
        assert_eq!(sky.rarity, Some(Rarity::Epic));
        assert_eq!(
            sky.deathrattle,
            [EffectOp::SummonRandomMinion {
                cost: Some(4),
                rarity: None
            }]
        );
        let sneed = new.card(&"GVG_114".into()).unwrap();
        assert_eq!(sneed.kind, CardKind::Minion);
        assert_eq!((sneed.cost, sneed.attack, sneed.health), (8, 5, 7));
        assert_eq!(sneed.rarity, Some(Rarity::Legendary));
        assert_eq!(
            sneed.deathrattle,
            [EffectOp::SummonRandomMinion {
                cost: None,
                rarity: Some(Rarity::Legendary)
            }]
        );
        for class in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
            assert_eq!(deck.len(), 30);
            assert_eq!(deck.iter().filter(|c| c.0 == "GVG_105").count(), 2);
            assert_eq!(deck.iter().filter(|c| c.0 == "GVG_114").count(), 1);
        }
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = new.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        // A filterless random summon and an out-of-range cost are both invalid.
        reject(&|cards| {
            cards.get_mut(&"GVG_114".into()).unwrap().deathrattle =
                vec![EffectOp::SummonRandomMinion {
                    cost: None,
                    rarity: None,
                }];
        });
        reject(&|cards| {
            cards.get_mut(&"GVG_105".into()).unwrap().deathrattle =
                vec![EffectOp::SummonRandomMinion {
                    cost: Some(0),
                    rarity: None,
                }];
        });
    }

    #[test]
    fn random_summon_coverage_adds_the_shredder() {
        use game_model::{CardKind, EffectOp};
        let new = tgt_random_summon().unwrap();
        let old = tgt_polymorph().unwrap();
        assert_eq!(new.cards().len(), 102);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 93);
        assert_eq!(
            new.identity().content_digest,
            "sha256:a3f2b2d496ba2244c5cf833510d13056ce5ce330352c98e303ad0cc3ddab129e"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        let shredder = new.card(&"GVG_096".into()).unwrap();
        assert_eq!(shredder.kind, CardKind::Minion);
        assert_eq!(shredder.class, Class::Neutral);
        assert_eq!((shredder.cost, shredder.attack, shredder.health), (4, 4, 3));
        assert_eq!(shredder.rarity, Some(game_model::Rarity::Common));
        assert!(shredder.effects.is_empty() && shredder.keywords.is_empty());
        assert_eq!(
            shredder.deathrattle,
            [EffectOp::SummonRandomMinion {
                cost: Some(2),
                rarity: None,
            }]
        );
        // The candidate pool is this slice's constructible two-cost minions.
        let pool = new
            .cards()
            .values()
            .filter(|c| c.collectible && c.kind == CardKind::Minion && c.cost == 2)
            .count();
        assert!(pool >= 8, "only {pool} two-cost candidates");
        for class in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
            assert_eq!(deck.len(), 30);
            assert_eq!(deck.iter().filter(|c| c.0 == "GVG_096").count(), 2);
        }
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = new.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        // Summoning stays deathrattle-only and the cost stays in range.
        reject(&|cards| {
            cards.get_mut(&"GVG_096".into()).unwrap().effects =
                vec![EffectOp::SummonRandomMinion {
                    cost: Some(2),
                    rarity: None,
                }];
        });
        reject(&|cards| {
            cards.get_mut(&"GVG_096".into()).unwrap().deathrattle =
                vec![EffectOp::SummonRandomMinion {
                    cost: Some(0),
                    rarity: None,
                }];
        });
        reject(&|cards| {
            cards.get_mut(&"GVG_096".into()).unwrap().deathrattle =
                vec![EffectOp::SummonRandomMinion {
                    cost: Some(11),
                    rarity: None,
                }];
        });
    }

    #[test]
    fn polymorph_coverage_adds_the_spell_and_its_sheep() {
        use game_model::{CardKind, EffectOp, TargetRequirement};
        for (new, old, count, collectible, digest, removed) in [
            (
                classic_polymorph().unwrap(),
                classic_summon2().unwrap(),
                78,
                72,
                "sha256:bda590925c67c724b0ed5d470eb58850e6c3fa2dd875cd8016f10fcf4fdc4ffa",
                "EX1_096",
            ),
            (
                tgt_polymorph().unwrap(),
                tgt_weapon_deathrattle().unwrap(),
                101,
                92,
                "sha256:d5c46f80d906e56adb482e3cfe2782103c0845ca09a3ea2c0b015d2cf316ec90",
                "FP1_007",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(
                new.cards().values().filter(|c| c.collectible).count(),
                collectible
            );
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let spell = new.card(&"CS2_022".into()).unwrap();
            assert_eq!(spell.kind, CardKind::Spell);
            assert_eq!(spell.class, Class::Mage);
            assert_eq!(spell.cost, 4);
            assert_eq!(
                spell.effects,
                [EffectOp::Transform {
                    into: "CS2_tk1".into()
                }]
            );
            let targeting = spell.targeting.expect("polymorph targets a minion");
            assert_eq!(targeting.kind, game_model::TargetKind::Minion);
            assert_eq!(targeting.requirement, TargetRequirement::Required);
            let sheep = new.card(&"CS2_tk1".into()).unwrap();
            assert!(sheep.kind == CardKind::Minion && !sheep.collectible);
            assert_eq!((sheep.cost, sheep.attack, sheep.health), (0, 1, 1));
            assert!(sheep.keywords.is_empty() && sheep.effects.is_empty());
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(
                    deck.iter().filter(|c| c.0 == "CS2_022").count(),
                    usize::from(class == Class::Mage) * 2
                );
                assert!(deck.iter().all(|c| c.0 != removed));
            }
        }
        let base = tgt_polymorph().unwrap();
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = base.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(base.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        // Transforming into a non-minion, and a minion without a declared target,
        // both stay invalid.
        reject(&|cards| {
            cards.get_mut(&"CS2_022".into()).unwrap().effects = vec![EffectOp::Transform {
                into: "CS2_029".into(),
            }];
        });
        // A deathrattle can never transform, and a weapon carries no spells.
        reject(&|cards| {
            cards.get_mut(&"FP1_002".into()).unwrap().deathrattle = vec![EffectOp::Transform {
                into: "CS2_tk1".into(),
            }];
        });
    }

    #[test]
    fn weapon_deathrattle_coverage_adds_the_warrior_axe() {
        use game_model::{CardKind, EffectOp, MinionScope};
        let new = tgt_weapon_deathrattle().unwrap();
        let old = tgt_aoe().unwrap();
        assert_eq!(new.cards().len(), 99);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 91);
        assert_eq!(
            new.identity().content_digest,
            "sha256:c2b26e69f5b6f46606153082160fc9be7593cd03a74fa229f0b2da7a08790425"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        let axe = new.card(&"FP1_021".into()).unwrap();
        assert_eq!(axe.kind, CardKind::Weapon);
        assert_eq!(axe.class, Class::Warrior);
        assert_eq!((axe.cost, axe.attack, axe.durability), (4, 4, 2));
        assert_eq!(axe.rarity, Some(game_model::Rarity::Common));
        assert!(axe.effects.is_empty() && axe.keywords.is_empty());
        assert_eq!(
            axe.deathrattle,
            [EffectOp::DamageMinions {
                amount: 1,
                scope: MinionScope::All
            }]
        );
        let warrior = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
        let mage = fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap();
        assert_eq!(warrior.len(), 30);
        assert_eq!(mage.len(), 30);
        assert_eq!(warrior.iter().filter(|c| c.0 == "FP1_021").count(), 2);
        assert_eq!(mage.iter().filter(|c| c.0 == "FP1_021").count(), 0);
        assert_eq!(mage.iter().filter(|c| c.0 == "EX1_029").count(), 2);
        for deck in [&warrior, &mage] {
            assert!(deck.iter().all(|c| c.0 != "GVG_076"));
        }
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = new.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        // A weapon never summons into a board slot, and spells cannot carry a
        // deathrattle at all.
        reject(&|cards| {
            cards.get_mut(&"FP1_021".into()).unwrap().deathrattle = vec![EffectOp::SummonToken {
                card: "FP1_002t".into(),
                count: 1,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"CS2_029".into()).unwrap().deathrattle = vec![EffectOp::DamageMinions {
                amount: 1,
                scope: MinionScope::All,
            }];
        });
    }

    #[test]
    fn sweep_coverage_adds_verified_deathrattle_sweeps() {
        use game_model::{CardKind, EffectOp, MinionScope};
        let new = tgt_aoe().unwrap();
        let old = tgt_summon2().unwrap();
        assert_eq!(new.cards().len(), 98);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 90);
        assert_eq!(
            new.identity().content_digest,
            "sha256:e73ffef73bf1dd7c5511d646b932405de3bee92cdb6e11e74ab111b9e1009a1f"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        let ghoul = new.card(&"FP1_024".into()).unwrap();
        assert_eq!(ghoul.kind, CardKind::Minion);
        assert_eq!(ghoul.keywords, [game_model::Keyword::Taunt]);
        assert_eq!((ghoul.cost, ghoul.attack, ghoul.health), (2, 1, 3));
        assert_eq!(
            ghoul.deathrattle,
            [EffectOp::DamageMinions {
                amount: 1,
                scope: MinionScope::All
            }]
        );
        let sheep = new.card(&"GVG_076".into()).unwrap();
        assert!(sheep.keywords.is_empty());
        assert_eq!((sheep.cost, sheep.attack, sheep.health), (2, 1, 1));
        assert_eq!(
            sheep.deathrattle,
            [EffectOp::DamageMinions {
                amount: 2,
                scope: MinionScope::All
            }]
        );
        for class in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["FP1_024", "GVG_076"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 2);
            }
            assert!(deck
                .iter()
                .all(|c| !["EX1_029", "EX1_096"].contains(&c.0.as_str())));
        }
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = new.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        // Enemy-only sweeps and zero amounts stay rejected, and a spell can never
        // carry a deathrattle in this slice.
        reject(&|cards| {
            cards.get_mut(&"FP1_024".into()).unwrap().deathrattle = vec![EffectOp::DamageMinions {
                amount: 1,
                scope: MinionScope::Enemy,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"GVG_076".into()).unwrap().deathrattle = vec![EffectOp::DamageMinions {
                amount: 0,
                scope: MinionScope::All,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"CS2_029".into()).unwrap().deathrattle = vec![EffectOp::DamageMinions {
                amount: 1,
                scope: MinionScope::All,
            }];
        });
    }

    #[test]
    fn summon_coverage_two_adds_cairne_and_the_nerubian_egg() {
        use game_model::{CardKind, EffectOp};
        for (new, old, count, collectible, digest) in [
            (
                classic_summon2().unwrap(),
                classic_summon().unwrap(),
                76,
                71,
                "sha256:b86928f2905f88d8efaf803f8433d45222dce0107f3993cb0a12d841ae7f923e",
            ),
            (
                tgt_summon2().unwrap(),
                tgt_summon().unwrap(),
                96,
                88,
                "sha256:a09a8496a5cad506f802d2ebf1233acb1c9cb56caffe041e0d0e98eb3be4eaa8",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(
                new.cards().values().filter(|c| c.collectible).count(),
                collectible
            );
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let cairne = new.card(&"EX1_110".into()).unwrap();
            assert_eq!((cairne.cost, cairne.attack, cairne.health), (6, 4, 5));
            assert_eq!(cairne.rarity, Some(game_model::Rarity::Legendary));
            assert_eq!(
                cairne.deathrattle,
                [EffectOp::SummonToken {
                    card: "EX1_110t".into(),
                    count: 1
                }]
            );
            let baine = new.card(&"EX1_110t".into()).unwrap();
            assert!(baine.kind == CardKind::Minion && !baine.collectible);
            assert_eq!((baine.cost, baine.attack, baine.health), (4, 4, 5));
            assert!(baine.deathrattle.is_empty());
            // The egg is the first zero-attack body in the slice.
            let egg = new.card(&"FP1_007".into());
            assert_eq!(
                egg.is_some(),
                !new.identity().release_id.starts_with("classic")
            );
            if let Some(egg) = egg {
                assert_eq!((egg.cost, egg.attack, egg.health), (2, 0, 2));
                assert!(egg.collectible && egg.keywords.is_empty());
                assert_eq!(
                    egg.deathrattle,
                    [EffectOp::SummonToken {
                        card: "FP1_007t".into(),
                        count: 1
                    }]
                );
                let nerubian = new.card(&"FP1_007t".into()).unwrap();
                assert!(!nerubian.collectible);
                assert_eq!((nerubian.cost, nerubian.attack, nerubian.health), (3, 4, 4));
            }
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_110").count(), 1);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_110t").count(), 0);
                if new.identity().release_id.starts_with("tgt") {
                    assert_eq!(deck.iter().filter(|c| c.0 == "FP1_007").count(), 2);
                }
            }
        }
        // Cairne is legendary in both pinned archives; a token copy is never a
        // deck card, and the TGT slice must not resurrect the removed GVG unit.
        let tgt = tgt_summon2().unwrap();
        for class in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&tgt.identity().release_id, class).unwrap();
            assert!(deck.iter().all(|c| c.0 != "GVG_091"));
            assert_eq!(deck.iter().filter(|c| c.0 == "EX1_556").count(), 1);
        }
        let base = tgt;
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = base.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(base.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        reject(&|cards| {
            cards.get_mut(&"EX1_110".into()).unwrap().deathrattle = vec![EffectOp::SummonToken {
                card: "CS2_029".into(),
                count: 1,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_007".into()).unwrap().deathrattle = vec![EffectOp::SummonToken {
                card: "EX1_110t".into(),
                count: 31,
            }];
        });
    }

    #[test]
    fn summon_coverage_adds_verified_tokens_and_rejects_bad_references() {
        use game_model::EffectOp;
        for (new, old, count, digest) in [
            (
                classic_summon().unwrap(),
                classic_deathrattle().unwrap(),
                74,
                "sha256:8d13352699a0a01a50b0e3d8f20dbcafcfe7cf845ed4006d228b8b65b017eb0b",
            ),
            (
                tgt_summon().unwrap(),
                tgt_deathrattle().unwrap(),
                92,
                "sha256:a292b5189386a6db326540ae3ddcb18b4b8e51fae08f282300861a33f3adc562",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let golem = new.card(&"EX1_556".into()).unwrap();
            assert_eq!(
                golem.deathrattle,
                [EffectOp::SummonToken {
                    card: "skele21".into(),
                    count: 1
                }]
            );
            let token = new.card(&"skele21".into()).unwrap();
            assert!(!token.collectible && token.kind == game_model::CardKind::Minion);
            assert_eq!((token.cost, token.attack, token.health), (1, 2, 1));
            if let Some(belcher) = new.card(&"FP1_012".into()) {
                assert_eq!(belcher.keywords, [game_model::Keyword::Taunt]);
                assert_eq!(
                    belcher.deathrattle,
                    [EffectOp::SummonToken {
                        card: "FP1_012t".into(),
                        count: 1
                    }]
                );
                let slime = new.card(&"FP1_012t".into()).unwrap();
                assert_eq!(slime.keywords, [game_model::Keyword::Taunt]);
                assert!(!slime.collectible);
                let spider = new.card(&"FP1_002t".into()).unwrap();
                assert!(!spider.collectible && (spider.attack, spider.health) == (1, 1));
            }
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_556").count(), 2);
            }
        }
        let tgt = tgt_summon().unwrap();
        for class in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&tgt.identity().release_id, class).unwrap();
            for id in ["EX1_556", "FP1_002", "FP1_012"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 2);
            }
        }
        let base = tgt;
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = base.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(base.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        reject(&|cards| {
            cards.get_mut(&"EX1_556".into()).unwrap().deathrattle = vec![EffectOp::SummonToken {
                card: "missing".into(),
                count: 1,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"EX1_556".into()).unwrap().deathrattle = vec![EffectOp::SummonToken {
                card: "CS2_029".into(),
                count: 1,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"EX1_556".into()).unwrap().effects = vec![EffectOp::SummonToken {
                card: "skele21".into(),
                count: 1,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"EX1_556".into()).unwrap().deathrattle = vec![EffectOp::SummonToken {
                card: "skele21".into(),
                count: 0,
            }];
        });
    }

    #[test]
    fn deathrattle_coverage_adds_verified_commons_and_rejects_malformed_triggers() {
        use game_model::{EffectOp, EffectTarget};
        for (new, old, count, digest) in [
            (
                classic_deathrattle().unwrap(),
                classic_weapon_draw().unwrap(),
                72,
                "sha256:e13e0282b68173f24447400c75ba8c8479fa50b88a6861bf3abfddb843f5c0dd",
            ),
            (
                tgt_deathrattle().unwrap(),
                tgt_weapon_draw().unwrap(),
                86,
                "sha256:644f39ead4adaedbfb25846633b339eb9b11998fdb7ad0d8d2981275f982640b",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let gnome = new.card(&"EX1_029".into()).unwrap();
            assert_eq!((gnome.cost, gnome.attack, gnome.health), (1, 2, 1));
            assert_eq!(gnome.rarity, Some(game_model::Rarity::Common));
            assert_eq!(gnome.revision, "4944-r1");
            assert_eq!(
                gnome.deathrattle,
                [EffectOp::Damage {
                    amount: 2,
                    target: EffectTarget::OpposingHero
                }]
            );
            assert!(gnome.effects.is_empty() && !gnome.needs_target());
            let hoarder = new.card(&"EX1_096".into()).unwrap();
            assert_eq!(hoarder.deathrattle, [EffectOp::Draw { count: 1 }]);
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                for id in ["EX1_029", "EX1_096"] {
                    assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 2);
                }
            }
        }
        let base = tgt_deathrattle().unwrap();
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = base.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(base.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        reject(&|cards| {
            cards.get_mut(&"EX1_029".into()).unwrap().deathrattle = vec![EffectOp::Silence];
        });
        reject(&|cards| {
            cards.get_mut(&"EX1_029".into()).unwrap().deathrattle = vec![EffectOp::Damage {
                amount: 2,
                target: EffectTarget::Chosen,
            }];
        });
        reject(&|cards| {
            cards.get_mut(&"CS2_029".into()).unwrap().deathrattle =
                vec![EffectOp::Draw { count: 1 }];
        });
        reject(&|cards| {
            cards.get_mut(&"EX1_029".into()).unwrap().deathrattle =
                vec![EffectOp::Draw { count: 0 }];
        });
    }

    #[test]
    fn legendary_coverage_preserves_old_metadata_and_rejects_unknown_rarity() {
        for (new, old, count, digest) in [
            (
                classic_legendary().unwrap(),
                classic_poisonous().unwrap(),
                68,
                "sha256:2ddb884066f14385688605c839eed68d2edd36b9c9c877496a6c77c456ddcdb8",
            ),
            (
                tgt_legendary().unwrap(),
                tgt_poisonous().unwrap(),
                82,
                "sha256:f09343557e9acc80caaf32b03ebbf741ba25fceeaca907ea72327a669e308c29",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let dragon = new.card(&"EX1_563".into()).unwrap();
            assert_eq!(dragon.rarity, Some(game_model::Rarity::Legendary));
            assert_eq!(
                (
                    dragon.cost,
                    dragon.attack,
                    dragon.health,
                    dragon.spell_damage
                ),
                (9, 4, 12, 5)
            );
            assert_eq!(dragon.revision, "4944-r1");
            if let Some(spider) = new.card(&"FP1_010".into()) {
                assert_eq!(spider.rarity, Some(game_model::Rarity::Legendary));
                assert_eq!((spider.cost, spider.attack, spider.health), (6, 2, 8));
                assert_eq!(spider.revision, "6284-r1");
                assert_eq!(spider.keywords, [game_model::Keyword::Poisonous]);
            }
            let mut invalid = serde_json::to_value(dragon).unwrap();
            invalid["rarity"] = "Mythic".into();
            assert!(serde_json::from_value::<CardDef>(invalid).is_err());
        }
    }

    #[test]
    fn poisonous_snapshots_add_one_verified_rare_without_revising_old_cards_or_decks() {
        for (new, old, count, digest) in [
            (
                classic_poisonous().unwrap(),
                classic_battlecry().unwrap(),
                67,
                "sha256:3a40000047aea46b05c44951b67df547a5985d0a603586896fea504f6c06988b",
            ),
            (
                tgt_poisonous().unwrap(),
                tgt_battlecry().unwrap(),
                80,
                "sha256:305fe13e3bbb79ea14ad491515529010337d4dcaedafe2866e6e74fd1b7144df",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let cobra = new.card(&"EX1_170".into()).unwrap();
            assert_eq!((cobra.cost, cobra.attack, cobra.health), (3, 2, 3));
            assert_eq!(cobra.revision, "4944-r1");
            assert_eq!(cobra.keywords, [game_model::Keyword::Poisonous]);
            assert!(cobra.effects.is_empty() && !cobra.needs_target());
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_170").count(), 2);
                assert!(!deck.iter().any(|c| c.0 == "EX1_593"));
                assert_eq!(
                    fixed_deck_for(&old.identity().release_id, class)
                        .unwrap()
                        .iter()
                        .filter(|c| c.0 == "EX1_593")
                        .count(),
                    2
                );
            }
        }
    }

    #[test]
    fn battlecry_snapshots_preserve_old_definitions_and_bind_fixed_or_chosen_targets() {
        for (new, old, count) in [
            (
                classic_battlecry().unwrap(),
                classic_random_destroy().unwrap(),
                66,
            ),
            (tgt_battlecry().unwrap(), tgt_expanded().unwrap(), 79),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(
                new.identity().content_digest,
                if count == 66 {
                    "sha256:08c05ca27598f55a2a0c479ccb5258986152eeffca88422ba85e4f32547e5899"
                } else {
                    "sha256:0c87227f72ae5fceae77dfa0b521189239f56901598642064a99a4cb554c632a"
                }
            );
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            let night = new.card(&"EX1_593".into()).unwrap();
            assert_eq!((night.cost, night.attack, night.health), (5, 4, 4));
            assert!(!night.needs_target());
            assert_eq!(
                night.effects,
                vec![game_model::EffectOp::Damage {
                    amount: 3,
                    target: game_model::EffectTarget::OpposingHero
                }]
            );
            let frost = new.card(&"EX1_283".into()).unwrap();
            assert_eq!((frost.cost, frost.attack, frost.health), (6, 5, 5));
            assert_eq!(
                frost.targeting,
                Some(game_model::Targeting {
                    kind: game_model::TargetKind::Character,
                    requirement: game_model::TargetRequirement::IfAvailable
                })
            );
            assert_eq!(night.revision, "4944-r1");
            assert_eq!(frost.revision, "4944-r1");
        }
    }
    #[test]
    fn tgt_expanded_combines_verified_eras_without_replacing_published_coverage() {
        let new = tgt_expanded().unwrap();
        let old = tgt_slice().unwrap();
        assert_eq!(new.cards().len(), 77);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 74);
        assert_eq!(
            new.manifest().historical_patch,
            old.manifest().historical_patch
        );
        assert_eq!(new.manifest().date, old.manifest().date);
        assert_eq!(new.identity().ruleset_id, "tgt-slice-rules-v2");
        assert_eq!(
            new.identity().content_digest,
            "sha256:5e540b1c3a7708cf6a53b5cbf98bcf58f4bc2463bba95b2cd7de4ec777d54772"
        );
        assert_ne!(new.identity(), old.identity());
        for c in [old, brm_slice().unwrap()] {
            for (id, card) in c.cards() {
                assert_eq!(new.card(id), Some(card));
            }
        }
        let nullifier = new.card(&"GVG_091".into()).unwrap();
        assert_eq!(
            (nullifier.cost, nullifier.attack, nullifier.health),
            (4, 2, 5)
        );
        assert_eq!(nullifier.name, "施法者克星X-21");
        assert_eq!(
            nullifier.keywords,
            vec![game_model::Keyword::Taunt, game_model::Keyword::Elusive]
        );
        assert_eq!(nullifier.revision, "9786-r1");
    }
    #[test]
    fn brm_snapshot_retains_verified_earlier_pools_and_checks_dynamic_cost_metadata() {
        let brm = brm_slice().unwrap();
        assert_eq!(brm.cards().len(), 72);
        assert_eq!(brm.cards().values().filter(|c| c.collectible).count(), 69);
        assert_eq!(brm.manifest().historical_patch, "2.5.0.8416");
        assert_eq!(brm.manifest().date, "2015-05-01");
        assert_eq!(
            brm.identity().content_digest,
            "sha256:c5f719e01bb8e9e6406c6a6342756b54bc011043e25508909d8f4b9eecf5bb5c"
        );
        for old in [
            classic_random_destroy().unwrap(),
            naxx_slice().unwrap(),
            gvg_slice().unwrap(),
        ] {
            for (id, card) in old.cards() {
                assert_eq!(brm.card(id), Some(card));
            }
        }
        for (id, cost, attack, health) in [("BRM_003", 5, 0, 0), ("BRM_025", 6, 6, 4)] {
            let c = brm.card(&id.into()).unwrap();
            assert_eq!((c.cost, c.attack, c.health), (cost, attack, health));
            assert_eq!(c.revision, "8416-r1");
            assert_eq!(
                c.cost_reduction,
                Some(game_model::CostReduction::MinionsDiedThisTurn)
            );
        }
        assert!(brm.card(&"AT_087".into()).is_none());
        let m = include_str!("../../../content/releases/brm-8416-slice-v1.json");
        let c = include_str!("../../../content/cards/brm-8416-slice-v1.json");
        assert!(load_json(m, &c.replace("MinionsDiedThisTurn", "UnknownDiscount")).is_err());
        let mut cards = brm.cards().clone();
        cards.get_mut(&"GAME_005".into()).unwrap().cost_reduction =
            Some(game_model::CostReduction::MinionsDiedThisTurn);
        assert!(
            ContentCatalog::checked_parts(brm.manifest().clone(), cards, "bad".into()).is_err()
        );
    }
    #[test]
    fn naxx_snapshot_binds_protection_to_verified_history_without_future_cards() {
        let old = classic_random_destroy().unwrap();
        let naxx = naxx_slice().unwrap();
        assert_eq!(naxx.cards().len(), 66);
        assert_eq!(naxx.cards().values().filter(|c| c.collectible).count(), 63);
        assert_eq!(naxx.manifest().historical_patch, "1.1.0.6284");
        assert_eq!(naxx.manifest().date, "2014-08-20");
        assert_eq!(naxx.identity().ruleset_id, "naxx-slice-rules-v1");
        assert_eq!(
            naxx.identity().content_digest,
            "sha256:72f4017b4352d061e02899e6355c42cf6643608a48786cfac35c956e9e279246"
        );
        for (id, card) in old.cards() {
            assert_eq!(naxx.card(id), Some(card));
        }
        for (id, cost, attack, health) in [("NEW1_023", 2, 3, 2), ("FP1_008", 5, 4, 6)] {
            let card = naxx.card(&id.into()).unwrap();
            assert_eq!(
                (card.cost, card.attack, card.health),
                (cost, attack, health)
            );
            assert_eq!(card.revision, "6284-r1");
            assert_eq!(card.keywords, vec![game_model::Keyword::Elusive]);
        }
        for id in ["GVG_044", "AT_087"] {
            assert!(naxx.card(&id.into()).is_none());
        }
    }
    #[test]
    fn gvg_snapshot_excludes_future_cards_and_preserves_verified_classic_revisions() {
        let old = classic_random_destroy().unwrap();
        let new = gvg_slice().unwrap();
        let tgt = tgt_slice().unwrap();
        assert_eq!(new.cards().len(), 68);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 65);
        assert_eq!(new.manifest().historical_patch, "2.0.0.7234");
        assert_eq!(new.manifest().date, "2014-12-08");
        assert_eq!(new.identity().ruleset_id, "gvg-slice-rules-v1");
        assert_eq!(
            new.identity().content_digest,
            "sha256:9e451655bacbf0d1db263ea72e9d40952dd541a77da9c3f7b1e2b3c3e68489da"
        );
        assert_ne!(new.identity(), tgt.identity());
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        for (id, cost, attack, health) in [
            ("GVG_044", 3, 3, 4),
            ("GVG_070", 5, 7, 4),
            ("GVG_071", 4, 5, 4),
            ("GVG_081", 2, 2, 3),
        ] {
            let card = new.card(&id.into()).unwrap();
            assert_eq!(
                (card.cost, card.attack, card.health),
                (cost, attack, health)
            );
            assert_eq!(card.revision, "7234-r1");
            assert!(old.card(&id.into()).is_none());
            assert!(tgt.card(&id.into()).is_none()); // Published TGT coverage is immutable.
        }
        assert!(new.card(&"AT_087".into()).is_none());
        assert_eq!(
            new.card(&"GVG_081".into()).unwrap().keywords,
            vec![game_model::Keyword::Stealth]
        );
    }
    #[test]
    fn every_release_manifest_is_registered_in_the_runtime_catalog_list() {
        let directory =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/releases");
        let mut on_disk: Vec<String> = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        on_disk.sort();
        let mut registered: Vec<String> = available_catalogs()
            .unwrap()
            .iter()
            .map(|catalog| catalog.identity().release_id.clone())
            .collect();
        registered.sort();
        assert_eq!(registered, on_disk, "every manifest must be registered");
    }
    #[test]
    fn classic_v68_adds_four_verified_neutrals_without_rewriting_v67() {
        let old = classic_classes_v2().unwrap();
        let new = classic_classes_v3().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (196, 201));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v67");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v68");
        assert_ne!(old.identity().content_digest, new.identity().content_digest);
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let expected = [
            ("NEW1_020", 2, 3, 2, game_model::Rarity::Rare),
            ("NEW1_026", 4, 3, 5, game_model::Rarity::Rare),
            ("EX1_055", 2, 1, 3, game_model::Rarity::Rare),
            ("EX1_298", 8, 8, 8, game_model::Rarity::Legendary),
        ];
        for (id, cost, attack, health, rarity) in expected {
            let card = new.card(&id.into()).unwrap();
            assert_eq!(
                (card.cost, card.attack, card.health),
                (cost, attack, health)
            );
            assert_eq!(card.rarity, Some(rarity));
            assert!(card.collectible);
            assert_eq!(card.class, Class::Neutral);
            assert_eq!(card.revision, "4944-r1");
            assert!(old.card(&id.into()).is_none());
        }
        let pyro = new.card(&"NEW1_020".into()).unwrap();
        assert_eq!(pyro.spell_cast_damage_all_minions, 1);
        let teacher = new.card(&"NEW1_026".into()).unwrap();
        assert_eq!(teacher.spell_cast_summon_card, Some("NEW1_026t".into()));
        let token = new.card(&"NEW1_026t".into()).unwrap();
        assert!(!token.collectible);
        assert_eq!(token.kind, game_model::CardKind::Minion);
        assert_eq!((token.cost, token.attack, token.health), (0, 1, 1));
        let addict = new.card(&"EX1_055".into()).unwrap();
        assert_eq!(addict.spell_cast_temporary_attack, 2);
        let rag = new.card(&"EX1_298".into()).unwrap();
        assert!(rag.keywords.contains(&game_model::Keyword::CantAttack));
        assert_eq!(
            rag.end_of_turn,
            vec![game_model::EffectOp::DamageRandomEnemyCharacter { amount: 8 }]
        );
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v3", class).unwrap();
            assert_eq!(deck.len(), 30, "{class:?}");
            for id in ["NEW1_020", "NEW1_026", "EX1_055", "EX1_298"] {
                assert_eq!(
                    deck.iter().filter(|card| card.0 == id).count(),
                    1,
                    "{class:?} must carry one {id}"
                );
            }
            let legacy = fixed_deck_for("classic-4944-classes-v2", class).unwrap();
            assert!(
                !legacy.iter().any(|card| card.0 == "EX1_298"),
                "{class:?} v67 preset must stay unchanged"
            );
        }
    }
    #[test]
    fn classic_v69_preserves_v68_and_adds_three_start_turn_minions() {
        use game_model::StartTurnEffect;
        let old = classic_classes_v3().unwrap();
        let new = classic_classes_v4().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (201, 204));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v69");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        for (id, cost, attack, health, rarity, effect) in [
            (
                "EX1_102",
                3,
                1,
                4,
                game_model::Rarity::Rare,
                StartTurnEffect::DamageRandomEnemyCharacter { amount: 2 },
            ),
            (
                "EX1_557",
                2,
                0,
                4,
                game_model::Rarity::Legendary,
                StartTurnEffect::DrawWithHalfChance,
            ),
            (
                "NEW1_021",
                2,
                0,
                7,
                game_model::Rarity::Epic,
                StartTurnEffect::DestroyAllMinions,
            ),
        ] {
            assert!(old.card(&id.into()).is_none());
            let card = new.card(&id.into()).unwrap();
            assert_eq!(
                (card.cost, card.attack, card.health, card.rarity),
                (cost, attack, health, Some(rarity))
            );
            assert_eq!(card.start_of_turn, vec![effect]);
            assert_eq!(card.class, Class::Neutral);
        }
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v4", class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["EX1_102", "EX1_557", "NEW1_021"] {
                assert!(deck.contains(&id.into()), "{class:?} missing {id}");
            }
        }
    }
    #[test]
    fn classic_v70_cost_auras_preserve_v69_catalog_and_decks() {
        let old = classic_classes_v4().unwrap();
        let new = classic_classes_v5().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (204, 206));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v70");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        for (id, cost, attack, health, rarity, friendly, global) in [
            ("EX1_616", 2, 2, 2, game_model::Rarity::Rare, 0, 1),
            ("CS2_227", 5, 7, 6, game_model::Rarity::Common, 3, 0),
        ] {
            assert!(old.card(&id.into()).is_none());
            let card = new.card(&id.into()).unwrap();
            assert_eq!(
                (card.cost, card.attack, card.health, card.rarity),
                (cost, attack, health, Some(rarity))
            );
            assert_eq!(
                (
                    card.friendly_minion_cost_increase,
                    card.global_minion_cost_increase
                ),
                (friendly, global)
            );
            assert_eq!(card.class, Class::Neutral);
        }
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v5", class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["EX1_616", "CS2_227"] {
                assert!(deck.contains(&id.into()), "{class:?} missing {id}");
            }
        }
    }
    #[test]
    fn classic_v71_preserves_v70_and_recommends_shield_interaction() {
        let old = classic_classes_v5().unwrap();
        let new = classic_classes_v6().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (206, 207));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v71");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        assert!(old.card(&"EX1_590".into()).is_none());
        let knight = new.card(&"EX1_590".into()).unwrap();
        assert_eq!(
            (knight.cost, knight.attack, knight.health, knight.rarity),
            (3, 3, 3, Some(game_model::Rarity::Epic))
        );
        assert_eq!(
            knight.effects,
            vec![game_model::EffectOp::ConsumeAllDivineShields { per_shield: 3 }]
        );
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v6", class).unwrap();
            assert_eq!(deck.len(), 30);
            assert!(deck.contains(&"EX1_590".into()));
            assert!(deck.contains(&"EX1_023".into()));
        }
    }
    #[test]
    fn classic_v72_preserves_v71_and_recommends_both_public_triggers() {
        let old = classic_classes_v6().unwrap();
        let new = classic_classes_v7().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (207, 209));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v72");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        for (id, heal, secret) in [("EX1_001", 2, 0), ("EX1_080", 0, 1)] {
            assert!(old.card(&id.into()).is_none());
            let card = new.card(&id.into()).unwrap();
            assert_eq!(
                (card.cost, card.attack, card.health, card.class, card.rarity),
                (1, 1, 2, Class::Neutral, Some(game_model::Rarity::Rare))
            );
            assert_eq!(
                (card.healed_character_attack, card.secret_play_stats),
                (heal, secret)
            );
        }
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v7", class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["EX1_001", "EX1_080"] {
                assert!(deck.contains(&id.into()), "{class:?} missing {id}");
            }
        }
    }
    #[test]
    fn classic_v73_preserves_v72_and_recommends_illidan_and_the_smith() {
        let old = classic_classes_v7().unwrap();
        let new = classic_classes_v8().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (209, 212));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v73");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        assert!(old.card(&"EX1_614".into()).is_none());
        let illidan = new.card(&"EX1_614".into()).unwrap();
        assert_eq!(
            (illidan.cost, illidan.attack, illidan.health, illidan.rarity),
            (6, 7, 5, Some(game_model::Rarity::Legendary))
        );
        assert_eq!(illidan.card_play_summon, Some("EX1_614t".into()));
        let flame = new.card(&"EX1_614t".into()).unwrap();
        assert_eq!(
            (flame.attack, flame.health, flame.collectible),
            (2, 1, false)
        );
        let smith = new.card(&"CS2_221".into()).unwrap();
        assert_eq!(
            (smith.cost, smith.attack, smith.health, smith.rarity),
            (5, 4, 6, Some(game_model::Rarity::Common))
        );
        assert_eq!(smith.damaged_weapon_attack, 2);
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v8", class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["EX1_614", "CS2_221"] {
                assert!(deck.contains(&id.into()), "{class:?} missing {id}");
            }
        }
    }
    #[test]
    fn classic_v74_preserves_v73_and_recommends_both_new_battlecries() {
        let old = classic_classes_v8().unwrap();
        let new = classic_classes_v9().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (212, 214));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v74");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let tech = new.card(&"EX1_085".into()).unwrap();
        assert_eq!(
            (tech.cost, tech.attack, tech.health, tech.rarity),
            (3, 3, 3, Some(game_model::Rarity::Rare))
        );
        assert_eq!(
            tech.effects,
            vec![game_model::EffectOp::ControlRandomEnemyMinionIfAtLeast { count: 4 }]
        );
        let mage = new.card(&"EX1_584".into()).unwrap();
        assert_eq!(
            (mage.cost, mage.attack, mage.health, mage.rarity),
            (4, 2, 5, Some(game_model::Rarity::Rare))
        );
        assert_eq!(
            mage.effects,
            vec![game_model::EffectOp::GrantAdjacentSpellDamage { amount: 1 }]
        );
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v9", class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["EX1_085", "EX1_584"] {
                assert!(deck.contains(&id.into()), "{class:?} missing {id}");
            }
        }
    }
    #[test]
    fn classic_v75_preserves_v74_and_recommends_the_mad_bomber() {
        let old = classic_classes_v9().unwrap();
        let new = classic_classes_v10().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (214, 215));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v75");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        assert!(old.card(&"EX1_082".into()).is_none());
        let bomber = new.card(&"EX1_082".into()).unwrap();
        assert_eq!(
            (bomber.cost, bomber.attack, bomber.health, bomber.rarity),
            (2, 3, 2, Some(game_model::Rarity::Common))
        );
        assert_eq!(
            bomber.effects,
            vec![game_model::EffectOp::DamageRandomOtherCharacters { count: 3 }]
        );
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v10", class).unwrap();
            assert_eq!(deck.len(), 30);
            assert!(
                deck.contains(&"EX1_082".into()),
                "{class:?} missing EX1_082"
            );
        }
    }
    #[test]
    fn classic_v76_preserves_v75_and_recommends_deathwing_and_mukla() {
        let old = classic_classes_v10().unwrap();
        let new = classic_classes_v11().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (215, 218));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v76");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let wing = new.card(&"NEW1_030".into()).unwrap();
        assert_eq!(
            (wing.cost, wing.attack, wing.health, wing.rarity),
            (10, 12, 12, Some(game_model::Rarity::Legendary))
        );
        assert_eq!(
            wing.effects,
            vec![game_model::EffectOp::DiscardHandAndDestroyOtherMinions]
        );
        let mukla = new.card(&"EX1_014".into()).unwrap();
        assert_eq!((mukla.cost, mukla.attack, mukla.health), (3, 5, 5));
        assert_eq!(
            mukla.effects,
            vec![game_model::EffectOp::GiveOpponentCards {
                card: "EX1_014t".into(),
                count: 2
            }]
        );
        let banana = new.card(&"EX1_014t".into()).unwrap();
        assert_eq!(
            (banana.cost, banana.collectible, banana.kind),
            (1, false, game_model::CardKind::Spell)
        );
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v11", class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["NEW1_030", "EX1_014"] {
                assert!(deck.contains(&id.into()), "{class:?} missing {id}");
            }
        }
    }
    #[test]
    fn classic_v77_preserves_v76_and_recommends_bot_and_ghoul() {
        let old = classic_classes_v11().unwrap();
        let new = classic_classes_v12().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (218, 220));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v77");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let bot = new.card(&"EX1_006".into()).unwrap();
        assert_eq!(
            (bot.cost, bot.attack, bot.health, bot.rarity),
            (3, 0, 3, Some(game_model::Rarity::Rare))
        );
        assert_eq!(
            bot.start_of_turn,
            vec![game_model::StartTurnEffect::SwapWithRandomHandMinion]
        );
        let ghoul = new.card(&"tt_004".into()).unwrap();
        assert_eq!((ghoul.cost, ghoul.attack, ghoul.health), (3, 2, 3));
        assert_eq!(ghoul.minion_death_attack, 1);
        for class in Class::ALL {
            let deck = fixed_deck_for("classic-4944-classes-v12", class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["EX1_006", "tt_004"] {
                assert!(deck.contains(&id.into()), "{class:?} missing {id}");
            }
        }
    }
    #[test]
    fn classic_v78_freezes_v77_and_recommends_five_neutral_minions() {
        let card_bytes = include_bytes!("../../../content/cards/classic-4944-classes-v12.json");
        let release_bytes =
            include_bytes!("../../../content/releases/classic-4944-classes-v12.json");
        assert_eq!(
            format!("{:x}", Sha256::digest(card_bytes)),
            "7842a542ddd2ebaf8c87229dca72847d8e4395daf6a84611fbaccaf8a9a52a3c"
        );
        assert_eq!(
            format!("{:x}", Sha256::digest(release_bytes)),
            "cca6b6772316c8ac38f4cf26ae476021008fdf5d4af2d6ac79f81bac8461351f"
        );
        let old = classic_classes_v12().unwrap();
        let new = classic_classes_v13().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (220, 225));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v77");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v78");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        for (id, cost, attack, health, rarity, keywords, effects, death_draw, targeting) in [
            (
                "EX1_595",
                4,
                4,
                2,
                game_model::Rarity::Common,
                vec![],
                vec![],
                1,
                None,
            ),
            (
                "EX1_059",
                2,
                2,
                2,
                game_model::Rarity::Rare,
                vec![],
                vec![game_model::EffectOp::SwapMinionAttackHealth],
                0,
                Some(game_model::Targeting {
                    kind: game_model::TargetKind::Minion,
                    requirement: game_model::TargetRequirement::IfAvailable,
                }),
            ),
            (
                "EX1_089",
                3,
                4,
                2,
                game_model::Rarity::Rare,
                vec![game_model::Keyword::Charge],
                vec![game_model::EffectOp::GrantOpponentManaCrystal],
                0,
                None,
            ),
            (
                "EX1_049",
                2,
                3,
                2,
                game_model::Rarity::Common,
                vec![],
                vec![game_model::EffectOp::ReturnOtherFriendlyMinionToHand],
                0,
                Some(game_model::Targeting {
                    kind: game_model::TargetKind::Minion,
                    requirement: game_model::TargetRequirement::IfAvailable,
                }),
            ),
            (
                "EX1_057",
                4,
                5,
                4,
                game_model::Rarity::Common,
                vec![],
                vec![game_model::EffectOp::ReturnOtherFriendlyMinionToHand],
                0,
                Some(game_model::Targeting {
                    kind: game_model::TargetKind::Minion,
                    requirement: game_model::TargetRequirement::IfAvailable,
                }),
            ),
        ] {
            assert!(old.card(&id.into()).is_none());
            let card = new.card(&id.into()).unwrap();
            assert_eq!(
                (card.cost, card.attack, card.health, card.rarity),
                (cost, attack, health, Some(rarity)),
                "{id}"
            );
            assert_eq!(
                (card.class, card.kind, card.collectible),
                (Class::Neutral, game_model::CardKind::Minion, true),
                "{id}"
            );
            assert_eq!(
                (
                    card.keywords.clone(),
                    card.effects.clone(),
                    card.friendly_minion_death_draw,
                    card.targeting
                ),
                (keywords, effects, death_draw, targeting),
                "{id}"
            );
        }
        for class in Class::ALL {
            let old_deck = fixed_deck_for("classic-4944-classes-v12", class).unwrap();
            let deck = fixed_deck_for("classic-4944-classes-v13", class).unwrap();
            assert_eq!((old_deck.len(), deck.len()), (30, 30), "{class:?}");
            for (removed, added) in [
                ("EX1_614", "EX1_595"),
                ("CS2_221", "EX1_059"),
                ("EX1_085", "EX1_089"),
                ("EX1_584", "EX1_049"),
                ("EX1_082", "EX1_057"),
            ] {
                assert_eq!(
                    old_deck.iter().filter(|card| card.0 == removed).count(),
                    1,
                    "old {class:?}/{removed}"
                );
                assert_eq!(
                    deck.iter().filter(|card| card.0 == added).count(),
                    1,
                    "new {class:?}/{added}"
                );
                assert!(
                    !deck.iter().any(|card| card.0 == removed),
                    "{class:?}/{removed}"
                );
            }
            for id in ["EX1_006", "tt_004"] {
                assert!(deck.iter().any(|card| card.0 == id), "{class:?}/{id}");
            }
        }
    }
    #[test]
    fn classic_v81_freezes_v80_and_matches_4944_legends() {
        use game_model::{EffectOp, Race, Rarity};
        for (bytes, expected) in [
            (
                include_bytes!("../../../content/cards/classic-4944-classes-v15.json").as_slice(),
                "6301eb6038851e6bc1c42ea7f1a64cafaec4c9cb11a973fb1cc1abbcda316938",
            ),
            (
                include_bytes!("../../../content/releases/classic-4944-classes-v15.json")
                    .as_slice(),
                "56245dec0a84ab4323d37a8da4974fe2e42ba028593bc81eb6de729e2f1445ff",
            ),
            (
                include_bytes!("../../../content/sources/4944.enUS.cards.json").as_slice(),
                "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
            ),
            (
                include_bytes!("../../../content/sources/4944.zhCN.cards.json").as_slice(),
                "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
            ),
        ] {
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected);
        }
        let old = classic_classes_v15().unwrap();
        let new = classic_classes_v16().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (234, 239));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v80");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v81");
        assert_eq!(
            old.manifest().historical_patch,
            new.manifest().historical_patch
        );
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        for (language, text) in [
            (
                "enUS",
                include_str!("../../../content/sources/4944.enUS.cards.json"),
            ),
            (
                "zhCN",
                include_str!("../../../content/sources/4944.zhCN.cards.json"),
            ),
        ] {
            let source: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
            let source: BTreeMap<&str, &serde_json::Value> = source
                .iter()
                .map(|card| (card["id"].as_str().unwrap(), card))
                .collect();
            for id in ["EX1_100", "NEW1_029", "EX1_083", "EX1_tk29", "EX1_tk28"] {
                let card = new.card(&id.into()).unwrap();
                let archived = source[id];
                if language == "zhCN" {
                    assert_eq!(card.name, archived["name"].as_str().unwrap(), "{id}");
                }
                assert_eq!(
                    (card.cost, card.attack, card.health),
                    (
                        archived["cost"].as_u64().unwrap() as u8,
                        archived["attack"].as_u64().unwrap() as u8,
                        archived["health"].as_u64().unwrap() as u8
                    ),
                    "{language}/{id}"
                );
                assert_eq!(card.collectible, archived["collectible"] == true);
                assert_eq!(
                    card.rarity,
                    Some(if card.collectible {
                        Rarity::Legendary
                    } else {
                        Rarity::Common
                    })
                );
            }
        }
        let cho = new.card(&"EX1_100".into()).unwrap();
        assert_eq!(cho.spell_cast_copy_to_opponent, 1);
        assert!(cho.effects.is_empty());
        let millhouse = new.card(&"NEW1_029".into()).unwrap();
        assert_eq!(
            millhouse.effects,
            [EffectOp::OpponentSpellsCostZeroNextTurn]
        );
        let tinkmaster = new.card(&"EX1_083".into()).unwrap();
        assert_eq!(
            tinkmaster.effects,
            [EffectOp::TransformRandomOtherMinion {
                devilsaur: "EX1_tk29".into(),
                squirrel: "EX1_tk28".into(),
            }]
        );
        for id in ["EX1_tk29", "EX1_tk28"] {
            let token = new.card(&id.into()).unwrap();
            assert!(!token.collectible);
            assert_eq!(token.race, Some(Race::Beast));
        }
        assert_eq!(
            playable_classes("classic-4944-classes-v16"),
            Class::ALL.to_vec()
        );
        for class in Class::ALL {
            let old_deck = fixed_deck_for("classic-4944-classes-v15", class).unwrap();
            let deck = fixed_deck_for("classic-4944-classes-v16", class).unwrap();
            assert_eq!((old_deck.len(), deck.len()), (30, 30), "{class:?}");
            for (removed, added) in [
                ("NEW1_016", "EX1_100"),
                ("NEW1_017", "NEW1_029"),
                ("EX1_076", "EX1_083"),
            ] {
                assert_eq!(old_deck.iter().filter(|card| card.0 == removed).count(), 1);
                assert_eq!(deck.iter().filter(|card| card.0 == added).count(), 1);
            }
            assert!(!deck
                .iter()
                .any(|card| card.0 == "EX1_tk29" || card.0 == "EX1_tk28"));
            for id in &deck {
                let card = new.card(id).expect("v16 preset card missing");
                assert!(card.collectible && (card.class == Class::Neutral || card.class == class));
            }
        }
    }

    #[test]
    fn classic_v80_freezes_v79_and_matches_4944_tribal_archive() {
        use game_model::{EffectOp, Keyword, Race, Rarity, TargetKind, TargetRequirement};
        for (bytes, expected) in [
            (
                include_bytes!("../../../content/cards/classic-4944-classes-v14.json").as_slice(),
                "106ffc12f6e1195df6656d1e424c4a0639965148eb0e41677075860cae907f79",
            ),
            (
                include_bytes!("../../../content/releases/classic-4944-classes-v14.json")
                    .as_slice(),
                "1ed5ca615123a2067900ca0ab58c8395b6670f11b4b58cafa2b3347671e2b2ae",
            ),
            (
                include_bytes!("../../../content/sources/4944.enUS.cards.json").as_slice(),
                "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
            ),
            (
                include_bytes!("../../../content/sources/4944.zhCN.cards.json").as_slice(),
                "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
            ),
        ] {
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected);
        }
        let old = classic_classes_v14().unwrap();
        let new = classic_classes_v15().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (230, 234));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v79");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v80");
        assert_eq!(
            new.manifest().historical_patch,
            old.manifest().historical_patch
        );
        for (language, source) in [
            (
                "enUS",
                include_str!("../../../content/sources/4944.enUS.cards.json"),
            ),
            (
                "zhCN",
                include_str!("../../../content/sources/4944.zhCN.cards.json"),
            ),
        ] {
            let source: Vec<serde_json::Value> = serde_json::from_str(source).unwrap();
            let source: BTreeMap<&str, &serde_json::Value> = source
                .iter()
                .map(|card| (card["id"].as_str().unwrap(), card))
                .collect();
            let mut beast_count = 0;
            for (id, card) in old.cards() {
                let mut expected = card.clone();
                let archive_race = source
                    .get(id.0.as_str())
                    .and_then(|card| card["race"].as_str());
                if card.kind == game_model::CardKind::Minion && archive_race == Some("BEAST") {
                    assert_eq!(card.race, None, "{language}/{id:?}");
                    expected.race = Some(Race::Beast);
                    beast_count += 1;
                }
                if matches!(card.race, Some(Race::Murloc | Race::Pirate)) {
                    assert_eq!(
                        archive_race,
                        Some(if card.race == Some(Race::Murloc) {
                            "MURLOC"
                        } else {
                            "PIRATE"
                        })
                    );
                }
                assert_eq!(new.card(id), Some(&expected), "{language}/{id:?}");
            }
            assert_eq!(beast_count, 19, "{language}");
            for id in ["NEW1_016", "NEW1_017", "EX1_062", "EX1_076"] {
                let actual = new.card(&id.into()).unwrap();
                let archived = source[id];
                if language == "zhCN" {
                    assert_eq!(
                        actual.name,
                        archived["name"].as_str().unwrap(),
                        "{language}/{id}"
                    );
                }
                assert_eq!(
                    (actual.cost, actual.attack, actual.health),
                    (
                        archived["cost"].as_u64().unwrap() as u8,
                        archived["attack"].as_u64().unwrap() as u8,
                        archived["health"].as_u64().unwrap() as u8
                    )
                );
            }
        }
        let parrot = new.card(&"NEW1_016".into()).unwrap();
        assert_eq!(
            (parrot.rarity, parrot.race),
            (Some(Rarity::Epic), Some(Race::Beast))
        );
        assert_eq!(parrot.effects, vec![EffectOp::DrawRandomPirateFromDeck]);
        let crab = new.card(&"NEW1_017".into()).unwrap();
        assert_eq!(
            (crab.rarity, crab.race),
            (Some(Rarity::Epic), Some(Race::Beast))
        );
        assert_eq!(
            crab.effects,
            vec![EffectOp::DestroyMurlocAndGainStats {
                attack: 2,
                health: 2
            }]
        );
        let targeting = crab.targeting.unwrap();
        assert_eq!(
            (targeting.kind, targeting.requirement),
            (TargetKind::Minion, TargetRequirement::IfAvailable)
        );
        let murk_eye = new.card(&"EX1_062".into()).unwrap();
        assert_eq!(
            (murk_eye.rarity, murk_eye.race),
            (Some(Rarity::Legendary), Some(Race::Murloc))
        );
        assert_eq!(murk_eye.keywords, vec![Keyword::Charge]);
        assert_eq!(murk_eye.murloc_other_attack_aura, 1);
        let summoner = new.card(&"EX1_076".into()).unwrap();
        assert_eq!(summoner.rarity, Some(Rarity::Rare));
        assert_eq!(summoner.first_minion_cost_discount, 1);
        assert_eq!(
            playable_classes("classic-4944-classes-v15"),
            Class::ALL.to_vec()
        );
        for class in Class::ALL {
            let old_deck = fixed_deck_for("classic-4944-classes-v14", class).unwrap();
            let deck = fixed_deck_for("classic-4944-classes-v15", class).unwrap();
            assert_eq!((old_deck.len(), deck.len()), (30, 30), "{class:?}");
            for (removed, added) in [
                ("EX1_508", "NEW1_016"),
                ("EX1_509", "NEW1_017"),
                ("EX1_507", "EX1_062"),
                ("EX1_103", "EX1_076"),
            ] {
                assert_eq!(
                    old_deck.iter().filter(|id| id.0 == removed).count(),
                    1,
                    "{class:?}/{removed}"
                );
                assert_eq!(
                    deck.iter().filter(|id| id.0 == added).count(),
                    1,
                    "{class:?}/{added}"
                );
                assert!(!deck.iter().any(|id| id.0 == removed));
            }
            for id in &deck {
                let card = new.card(id).expect("v15 preset card missing");
                assert!(
                    card.collectible && (card.class == Class::Neutral || card.class == class),
                    "{class:?}/{id:?}"
                );
            }
        }
    }
    #[test]
    fn classic_v79_freezes_v78_and_seats_five_tribal_minions() {
        use game_model::{EffectOp, Race, Rarity};
        for (bytes, expected) in [
            (
                include_bytes!("../../../content/cards/classic-4944-classes-v13.json").as_slice(),
                "e732cc268c24eaef489532d1a3d0c4eb0ed70ad809fa6ce00add8c20d6a858c8",
            ),
            (
                include_bytes!("../../../content/releases/classic-4944-classes-v13.json")
                    .as_slice(),
                "6c36165dd9a6009051da4b1770728e2f0bb4e81d462a661a2b19834321f79414",
            ),
            (
                include_bytes!("../../../content/sources/4944.enUS.cards.json").as_slice(),
                "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
            ),
            (
                include_bytes!("../../../content/sources/4944.zhCN.cards.json").as_slice(),
                "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
            ),
        ] {
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected);
        }
        let old = classic_classes_v13().unwrap();
        let new = classic_classes_v14().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (225, 230));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v78");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v79");
        for (id, race) in [
            ("EX1_506", Race::Murloc),
            ("EX1_506a", Race::Murloc),
            ("CS2_168", Race::Murloc),
            ("CS2_173", Race::Murloc),
            ("EX1_050", Race::Murloc),
            ("NEW1_018", Race::Pirate),
            ("CS2_146", Race::Pirate),
            ("NEW1_022", Race::Pirate),
            ("NEW1_025", Race::Pirate),
            ("NEW1_024", Race::Pirate),
        ] {
            assert_eq!(old.card(&id.into()).unwrap().race, None, "{id}");
            assert_eq!(new.card(&id.into()).unwrap().race, Some(race), "{id}");
        }
        for (id, card) in old.cards() {
            let mut expected = card.clone();
            expected.race = new.card(id).unwrap().race;
            if expected.race.is_some() {
                assert!(matches!(
                    id.0.as_str(),
                    "EX1_506"
                        | "EX1_506a"
                        | "CS2_168"
                        | "CS2_173"
                        | "EX1_050"
                        | "NEW1_018"
                        | "CS2_146"
                        | "NEW1_022"
                        | "NEW1_025"
                        | "NEW1_024"
                ));
            }
            assert_eq!(new.card(id), Some(&expected), "{id:?}");
        }
        for (id, stats, rarity, race, attack_aura, health_aura, friendly_only, trigger) in [
            (
                "EX1_508",
                (1, 1, 1),
                Rarity::Common,
                Race::Murloc,
                1,
                0,
                false,
                0,
            ),
            (
                "EX1_509",
                (1, 1, 2),
                Rarity::Rare,
                Race::Murloc,
                0,
                0,
                false,
                1,
            ),
            (
                "EX1_507",
                (3, 3, 3),
                Rarity::Epic,
                Race::Murloc,
                2,
                1,
                false,
                0,
            ),
            (
                "EX1_103",
                (3, 2, 3),
                Rarity::Rare,
                Race::Murloc,
                0,
                0,
                false,
                0,
            ),
            (
                "NEW1_027",
                (3, 3, 3),
                Rarity::Epic,
                Race::Pirate,
                1,
                1,
                true,
                0,
            ),
        ] {
            assert!(old.card(&id.into()).is_none(), "{id}");
            let card = new.card(&id.into()).unwrap();
            assert_eq!((card.cost, card.attack, card.health), stats, "{id}");
            assert_eq!((card.rarity, card.race), (Some(rarity), Some(race)), "{id}");
            assert_eq!(
                (card.class, card.kind, card.collectible),
                (Class::Neutral, game_model::CardKind::Minion, true),
                "{id}"
            );
            assert_eq!(
                (
                    card.race_other_attack_aura,
                    card.race_other_health_aura,
                    card.race_other_friendly_only,
                    card.murloc_summon_attack
                ),
                (attack_aura, health_aura, friendly_only, trigger),
                "{id}"
            );
            assert_eq!(
                card.effects,
                if id == "EX1_103" {
                    vec![EffectOp::BuffOtherMurlocsHealth { amount: 2 }]
                } else {
                    vec![]
                },
                "{id}"
            );
        }
        assert_eq!(
            playable_classes("classic-4944-classes-v14"),
            Class::ALL.to_vec()
        );
        for class in Class::ALL {
            let old_deck = fixed_deck_for("classic-4944-classes-v13", class).unwrap();
            let deck = fixed_deck_for("classic-4944-classes-v14", class).unwrap();
            assert_eq!((old_deck.len(), deck.len()), (30, 30), "{class:?}");
            for (removed, added) in [
                ("EX1_595", "EX1_508"),
                ("EX1_059", "EX1_509"),
                ("EX1_089", "EX1_507"),
                ("EX1_049", "EX1_103"),
                ("EX1_057", "NEW1_027"),
            ] {
                assert_eq!(
                    old_deck.iter().filter(|card| card.0 == removed).count(),
                    1,
                    "old {class:?}/{removed}"
                );
                assert_eq!(
                    deck.iter().filter(|card| card.0 == added).count(),
                    1,
                    "new {class:?}/{added}"
                );
                assert!(!deck.iter().any(|card| card.0 == removed));
            }
            for id in &deck {
                let card = new.card(id).expect("preset card missing from v14 catalog");
                assert!(
                    card.collectible && (card.class == Class::Neutral || card.class == class),
                    "{class:?}/{id:?}"
                );
            }
        }
    }
    #[test]
    fn opponent_choice_covers_every_playable_class_and_rejects_unknown() {
        assert_eq!(
            playable_classes("classic-4944-classes-v3"),
            Class::ALL.to_vec()
        );
        assert_eq!(
            playable_classes("gvg-7234-slice-v2"),
            vec![Class::Mage, Class::Warrior]
        );
        let mut seen: Vec<Class> = Vec::new();
        for roll in 0..90 {
            let class = choose_opponent("classic-4944-classes-v3", None, roll).unwrap();
            if !seen.contains(&class) {
                seen.push(class);
            }
        }
        assert_eq!(seen.len(), 9, "every class must be selectable by roll");
        assert_eq!(
            choose_opponent("classic-4944-classes-v3", Some(Class::Rogue), 0).unwrap(),
            Class::Rogue
        );
        assert!(choose_opponent("classic-4944-classes-v3", Some(Class::Neutral), 0).is_err());
        assert!(choose_opponent("gvg-7234-slice-v2", Some(Class::Rogue), 0).is_err());
        for class in playable_classes("classic-4944-classes-v3") {
            assert_eq!(
                fixed_deck_for("classic-4944-classes-v3", class)
                    .unwrap()
                    .len(),
                30,
                "{class:?}"
            );
        }
    }
    #[test]
    fn classic_v83_preserves_v82_and_adds_archive_backed_dreams_and_chords() {
        use game_model::{EffectOp, Keyword, Race, Rarity, TargetKind, TargetRequirement};
        for (bytes, expected) in [
            (
                include_bytes!("../../../content/cards/classic-4944-classes-v17.json").as_slice(),
                "0ec727b194a8dc5abb2fd28652e68d320e8e3a2f8032f12468160fd69531d815",
            ),
            (
                include_bytes!("../../../content/releases/classic-4944-classes-v17.json")
                    .as_slice(),
                "f02f10f421b20463d0292edf73718a26502cfd4622611ddb4ebcf77643d2d21c",
            ),
        ] {
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected);
        }
        let old = classic_classes_v17().unwrap();
        let new = classic_classes_v18().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (246, 257));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v82");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v83");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let ids = [
            "EX1_572",
            "DREAM_01",
            "DREAM_02",
            "DREAM_03",
            "DREAM_04",
            "DREAM_05",
            "PRO_001",
            "PRO_001a",
            "PRO_001b",
            "PRO_001c",
            "PRO_001at",
        ];
        for (lang, text) in [
            (
                "enUS",
                include_str!("../../../content/sources/4944.enUS.cards.json"),
            ),
            (
                "zhCN",
                include_str!("../../../content/sources/4944.zhCN.cards.json"),
            ),
        ] {
            let source: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
            let by_id: BTreeMap<&str, &serde_json::Value> = source
                .iter()
                .map(|card| (card["id"].as_str().unwrap(), card))
                .collect();
            for id in ids {
                let archived = by_id[id];
                let card = new.card(&id.into()).unwrap();
                if lang == "zhCN" {
                    assert_eq!(card.name, archived["name"].as_str().unwrap());
                }
                assert_eq!(card.cost, archived["cost"].as_u64().unwrap() as u8);
                assert_eq!(card.collectible, archived["collectible"] == true);
                assert_eq!(
                    card.rarity
                        .map(|rarity| format!("{rarity:?}").to_uppercase()),
                    archived["rarity"].as_str().map(str::to_owned)
                );
                assert_eq!(
                    card.race.map(|race| format!("{race:?}").to_uppercase()),
                    archived["race"].as_str().map(str::to_owned)
                );
                assert_eq!(
                    card.class,
                    if id.starts_with("DREAM_") {
                        Class::Dream
                    } else {
                        Class::Neutral
                    }
                );
            }
        }
        assert_eq!(
            new.card(&"EX1_572".into()).unwrap().rarity,
            Some(Rarity::Legendary)
        );
        assert_eq!(
            new.card(&"EX1_572".into()).unwrap().race,
            Some(Race::Dragon)
        );
        assert_eq!(
            new.card(&"DREAM_03".into()).unwrap().race,
            Some(Race::Dragon)
        );
        assert_eq!(
            new.card(&"PRO_001at".into()).unwrap().race,
            Some(Race::Murloc)
        );
        assert_eq!(
            new.card(&"DREAM_01".into()).unwrap().keywords,
            [Keyword::Elusive]
        );
        assert_eq!(
            new.card(&"EX1_572".into()).unwrap().end_of_turn,
            [EffectOp::CreateRandomDreamCard {
                cards: [
                    "DREAM_01".into(),
                    "DREAM_02".into(),
                    "DREAM_03".into(),
                    "DREAM_04".into(),
                    "DREAM_05".into()
                ]
            }]
        );
        assert_eq!(
            new.card(&"DREAM_02".into()).unwrap().effects,
            [EffectOp::DamageAllCharactersExceptCard {
                amount: 5,
                except: "EX1_572".into()
            }]
        );
        assert_eq!(
            new.card(&"DREAM_04".into()).unwrap().effects,
            [EffectOp::ReturnChosenMinionToOwnerHand]
        );
        assert_eq!(
            new.card(&"DREAM_05".into()).unwrap().effects,
            [EffectOp::NightmareChosenMinion {
                attack: 5,
                health: 5
            }]
        );
        assert_eq!(
            new.card(&"PRO_001".into()).unwrap().effects,
            [EffectOp::GiveBothPlayersRandomPowerChord {
                cards: ["PRO_001a".into(), "PRO_001b".into(), "PRO_001c".into()]
            }]
        );
        assert_eq!(
            new.card(&"PRO_001a".into()).unwrap().effects,
            [EffectOp::SummonRandomMurlocs {
                card: "PRO_001at".into(),
                min: 3,
                max: 5
            }]
        );
        assert_eq!(
            new.card(&"PRO_001b".into()).unwrap().effects,
            [EffectOp::DamageChosenAndDraw {
                amount: 4,
                count: 1
            }]
        );
        assert_eq!(
            new.card(&"PRO_001c".into()).unwrap().effects,
            [EffectOp::SummonRandomHordeChampion {
                cards: [
                    "CS2_121".into(),
                    "EX1_021".into(),
                    "EX1_023".into(),
                    "EX1_110".into(),
                    "EX1_390".into(),
                    "CS2_179".into()
                ]
            }]
        );
        for id in ["DREAM_04", "DREAM_05", "PRO_001b"] {
            let targeting = new.card(&id.into()).unwrap().targeting.unwrap();
            assert_eq!(targeting.requirement, TargetRequirement::Required);
            assert_eq!(
                targeting.kind,
                if id == "PRO_001b" {
                    TargetKind::Character
                } else {
                    TargetKind::Minion
                }
            );
        }
        for class in Class::ALL {
            let previous = fixed_deck_for("classic-4944-classes-v17", class).unwrap();
            let current = fixed_deck_for("classic-4944-classes-v18", class).unwrap();
            assert_eq!((previous.len(), current.len()), (30, 30));
            for (removed, added) in [("EX1_564", "EX1_572"), ("EX1_112", "PRO_001")] {
                assert_eq!(previous.iter().filter(|id| id.0 == removed).count(), 1);
                assert_eq!(current.iter().filter(|id| id.0 == added).count(), 1);
                assert!(!current.iter().any(|id| id.0 == removed));
            }
            for id in &current {
                let card = new.card(id).unwrap();
                assert!(card.collectible && (card.class == Class::Neutral || card.class == class));
            }
        }
    }

    #[test]
    fn classic_v84_preserves_v83_and_adds_four_archive_backed_druid_spells() {
        use game_model::{CardKind, EffectOp, EffectTarget, TargetKind, TargetRequirement};
        let old = classic_classes_v18().unwrap();
        let new = classic_classes_v19().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (257, 261));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v83");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v83");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let ids = ["CS2_005", "CS2_007", "CS2_008", "EX1_169"];
        for (lang, text) in [
            (
                "enUS",
                include_str!("../../../content/sources/4944.enUS.cards.json"),
            ),
            (
                "zhCN",
                include_str!("../../../content/sources/4944.zhCN.cards.json"),
            ),
        ] {
            let source: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
            let by_id: BTreeMap<&str, &serde_json::Value> = source
                .iter()
                .map(|card| (card["id"].as_str().unwrap(), card))
                .collect();
            assert!(!by_id.contains_key("CS2_006"));
            for id in ids {
                let archived = by_id[id];
                let card = new.card(&id.into()).unwrap();
                if lang == "zhCN" {
                    assert_eq!(card.name, archived["name"].as_str().unwrap());
                }
                assert_eq!(card.cost, archived["cost"].as_u64().unwrap() as u8);
                assert_eq!(card.class, Class::Druid);
                assert!(card.collectible);
                assert_eq!(card.kind, CardKind::Spell);
                assert_eq!(
                    card.rarity
                        .map(|rarity| format!("{rarity:?}").to_uppercase()),
                    archived["rarity"].as_str().map(str::to_owned)
                );
                assert_eq!(card.race, None);
                assert_eq!(archived["playerClass"].as_str(), Some("DRUID"));
            }
        }
        assert_eq!(
            new.card(&"CS2_005".into()).unwrap().effects,
            [
                EffectOp::GainHeroAttackThisTurn { amount: 2 },
                EffectOp::Armor { amount: 2 }
            ]
        );
        assert_eq!(
            new.card(&"CS2_007".into()).unwrap().effects,
            [EffectOp::Heal {
                amount: 8,
                target: EffectTarget::Chosen
            }]
        );
        assert_eq!(
            new.card(&"CS2_008".into()).unwrap().effects,
            [EffectOp::Damage {
                amount: 1,
                target: EffectTarget::Chosen
            }]
        );
        assert_eq!(
            new.card(&"EX1_169".into()).unwrap().effects,
            [EffectOp::TemporaryMana { amount: 2 }]
        );
        for id in ["CS2_007", "CS2_008"] {
            let targeting = new.card(&id.into()).unwrap().targeting.unwrap();
            assert_eq!(targeting.kind, TargetKind::Character);
            assert_eq!(targeting.requirement, TargetRequirement::Required);
        }
        for class in Class::ALL {
            let previous = fixed_deck_for("classic-4944-classes-v18", class).unwrap();
            let current = fixed_deck_for("classic-4944-classes-v19", class).unwrap();
            assert_eq!((previous.len(), current.len()), (30, 30));
            if class == Class::Druid {
                for id in ids {
                    assert_eq!(current.iter().filter(|c| c.0 == id).count(), 1, "{id}");
                }
                for id in ["CS2_131", "CS2_150"] {
                    assert_eq!(previous.iter().filter(|c| c.0 == id).count(), 2);
                    assert_eq!(current.iter().filter(|c| c.0 == id).count(), 1);
                }
                for id in ["CS1_042", "CS2_179"] {
                    assert_eq!(previous.iter().filter(|c| c.0 == id).count(), 1);
                    assert!(!current.iter().any(|c| c.0 == id));
                }
            } else {
                assert_eq!(previous, current, "{class:?}");
            }
        }
    }

    #[test]
    fn classic_v85_preserves_v84_and_adds_three_archive_backed_druid_spells() {
        use game_model::{CardKind, EffectOp, TargetKind, TargetRequirement};
        let old = classic_classes_v19().unwrap();
        let new = classic_classes_v20().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (261, 264));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v83");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v84");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let ids = ["CS2_009", "CS2_013", "EX1_161"];
        for (lang, text) in [
            (
                "enUS",
                include_str!("../../../content/sources/4944.enUS.cards.json"),
            ),
            (
                "zhCN",
                include_str!("../../../content/sources/4944.zhCN.cards.json"),
            ),
        ] {
            let source: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
            let by_id: BTreeMap<&str, &serde_json::Value> = source
                .iter()
                .map(|card| (card["id"].as_str().unwrap(), card))
                .collect();
            for id in ids {
                let archived = by_id[id];
                let card = new.card(&id.into()).unwrap();
                if lang == "zhCN" {
                    assert_eq!(card.name, archived["name"].as_str().unwrap());
                }
                assert_eq!(card.cost, archived["cost"].as_u64().unwrap() as u8);
                assert_eq!(card.class, Class::Druid);
                assert!(card.collectible);
                assert_eq!(card.kind, CardKind::Spell);
                assert_eq!(
                    card.rarity
                        .map(|rarity| format!("{rarity:?}").to_uppercase()),
                    archived["rarity"].as_str().map(str::to_owned)
                );
                assert_eq!(archived["playerClass"].as_str(), Some("DRUID"));
            }
        }
        assert_eq!(
            new.card(&"CS2_009".into()).unwrap().effects,
            [EffectOp::BuffChosenMinionAndTaunt {
                attack: 2,
                health: 2
            }]
        );
        assert_eq!(
            new.card(&"CS2_013".into()).unwrap().effects,
            [EffectOp::GainManaCrystal]
        );
        assert_eq!(
            new.card(&"EX1_161".into()).unwrap().effects,
            [EffectOp::DestroyChosenMinionOpponentDraws { count: 2 }]
        );
        for id in ["CS2_009", "EX1_161"] {
            let targeting = new.card(&id.into()).unwrap().targeting.unwrap();
            assert_eq!(targeting.kind, TargetKind::Minion);
            assert_eq!(targeting.requirement, TargetRequirement::Required);
        }
        assert!(!new.card(&"CS2_006".into()).is_some());
        for class in Class::ALL {
            let previous = fixed_deck_for("classic-4944-classes-v19", class).unwrap();
            let current = fixed_deck_for("classic-4944-classes-v20", class).unwrap();
            assert_eq!((previous.len(), current.len()), (30, 30));
            if class == Class::Druid {
                for id in ids {
                    assert_eq!(current.iter().filter(|c| c.0 == id).count(), 1, "{id}");
                }
                for id in ["CS2_189", "EX1_011"] {
                    assert_eq!(previous.iter().filter(|c| c.0 == id).count(), 1);
                    assert!(!current.iter().any(|c| c.0 == id));
                }
                assert_eq!(previous.iter().filter(|c| c.0 == "CS2_150").count(), 1);
                assert!(!current.iter().any(|c| c.0 == "CS2_150"));
            } else {
                assert_eq!(previous, current, "{class:?}");
            }
        }
    }

    #[test]
    fn classic_v86_preserves_v85_and_adds_bite_and_savage_roar() {
        use game_model::{CardKind, EffectOp, TargetKind};
        let old = classic_classes_v20().unwrap();
        let new = classic_classes_v21().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (264, 266));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v84");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v85");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let ids = ["EX1_570", "CS2_011"];
        for (lang, text) in [
            (
                "enUS",
                include_str!("../../../content/sources/4944.enUS.cards.json"),
            ),
            (
                "zhCN",
                include_str!("../../../content/sources/4944.zhCN.cards.json"),
            ),
        ] {
            let source: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
            let by_id: BTreeMap<&str, &serde_json::Value> = source
                .iter()
                .map(|card| (card["id"].as_str().unwrap(), card))
                .collect();
            for id in ids {
                let archived = by_id[id];
                let card = new.card(&id.into()).unwrap();
                if lang == "zhCN" {
                    assert_eq!(card.name, archived["name"].as_str().unwrap());
                }
                assert_eq!(card.cost, archived["cost"].as_u64().unwrap() as u8);
                assert_eq!(card.class, Class::Druid);
                assert!(card.collectible);
                assert_eq!(card.kind, CardKind::Spell);
                assert_eq!(
                    card.rarity
                        .map(|rarity| format!("{rarity:?}").to_uppercase()),
                    archived["rarity"].as_str().map(str::to_owned)
                );
                assert_eq!(archived["playerClass"].as_str(), Some("DRUID"));
                assert!(card.targeting.is_none());
            }
        }
        assert_eq!(
            new.card(&"EX1_570".into()).unwrap().effects,
            [
                EffectOp::GainHeroAttackThisTurn { amount: 4 },
                EffectOp::Armor { amount: 4 }
            ]
        );
        assert_eq!(
            new.card(&"CS2_011".into()).unwrap().effects,
            [EffectOp::BuffCharactersThisTurn { attack: 2 }]
        );
        assert_eq!(TargetKind::Character as u8, TargetKind::Character as u8);
        for class in Class::ALL {
            let previous = fixed_deck_for("classic-4944-classes-v20", class).unwrap();
            let current = fixed_deck_for("classic-4944-classes-v21", class).unwrap();
            assert_eq!((previous.len(), current.len()), (30, 30));
            if class == Class::Druid {
                for id in ids {
                    assert_eq!(current.iter().filter(|c| c.0 == id).count(), 1, "{id}");
                }
                for id in ["CS2_131", "NEW1_021"] {
                    assert!(previous.iter().any(|c| c.0 == id));
                    assert!(!current.iter().any(|c| c.0 == id));
                }
            } else {
                assert_eq!(previous, current, "{class:?}");
            }
        }
    }

    #[test]
    fn preset_decks_are_thirty_legal_class_cards_from_the_current_catalog() {
        use game_model::Rarity;
        let content = classic_classes().unwrap();
        let decks = preset_decks().unwrap();
        assert_eq!(decks.len(), 4);
        let mut ids = std::collections::BTreeSet::new();
        for deck in &decks {
            assert!(ids.insert(deck.id.clone()), "duplicate preset id");
            assert!(!deck.name.trim().is_empty());
            assert_eq!(deck.cards.len(), 30, "{}", deck.id);
            let mut counts = BTreeMap::new();
            for id in &deck.cards {
                let card = content
                    .card(id)
                    .unwrap_or_else(|| panic!("{}: {id:?}", deck.id));
                assert!(card.collectible, "{}: {id:?} not collectible", deck.id);
                assert!(
                    card.class == Class::Neutral || card.class == deck.class,
                    "{}: {id:?} wrong class",
                    deck.id
                );
                let count = counts.entry(id.clone()).or_insert(0u8);
                *count += 1;
                let limit = if card.rarity == Some(Rarity::Legendary) {
                    1
                } else {
                    2
                };
                assert!(*count <= limit, "{}: too many {id:?}", deck.id);
            }
            assert!(matches!(deck.class, Class::Warrior | Class::Mage));
        }
    }

    #[test]
    fn classic_v25_adds_swipe_without_changing_v24_cards_or_other_decks() {
        use game_model::{CardKind, EffectOp, Rarity, TargetKind, TargetRequirement, Targeting};
        let old = classic_classes_v24().unwrap();
        let new = classic_classes_v25().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (270, 271));
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v88");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let card = new.card(&"CS2_012".into()).unwrap();
        assert_eq!(
            (card.class, card.kind, card.cost, card.rarity),
            (Class::Druid, CardKind::Spell, 4, Some(Rarity::Common))
        );
        assert!(card.collectible);
        assert_eq!(
            card.effects,
            [EffectOp::SwipeEnemyCharacters {
                primary: 4,
                others: 1
            }]
        );
        assert_eq!(
            card.targeting,
            Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required
            })
        );
        for class in Class::ALL {
            let before = fixed_deck_for("classic-4944-classes-v24", class).unwrap();
            let after = fixed_deck_for("classic-4944-classes-v25", class).unwrap();
            assert_eq!(after.len(), 30);
            if class == Class::Druid {
                assert!(before.iter().any(|c| c.0 == "CS2_013"));
                assert!(after.iter().any(|c| c.0 == "CS2_012"));
                assert!(after.iter().any(|c| c.0 == "EX1_578"));
            } else {
                assert_eq!(before, after);
            }
        }
    }

    #[test]
    fn classic_v26_adds_choose_one_branches_without_changing_v25() {
        use game_model::{
            CardKind, ChoiceBranch, EffectOp, EffectTarget, Rarity, TargetKind, TargetRequirement,
            Targeting,
        };
        let old = classic_classes_v25().unwrap();
        // v26 is now an older release; this batch's newest catalog is pinned
        // separately in classic_v27_adds_character_branches_without_changing_v26.
        let new = classic_classes_v26().unwrap();
        assert_eq!(
            (old.cards().len(), new.cards().len()),
            (271, 273),
            "v26 adds exactly the two Choose One spells"
        );
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v88");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v89");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let minion = Some(Targeting {
            kind: TargetKind::Minion,
            requirement: TargetRequirement::Required,
        });
        let wrath = new.card(&"EX1_154".into()).unwrap();
        assert_eq!(
            (wrath.class, wrath.kind, wrath.cost, wrath.rarity),
            (Class::Druid, CardKind::Spell, 2, Some(Rarity::Common))
        );
        assert!(wrath.collectible);
        assert!(wrath.effects.is_empty() && wrath.targeting.is_none());
        assert_eq!(
            wrath.choices,
            [
                ChoiceBranch {
                    id: "EX1_154a".into(),
                    targeting: minion,
                    effects: vec![EffectOp::Damage {
                        amount: 3,
                        target: EffectTarget::Chosen
                    }],
                },
                ChoiceBranch {
                    id: "EX1_154b".into(),
                    targeting: minion,
                    effects: vec![
                        EffectOp::Damage {
                            amount: 1,
                            target: EffectTarget::Chosen
                        },
                        EffectOp::Draw { count: 1 }
                    ],
                },
            ]
        );
        let nourish = new.card(&"EX1_164".into()).unwrap();
        assert_eq!(
            (nourish.class, nourish.kind, nourish.cost, nourish.rarity),
            (Class::Druid, CardKind::Spell, 5, Some(Rarity::Rare))
        );
        assert!(nourish.collectible);
        assert!(nourish.effects.is_empty() && nourish.targeting.is_none());
        assert_eq!(
            nourish.choices,
            [
                ChoiceBranch {
                    id: "EX1_164a".into(),
                    targeting: None,
                    effects: vec![EffectOp::GainTwoManaCrystals],
                },
                ChoiceBranch {
                    id: "EX1_164b".into(),
                    targeting: None,
                    effects: vec![EffectOp::Draw { count: 3 }],
                },
            ]
        );
        // Archive branches are internal options: never cards, never collectible,
        // never selectable from any deck rule list.
        for branch in ["EX1_154a", "EX1_154b", "EX1_164a", "EX1_164b"] {
            let id: CardId = branch.into();
            assert!(new.card(&id).is_none(), "{branch} must not be a card");
        }
        for class in Class::ALL {
            let before = fixed_deck_for("classic-4944-classes-v25", class).unwrap();
            let after = fixed_deck_for("classic-4944-classes-v26", class).unwrap();
            assert_eq!(after.len(), 30);
            if class == Class::Druid {
                assert!(!before.iter().any(|c| c.0 == "EX1_154" || c.0 == "EX1_164"));
                assert!(after.iter().any(|c| c.0 == "EX1_154"));
                assert!(after.iter().any(|c| c.0 == "EX1_164"));
            } else {
                assert_eq!(before, after);
            }
        }
    }

    #[test]
    fn classic_v27_adds_character_branches_without_changing_v26() {
        use game_model::{
            CardKind, ChoiceBranch, EffectOp, EffectTarget, MinionScope, Rarity, TargetKind,
            TargetRequirement, Targeting,
        };
        let old = classic_classes_v26().unwrap();
        let new = classic_classes_v27().unwrap();
        assert_eq!(
            (old.cards().len(), new.cards().len()),
            (273, 275),
            "v27 adds exactly Starfall and Keeper of the Grove"
        );
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v89");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v90");
        assert_eq!(new.identity().release_id, "classic-4944-classes-v27");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let minion = Some(Targeting {
            kind: TargetKind::Minion,
            requirement: TargetRequirement::Required,
        });
        let character = Some(Targeting {
            kind: TargetKind::Character,
            requirement: TargetRequirement::Required,
        });
        // Starfall: the archive numbers the sweep as *a* although the printed
        // text lists the five-damage clause first.
        let starfall = new.card(&"NEW1_007".into()).unwrap();
        assert_eq!(
            (
                starfall.class,
                starfall.kind,
                starfall.cost,
                starfall.rarity
            ),
            (Class::Druid, CardKind::Spell, 5, Some(Rarity::Rare))
        );
        assert!(starfall.collectible);
        assert!(starfall.effects.is_empty() && starfall.targeting.is_none());
        assert_eq!(
            starfall.choices,
            [
                ChoiceBranch {
                    id: "NEW1_007a".into(),
                    targeting: None,
                    effects: vec![EffectOp::DamageMinions {
                        amount: 2,
                        scope: MinionScope::Enemy
                    }],
                },
                ChoiceBranch {
                    id: "NEW1_007b".into(),
                    targeting: minion,
                    effects: vec![EffectOp::Damage {
                        amount: 5,
                        target: EffectTarget::Chosen
                    }],
                },
            ]
        );
        // Keeper of the Grove: a minion whose first archived branch hits any
        // character and whose second one silences a minion.
        let keeper = new.card(&"EX1_166".into()).unwrap();
        assert_eq!(
            (
                keeper.class,
                keeper.kind,
                keeper.cost,
                keeper.attack,
                keeper.health,
                keeper.rarity,
            ),
            (Class::Druid, CardKind::Minion, 4, 2, 4, Some(Rarity::Rare))
        );
        assert!(keeper.collectible);
        assert!(keeper.effects.is_empty() && keeper.targeting.is_none());
        assert!(keeper.keywords.is_empty() && keeper.race.is_none());
        assert_eq!(
            keeper.choices,
            [
                ChoiceBranch {
                    id: "EX1_166a".into(),
                    targeting: character,
                    effects: vec![EffectOp::Damage {
                        amount: 2,
                        target: EffectTarget::Chosen
                    }],
                },
                ChoiceBranch {
                    id: "EX1_166b".into(),
                    targeting: minion,
                    effects: vec![EffectOp::Silence],
                },
            ]
        );
        // Archive branches are internal options: never cards, never collectible,
        // never selectable from any deck rule list.
        for branch in ["NEW1_007a", "NEW1_007b", "EX1_166a", "EX1_166b"] {
            let id: CardId = branch.into();
            assert!(new.card(&id).is_none(), "{branch} must not be a card");
        }
        let druid: Vec<_> = new
            .cards()
            .values()
            .filter(|c| c.class == Class::Druid && c.collectible)
            .map(|c| c.id.0.clone())
            .collect();
        assert_eq!(druid.len(), 17, "Druid reaches 17 of 25 collectibles");
        for class in Class::ALL {
            let before = fixed_deck_for("classic-4944-classes-v26", class).unwrap();
            let after = fixed_deck_for("classic-4944-classes-v27", class).unwrap();
            assert_eq!(after.len(), 30);
            if class == Class::Druid {
                assert!(!before.iter().any(|c| c.0 == "NEW1_007" || c.0 == "EX1_166"));
                assert!(after.iter().any(|c| c.0 == "NEW1_007"));
                assert!(after.iter().any(|c| c.0 == "EX1_166"));
            } else {
                assert_eq!(before, after);
            }
        }
        // The v26 branches stay valid at level 99, and a v89 manifest cannot
        // admit the v27 shapes.
        let mut manifest = new.manifest().clone();
        manifest.ruleset_id = "classic-slice-rules-v89".into();
        let error =
            game_model::ContentCatalog::checked_parts(manifest, new.cards().clone(), "test".into())
                .unwrap_err();
        assert_eq!(error, "invalid Choose One branch metadata");
    }

    #[test]
    fn classic_v29_is_exact_frozen_addition_with_nonconstructible_forms() {
        use game_model::{CardKind, Class, EffectOp, Keyword, Rarity};
        let old = classic_classes_v28().unwrap();
        let new = classic_classes_v29().unwrap();
        assert_eq!(new.cards().len(), 283);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v92");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "v28 drift: {id:?}");
        }
        let claw = new.card(&"EX1_165".into()).unwrap();
        assert_eq!(
            (
                claw.cost,
                claw.attack,
                claw.health,
                claw.rarity,
                claw.collectible
            ),
            (5, 4, 4, Some(Rarity::Common), true)
        );
        assert_eq!(
            claw.choices
                .iter()
                .map(|b| b.id.0.as_str())
                .collect::<Vec<_>>(),
            ["EX1_165a", "EX1_165b"]
        );
        assert!(claw
            .choices
            .iter()
            .all(|b| b.effects.is_empty() && b.targeting.is_none()));
        for (id, hp, keyword) in [
            ("EX1_165t1", 4, Keyword::Charge),
            ("EX1_165t2", 6, Keyword::Taunt),
        ] {
            let form = new.card(&id.into()).unwrap();
            assert_eq!(
                (
                    form.kind,
                    form.cost,
                    form.attack,
                    form.health,
                    form.rarity,
                    form.collectible
                ),
                (CardKind::Minion, 5, 4, hp, Some(Rarity::Common), false)
            );
            assert_eq!(form.keywords, [keyword]);
            assert!(form.effects.is_empty());
        }
        let ancient = new.card(&"EX1_178".into()).unwrap();
        assert_eq!(
            (
                ancient.cost,
                ancient.attack,
                ancient.health,
                ancient.rarity,
                ancient.collectible
            ),
            (7, 5, 5, Some(Rarity::Epic), true)
        );
        assert_eq!(ancient.choices[0].id.0, "EX1_178a");
        assert_eq!(
            ancient.choices[0].effects,
            [EffectOp::ChooseOneSelfBuff {
                attack: 0,
                health: 5,
                taunt: true
            }]
        );
        assert_eq!(ancient.choices[1].id.0, "EX1_178b");
        assert_eq!(
            ancient.choices[1].effects,
            [EffectOp::ChooseOneSelfBuff {
                attack: 5,
                health: 0,
                taunt: false
            }]
        );
        for id in ["EX1_165a", "EX1_165b", "EX1_178a", "EX1_178b"] {
            assert!(new.card(&id.into()).is_none());
        }
        assert_eq!(
            new.cards()
                .values()
                .filter(|c| c.class == Class::Druid && c.collectible)
                .count(),
            22
        );
        for class in Class::ALL {
            let before = fixed_deck_for("classic-4944-classes-v28", class).unwrap();
            let after = fixed_deck_for("classic-4944-classes-v29", class).unwrap();
            assert_eq!(after.len(), 30);
            if class == Class::Druid {
                assert!(after.iter().any(|id| id.0 == "EX1_165"));
                assert!(after.iter().any(|id| id.0 == "EX1_178"));
            } else {
                assert_eq!(after, before);
            }
        }
        let mut wrong = new.cards().clone();
        wrong.get_mut(&"EX1_178".into()).unwrap().choices.swap(0, 1);
        assert_eq!(
            game_model::ContentCatalog::checked_parts(new.manifest().clone(), wrong, "test".into())
                .unwrap_err(),
            "invalid Choose One branch metadata"
        );
    }

    #[test]
    fn classic_v28_is_frozen_addition_with_exact_archive_branches_and_decks() {
        use game_model::{
            CardKind, Class, EffectOp, EffectTarget, Race, Rarity, TargetKind, TargetRequirement,
            Targeting,
        };
        let old = classic_classes_v27().unwrap();
        let new = classic_classes_v28().unwrap();
        assert_eq!(new.cards().len(), 279);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v91");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "v27 card {id:?} drifted");
        }
        let minion = Some(Targeting {
            kind: TargetKind::Minion,
            requirement: TargetRequirement::Required,
        });
        let character = Some(Targeting {
            kind: TargetKind::Character,
            requirement: TargetRequirement::Required,
        });
        let power = new.card(&"EX1_160".into()).unwrap();
        assert_eq!(
            (power.cost, power.kind, power.rarity),
            (2, CardKind::Spell, Some(Rarity::Common))
        );
        assert_eq!(
            (
                power.choices[0].id.0.as_str(),
                power.choices[1].id.0.as_str()
            ),
            ("EX1_160a", "EX1_160b")
        );
        assert_eq!(
            power.choices[0].effects,
            [EffectOp::SummonToken {
                card: "EX1_160t".into(),
                count: 1
            }]
        );
        assert_eq!(
            power.choices[1].effects,
            [EffectOp::BuffFriendlyMinions {
                attack: 1,
                health: 1
            }]
        );
        let token = new.card(&"EX1_160t".into()).unwrap();
        assert_eq!(
            (
                token.class,
                token.kind,
                token.cost,
                token.attack,
                token.health,
                token.race,
                token.collectible
            ),
            (
                Class::Druid,
                CardKind::Minion,
                2,
                3,
                2,
                Some(Race::Beast),
                false
            )
        );
        let mark = new.card(&"EX1_155".into()).unwrap();
        assert_eq!((mark.cost, mark.rarity), (3, Some(Rarity::Common)));
        assert_eq!(mark.choices[0].targeting, minion);
        assert_eq!(mark.choices[1].targeting, minion);
        assert_eq!(
            mark.choices[0].effects,
            [EffectOp::BuffAnyMinion {
                attack: 4,
                health: 0
            }]
        );
        assert_eq!(
            mark.choices[1].effects,
            [EffectOp::BuffChosenMinionAndTaunt {
                attack: 0,
                health: 4
            }]
        );
        let lore = new.card(&"NEW1_008".into()).unwrap();
        assert_eq!(
            (lore.cost, lore.kind, lore.attack, lore.health, lore.rarity),
            (7, CardKind::Minion, 5, 5, Some(Rarity::Epic))
        );
        assert_eq!(lore.choices[0].effects, [EffectOp::Draw { count: 2 }]);
        assert_eq!(lore.choices[1].targeting, character);
        assert_eq!(
            lore.choices[1].effects,
            [EffectOp::Heal {
                amount: 5,
                target: EffectTarget::Chosen
            }]
        );
        for id in [
            "EX1_160a",
            "EX1_160b",
            "EX1_155a",
            "EX1_155b",
            "NEW1_008a",
            "NEW1_008b",
        ] {
            assert!(new.card(&id.into()).is_none());
        }
        assert_eq!(
            new.cards()
                .values()
                .filter(|c| c.collectible && c.class == Class::Druid)
                .count(),
            20
        );
        for class in Class::ALL {
            let before = fixed_deck_for("classic-4944-classes-v27", class).unwrap();
            let after = fixed_deck_for("classic-4944-classes-v28", class).unwrap();
            assert_eq!(after.len(), 30);
            if class == Class::Druid {
                for id in ["EX1_160", "EX1_155", "NEW1_008"] {
                    assert!(after.iter().any(|c| c.0 == id));
                }
            } else {
                assert_eq!(after, before);
            }
        }
        let mut forged = new.cards().clone();
        forged.get_mut(&"EX1_160".into()).unwrap().choices[1].effects =
            [EffectOp::Draw { count: 2 }].to_vec();
        assert_eq!(
            game_model::ContentCatalog::checked_parts(
                new.manifest().clone(),
                forged,
                "test".into()
            )
            .unwrap_err(),
            "invalid Choose One branch metadata"
        );
    }

    #[test]
    fn classic_v24_adds_savagery_without_changing_v23_cards_or_other_decks() {
        use game_model::{CardKind, EffectOp, Rarity, TargetKind, TargetRequirement, Targeting};
        let old = classic_classes_v23().unwrap();
        let new = classic_classes_v24().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (269, 270));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v86");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v87");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let card = new.card(&"EX1_578".into()).unwrap();
        assert_eq!(
            (card.class, card.kind, card.cost, card.rarity),
            (Class::Druid, CardKind::Spell, 1, Some(Rarity::Rare))
        );
        assert!(card.collectible);
        assert_eq!(card.effects, [EffectOp::DamageEqualToHeroAttack]);
        assert_eq!(
            card.targeting,
            Some(Targeting {
                kind: TargetKind::Minion,
                requirement: TargetRequirement::Required
            })
        );
        for class in Class::ALL {
            let before = fixed_deck_for("classic-4944-classes-v23", class).unwrap();
            let after = fixed_deck_for("classic-4944-classes-v24", class).unwrap();
            assert_eq!(after.len(), 30);
            if class == Class::Druid {
                assert_eq!(before.iter().filter(|c| c.0 == "CS2_008").count(), 1);
                assert!(after.iter().any(|c| c.0 == "EX1_578"));
            } else {
                assert_eq!(before, after);
            }
        }
    }

    #[test]
    fn classic_v23_adds_two_archive_backed_druid_cards_without_revising_v22() {
        use game_model::{
            CardKind, EffectOp, Keyword, Rarity, TargetKind, TargetRequirement, Targeting,
        };
        let old = classic_classes_v22().unwrap();
        let new = classic_classes_v23().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (267, 269));
        assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        for id in ["CS2_232", "EX1_173"] {
            assert!(old.card(&id.into()).is_none());
            let card = new.card(&id.into()).unwrap();
            assert!(card.collectible);
            assert_eq!(card.class, Class::Druid);
            assert_eq!(card.rarity, Some(Rarity::Common));
        }
        let protector = new.card(&"CS2_232".into()).unwrap();
        assert_eq!(
            (
                protector.kind,
                protector.cost,
                protector.attack,
                protector.health
            ),
            (CardKind::Minion, 8, 8, 8)
        );
        assert_eq!(protector.keywords, vec![Keyword::Taunt]);
        assert!(protector.effects.is_empty());
        let starfire = new.card(&"EX1_173".into()).unwrap();
        assert_eq!((starfire.kind, starfire.cost), (CardKind::Spell, 6));
        assert_eq!(
            starfire.effects,
            [
                EffectOp::Damage {
                    amount: 5,
                    target: game_model::EffectTarget::Chosen
                },
                EffectOp::Draw { count: 1 }
            ]
        );
        assert_eq!(
            starfire.targeting,
            Some(Targeting {
                kind: TargetKind::Character,
                requirement: TargetRequirement::Required
            })
        );
        for class in Class::ALL {
            let before = fixed_deck_for("classic-4944-classes-v22", class).unwrap();
            let after = fixed_deck_for("classic-4944-classes-v23", class).unwrap();
            assert_eq!(after.len(), 30);
            if class == Class::Druid {
                assert!(after.iter().any(|c| c.0 == "CS2_232"));
                assert!(after.iter().any(|c| c.0 == "EX1_173"));
            } else {
                assert_eq!(before, after, "{class:?}");
            }
        }
    }

    #[test]
    fn classic_v87_adds_archive_backed_nozdormu_without_touching_old_decks() {
        use game_model::{CardKind, Race, Rarity};
        let old = classic_classes_v21().unwrap();
        let new = classic_classes_v22().unwrap();
        assert_eq!((old.cards().len(), new.cards().len()), (266, 267));
        assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v85");
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v86");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card), "{id:?}");
        }
        let nozdormu = new.card(&"EX1_560".into()).unwrap();
        assert_eq!((nozdormu.cost, nozdormu.attack, nozdormu.health), (9, 8, 8));
        assert_eq!(nozdormu.kind, CardKind::Minion);
        assert_eq!(nozdormu.race, Some(Race::Dragon));
        assert_eq!(nozdormu.rarity, Some(Rarity::Legendary));
        assert!(nozdormu.collectible);
        assert!(nozdormu.effects.is_empty() && nozdormu.keywords.is_empty());
        for (lang, text) in [
            (
                "enUS",
                include_str!("../../../content/sources/4944.enUS.cards.json"),
            ),
            (
                "zhCN",
                include_str!("../../../content/sources/4944.zhCN.cards.json"),
            ),
        ] {
            let source: Vec<serde_json::Value> = serde_json::from_str(text).unwrap();
            let archived = source
                .iter()
                .find(|card| card["id"] == "EX1_560")
                .expect("archive Nozdormu");
            if lang == "zhCN" {
                assert_eq!(nozdormu.name, archived["name"].as_str().unwrap());
            }
            assert_eq!(archived["playerClass"].as_str(), None);
            assert_eq!(archived["race"].as_str(), Some("DRAGON"));
        }
        for class in Class::ALL {
            assert_eq!(
                fixed_deck_for("classic-4944-classes-v21", class).unwrap(),
                fixed_deck_for("classic-4944-classes-v22", class).unwrap(),
                "{class:?}"
            );
        }
    }

    #[test]
    fn gvg_shredder_revision_keeps_old_replays_and_only_adds_an_era_legal_card() {
        let legacy = gvg_slice().unwrap();
        let current = gvg_shredder().unwrap();
        let classic = classic_classes().unwrap();
        let tgt = tgt_random_summon().unwrap();
        assert_eq!((legacy.cards().len(), current.cards().len()), (68, 69));
        assert_eq!(legacy.identity().ruleset_id, "gvg-slice-rules-v1");
        assert_eq!(current.identity().ruleset_id, "gvg-slice-rules-v2");
        assert_eq!(current.manifest().historical_patch, "2.0.0.7234");
        assert!(legacy.card(&"GVG_096".into()).is_none());
        assert!(classic.card(&"GVG_096".into()).is_none());
        for (id, card) in legacy.cards() {
            assert_eq!(current.card(id), Some(card), "{id:?}");
        }
        let shredder = current.card(&"GVG_096".into()).unwrap();
        assert_eq!(Some(shredder), tgt.card(&"GVG_096".into()));
        assert_eq!((shredder.cost, shredder.attack, shredder.health), (4, 4, 3));
        for class in [Class::Mage, Class::Warrior] {
            let old = fixed_deck_for("gvg-7234-slice-v1", class).unwrap();
            let new = fixed_deck_for("gvg-7234-slice-v2", class).unwrap();
            assert_eq!((old.len(), new.len()), (30, 30));
            assert_eq!(old.iter().filter(|c| c.0 == "GVG_096").count(), 0);
            assert_eq!(new.iter().filter(|c| c.0 == "GVG_096").count(), 2);
            assert_eq!(old.iter().filter(|c| c.0 == "GVG_071").count(), 2);
            assert_eq!(new.iter().filter(|c| c.0 == "GVG_071").count(), 0);
            assert_eq!(new.iter().filter(|c| c.0.starts_with("AT_")).count(), 0);
        }
    }
    #[test]
    fn tgt_snapshot_has_its_own_identity_and_reuses_verified_unchanged_revisions() {
        let old = classic_random_destroy().unwrap();
        let new = tgt_slice().unwrap();
        assert_eq!(
            (
                new.cards().len(),
                new.cards().values().filter(|c| c.collectible).count()
            ),
            (68, 65)
        );
        assert_eq!(new.manifest().historical_patch, "3.0.0.9786");
        assert_eq!(new.manifest().date, "2015-08-24");
        assert_eq!(new.identity().ruleset_id, "tgt-slice-rules-v1");
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        for (id, cost, attack, health) in [
            ("AT_087", 3, 2, 1),
            ("AT_095", 3, 2, 2),
            ("AT_102", 7, 5, 9),
            ("AT_114", 4, 5, 4),
        ] {
            let c = new.card(&id.into()).unwrap();
            assert_eq!((c.cost, c.attack, c.health), (cost, attack, health));
            assert_eq!(c.revision, "9786-r1");
            assert!(old.card(&id.into()).is_none());
        }
    }
    #[test]
    fn random_destroy_snapshot_adds_historical_kodo_without_revising_old_cards() {
        let old = classic_spell_damage().unwrap();
        let new = classic_random_destroy().unwrap();
        assert_eq!(new.cards().len(), 64);
        assert_eq!(
            new.identity().content_digest,
            "sha256:452e190b11b54f6939720ffc9c6c3afbc600154bee899dc40b97a26ee7ea9e3a"
        );
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 61);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v9");
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        let kodo = new.card(&"NEW1_041".into()).unwrap();
        assert_eq!((kodo.cost, kodo.attack, kodo.health), (5, 3, 5));
        assert!(!kodo.needs_target());
        assert_eq!(
            kodo.effects,
            vec![game_model::EffectOp::DestroyRandomEnemyMinion { max_attack: 2 }]
        );
        let mut cards = new.cards().clone();
        cards.get_mut(&"NEW1_041".into()).unwrap().effects =
            vec![game_model::EffectOp::DestroyRandomEnemyMinion { max_attack: 31 }];
        assert!(
            ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into()).is_err()
        );
    }
    #[test]
    fn spell_damage_snapshot_preserves_old_definitions_and_validates_bonus_fields() {
        let old = classic_stealth().unwrap();
        let new = classic_spell_damage().unwrap();
        assert_eq!(new.cards().len(), 63);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 60);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v8");
        assert_eq!(
            new.identity().content_digest,
            "sha256:6f9b5e695f83822f70fe874b26e1e9435a999810390a478bb1041ebbe1f7ffe3"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        for (id, cost, attack, health) in [
            ("CS2_142", 2, 2, 2),
            ("EX1_582", 3, 1, 4),
            ("CS2_197", 4, 4, 4),
            ("CS2_155", 6, 4, 7),
            ("EX1_284", 5, 4, 4),
        ] {
            let def = new.card(&id.into()).unwrap();
            assert_eq!(
                (def.cost, def.attack, def.health, def.spell_damage),
                (cost, attack, health, 1)
            );
        }
        for (id, bonus) in [("CS2_142", 6), ("CS2_029", 1)] {
            let mut cards = new.cards().clone();
            cards.get_mut(&id.into()).unwrap().spell_damage = bonus;
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        }
    }
    #[test]
    fn stealth_snapshot_preserves_old_cards_and_historical_stats() {
        let old = classic_windfury().unwrap();
        let new = classic_stealth().unwrap();
        assert_eq!(new.cards().len(), 58);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 55);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v7");
        assert_eq!(
            new.identity().content_digest,
            "sha256:eab9a90832ed938e983ee46bcb90b39a251c349b30fa9f63e761ad4d25b73b37"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        for (id, cost, attack, health) in [
            ("EX1_010", 1, 2, 1),
            ("EX1_017", 3, 4, 2),
            ("EX1_028", 5, 5, 5),
            ("CS2_161", 7, 7, 5),
        ] {
            let def = new.card(&id.into()).unwrap();
            assert_eq!((def.cost, def.attack, def.health), (cost, attack, health));
            assert_eq!(def.keywords, vec![game_model::Keyword::Stealth]);
        }
    }
    #[test]
    fn windfury_snapshot_preserves_old_definitions_and_historical_stats() {
        let old = classic_silence().unwrap();
        let new = classic_windfury().unwrap();
        assert_eq!(new.cards().len(), 54);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 51);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v6");
        assert_eq!(
            new.identity().content_digest,
            "sha256:821e3c8e2c390e2b0307219fdd794d12a87d61b99223b1c0266ee620362ece59"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        for (id, cost, attack, health) in [
            ("CS2_169", 1, 1, 1),
            ("EX1_021", 3, 2, 3),
            ("EX1_033", 6, 4, 5),
        ] {
            let def = new.card(&id.into()).unwrap();
            assert_eq!((def.cost, def.attack, def.health), (cost, attack, health));
            assert_eq!(def.keywords, vec![game_model::Keyword::Windfury]);
            assert!(def.effects.is_empty());
        }
    }
    #[test]
    fn silence_snapshot_preserves_old_cards_and_validates_targeting() {
        use game_model::{EffectOp, TargetKind, TargetRequirement, Targeting};
        let old = classic_freeze().unwrap();
        let new = classic_silence().unwrap();
        assert_eq!(new.cards().len(), 51);
        assert_eq!(
            new.identity().content_digest,
            "sha256:722bf5c26af40ef3020193cfd8244fdcea801be735543de99d9cd6cea0821235"
        );
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 48);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v5");
        assert_eq!(new.manifest().status, "partial-support-experimental-freeze");
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card));
        }
        for (id, cost, attack, health) in [("CS2_203", 2, 2, 1), ("EX1_048", 4, 4, 3)] {
            let def = new.card(&id.into()).unwrap();
            assert_eq!((def.cost, def.attack, def.health), (cost, attack, health));
            assert_eq!(def.effects, vec![EffectOp::Silence]);
            assert_eq!(
                def.targeting,
                Some(Targeting {
                    kind: TargetKind::Minion,
                    requirement: TargetRequirement::IfAvailable
                })
            );
        }
        for (id, targeting) in [
            ("CS2_203", None),
            (
                "CS2_203",
                Some(Targeting {
                    kind: TargetKind::Character,
                    requirement: TargetRequirement::Required,
                }),
            ),
            (
                "CS2_231",
                Some(Targeting {
                    kind: TargetKind::Minion,
                    requirement: TargetRequirement::Required,
                }),
            ),
            (
                "CS2_029",
                Some(Targeting {
                    kind: TargetKind::Minion,
                    requirement: TargetRequirement::IfAvailable,
                }),
            ),
        ] {
            let mut cards = new.cards().clone();
            cards.get_mut(&id.into()).unwrap().targeting = targeting;
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        }
    }
    #[test]
    fn freeze_snapshot_is_explicitly_experimental_and_preserves_previous_content() {
        use game_model::{EffectOp, EffectTarget, MinionScope};
        let old = classic_shield().unwrap();
        let new = classic_freeze().unwrap();
        assert_eq!(new.cards().len(), 49);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 46);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v4");
        assert_eq!(new.manifest().status, "partial-support-experimental-freeze");
        assert_eq!(
            new.identity().content_digest,
            "sha256:4f5a7767061f170efc7fc1541f8719cf690c0748c57daeacd0a995509d64b174"
        );
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card));
        }
        assert_eq!(
            new.card(&"CS2_024".into()).unwrap().effects,
            vec![
                EffectOp::Damage {
                    amount: 3,
                    target: EffectTarget::Chosen
                },
                EffectOp::Freeze {
                    target: EffectTarget::Chosen
                }
            ]
        );
        assert_eq!(
            new.card(&"CS2_026".into()).unwrap().effects,
            vec![EffectOp::FreezeMinions {
                scope: MinionScope::Enemy
            }]
        );
        assert_eq!(new.card(&"CS2_028".into()).unwrap().cost, 6);
        for class in [Class::Mage, Class::Warrior] {
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, class)
                    .unwrap()
                    .len(),
                30
            );
        }
    }
    #[test]
    fn shield_snapshot_preserves_cards_and_historical_keywords() {
        let old = classic_batch().unwrap();
        let new = classic_shield().unwrap();
        assert_eq!(new.cards().len(), 46);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 43);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v3");
        assert_eq!(
            new.identity().content_digest,
            "sha256:054d696d1854de62a5265a6626e55102e9320e976707521f15ad288fef3f2f49"
        );
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card));
        }
        for id in ["EX1_008", "EX1_020", "EX1_023", "EX1_032"] {
            assert!(new
                .card(&id.into())
                .unwrap()
                .keywords
                .contains(&game_model::Keyword::DivineShield));
        }
        assert!(new
            .card(&"EX1_032".into())
            .unwrap()
            .keywords
            .contains(&game_model::Keyword::Taunt));
    }
    #[test]
    fn batch_snapshot_preserves_previous_cards_and_binds_new_rules() {
        let old = classic_expanded_v2().unwrap();
        let new = classic_batch().unwrap();
        assert_eq!(new.cards().len(), 42);
        assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v2");
        assert_eq!(
            new.identity().content_digest,
            "sha256:0d90ec2c2db25b5bf4aac5ccdae6bf762448665907b57fa784ec6d02d6aa684a"
        );
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card));
        }
        for (id, amount, scope) in [
            ("CS2_025", 1, game_model::MinionScope::Enemy),
            ("CS2_032", 4, game_model::MinionScope::Enemy),
            ("EX1_400", 1, game_model::MinionScope::All),
        ] {
            assert_eq!(
                new.card(&id.into()).unwrap().effects,
                vec![game_model::EffectOp::DamageMinions { amount, scope }]
            );
        }
    }
    #[test]
    fn second_expansion_preserves_all_old_definitions_and_maps_battlecries() {
        use game_model::{EffectOp, EffectTarget};
        let old = classic_expanded().unwrap();
        let new = classic_expanded_v2().unwrap();
        assert_eq!(new.cards().len(), 39);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 36);
        for (id, card) in old.cards() {
            assert_eq!(new.card(id), Some(card));
        }
        for (id, effect) in [
            (
                "CS2_150",
                EffectOp::Damage {
                    amount: 2,
                    target: EffectTarget::Chosen,
                },
            ),
            (
                "CS2_141",
                EffectOp::Damage {
                    amount: 1,
                    target: EffectTarget::Chosen,
                },
            ),
            (
                "CS2_117",
                EffectOp::Heal {
                    amount: 3,
                    target: EffectTarget::Chosen,
                },
            ),
            (
                "EX1_583",
                EffectOp::Heal {
                    amount: 4,
                    target: EffectTarget::ActingHero,
                },
            ),
        ] {
            assert_eq!(new.card(&id.into()).unwrap().effects, vec![effect]);
        }
        for class in [Class::Mage, Class::Warrior] {
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, class)
                    .unwrap()
                    .len(),
                30
            );
        }
        assert_eq!(
            new.identity().content_digest,
            "sha256:4193e8ed0fd76293582bf71f5be3364a9e1bc9b0c1734ae88c5ecfe1504455e2"
        );
    }
    #[test]
    fn expanded_snapshot_adds_twelve_cards_without_revising_old_definitions() {
        let old = classic_slice().unwrap();
        let new = classic_expanded().unwrap();
        assert_eq!(new.cards().len(), 32);
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        assert_ne!(old.identity().content_digest, new.identity().content_digest);
        assert_eq!(
            new.identity().content_digest,
            "sha256:2311fc2bd6b75843c686e8a2f7fc2f1ed7be01af6c267f2b10e8baa192357210"
        );
        assert_eq!(
            new.manifest().historical_patch,
            old.manifest().historical_patch
        );
        assert!(fixed_deck_for("unknown", Class::Mage).is_err());
        for p in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&new.identity().release_id, p).unwrap();
            assert_eq!(deck.len(), 30);
            assert!(deck.iter().all(|c| new.card(c).is_some()));
        }
        let novice = new.card(&"EX1_015".into()).unwrap();
        assert_eq!((novice.cost, novice.attack, novice.health), (2, 1, 1));
        assert_eq!(
            novice.effects,
            vec![game_model::EffectOp::Draw { count: 1 }]
        );
    }
    #[test]
    fn historical_axe_is_two_mana_and_snapshot_stable() {
        let c = classic_slice().unwrap();
        let axe = c.card(&"CS2_106".into()).unwrap();
        assert_eq!((axe.cost, axe.attack, axe.durability), (2, 3, 2));
        assert_eq!(c.cards().len(), 20);
        assert_eq!(
            c.identity().content_digest,
            "sha256:f1492c245e51c74f65ba1145da09a31e3bcda4ca547183de817d9052af4e9ad0"
        );
        assert_eq!(c.identity(), classic_slice().unwrap().identity());
    }
    #[test]
    fn malformed_unknown_and_duplicate_content_rejected() {
        let manifest = include_str!("../../../content/releases/classic-4944-slice-v1.json");
        let cards = include_str!("../../../content/cards/classic-4944-slice-v1.json");
        assert!(load_json(manifest, &cards.replace("\"Damage\"", "\"UnknownEffect\"")).is_err());
        let mut value: Vec<serde_json::Value> = serde_json::from_str(cards).unwrap();
        value.push(value[0].clone());
        assert!(load_json(manifest, &serde_json::to_string(&value).unwrap()).is_err());
        value.pop();
        value[0]["cost"] = 99.into();
        assert!(load_json(manifest, &serde_json::to_string(&value).unwrap()).is_err());
        assert!(load_json(manifest, &cards.replace("\"amount\": 6", "\"amount\": 0")).is_err());
    }
    #[test]
    fn control_coverage_adds_sylvanas_and_keeps_the_op_deathrattle_only() {
        use game_model::{CardKind, EffectOp};
        for (new, old, removed, count, collectible, digest) in [
            (
                classic_control().unwrap(),
                classic_polymorph().unwrap(),
                "EX1_556",
                79,
                73,
                "sha256:a9a5b316de772fa0875121be1a30ce847201287763c43d304c77d52211e8aad0",
            ),
            (
                tgt_control().unwrap(),
                tgt_drawback().unwrap(),
                "FP1_012",
                109,
                100,
                "sha256:55fcf8ff3885e0e82d7951b4567459208f11f9a720953177a077bfe0f53b1e91",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(
                new.cards().values().filter(|c| c.collectible).count(),
                collectible
            );
            assert_eq!(new.identity().content_digest, digest);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            // Sylvanas is a classic card, so the revision is the 4944 one.
            let sylvanas = new.card(&"EX1_016".into()).unwrap();
            assert_eq!(sylvanas.revision, "4944-r1");
            assert_eq!(sylvanas.kind, CardKind::Minion);
            assert_eq!((sylvanas.cost, sylvanas.attack, sylvanas.health), (6, 5, 5));
            assert_eq!(sylvanas.rarity, Some(game_model::Rarity::Legendary));
            assert!(sylvanas.keywords.is_empty() && sylvanas.effects.is_empty());
            assert_eq!(sylvanas.deathrattle, [EffectOp::TakeControl]);
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                // The legendary limit is one, and one deathrattle body leaves.
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_016").count(), 1);
                assert_eq!(
                    deck.iter().filter(|c| c.0 == removed).count(),
                    1,
                    "{removed}"
                );
            }
            let reject = |mutate: &dyn Fn(
                &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
            )| {
                let mut cards = new.cards().clone();
                mutate(&mut cards);
                assert!(ContentCatalog::checked_parts(
                    new.manifest().clone(),
                    cards,
                    "test".into()
                )
                .is_err());
            };
            // The transfer is deathrattle-only and needs a minion that has a slot.
            reject(&|cards| {
                cards.get_mut(&"EX1_016".into()).unwrap().effects = vec![EffectOp::TakeControl];
            });
            reject(&|cards| {
                cards.get_mut(&"CS2_106".into()).unwrap().deathrattle = vec![EffectOp::TakeControl];
            });
            reject(&|cards| {
                cards.get_mut(&"EX1_400".into()).unwrap().deathrattle = vec![EffectOp::TakeControl];
            });
        }
    }
    #[test]
    fn pair_coverage_adds_stalagg_feugen_and_thaddius() {
        use game_model::{CardKind, EffectOp};
        let new = tgt_pair().unwrap();
        let old = tgt_control().unwrap();
        assert_eq!(new.cards().len(), 112);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 102);
        assert_eq!(
            new.identity().content_digest,
            "sha256:daf942b7164667c85e38cba7ec64b61341ab920ea2ec5c637fde17758ad2cba2"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        let stalagg = new.card(&"FP1_014".into()).unwrap();
        assert_eq!(stalagg.revision, "6284-r1");
        assert_eq!((stalagg.cost, stalagg.attack, stalagg.health), (5, 7, 4));
        assert_eq!(stalagg.rarity, Some(game_model::Rarity::Legendary));
        assert_eq!(
            stalagg.deathrattle,
            [EffectOp::SummonTokenIfDied {
                card: "FP1_014t".into(),
                count: 1,
                requires: "FP1_015".into()
            }]
        );
        let feugen = new.card(&"FP1_015".into()).unwrap();
        assert_eq!((feugen.cost, feugen.attack, feugen.health), (5, 4, 7));
        assert_eq!(
            feugen.deathrattle,
            [EffectOp::SummonTokenIfDied {
                card: "FP1_014t".into(),
                count: 1,
                requires: "FP1_014".into()
            }]
        );
        let thaddius = new.card(&"FP1_014t".into()).unwrap();
        assert_eq!(thaddius.kind, CardKind::Minion);
        assert_eq!(
            (thaddius.cost, thaddius.attack, thaddius.health),
            (10, 11, 11)
        );
        assert!(!thaddius.collectible);
        assert!(thaddius.deathrattle.is_empty() && thaddius.effects.is_empty());
        for class in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["FP1_014", "FP1_015"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1, "{id}");
            }
            assert_eq!(deck.iter().filter(|c| c.0 == "GVG_096").count(), 0);
        }
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = new.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        // The condition must name a different, present minion, and the op stays
        // deathrattle-only for minions.
        reject(&|cards| {
            cards.get_mut(&"FP1_014".into()).unwrap().deathrattle = [EffectOp::SummonTokenIfDied {
                card: "FP1_014t".into(),
                count: 1,
                requires: "FP1_014".into(),
            }]
            .to_vec();
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_014".into()).unwrap().deathrattle = [EffectOp::SummonTokenIfDied {
                card: "FP1_014t".into(),
                count: 1,
                requires: "CS2_029".into(),
            }]
            .to_vec();
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_014".into()).unwrap().deathrattle = [EffectOp::SummonTokenIfDied {
                card: "CS2_029".into(),
                count: 1,
                requires: "FP1_015".into(),
            }]
            .to_vec();
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_014".into()).unwrap().effects = [EffectOp::SummonTokenIfDied {
                card: "FP1_014t".into(),
                count: 1,
                requires: "FP1_015".into(),
            }]
            .to_vec();
        });
        reject(&|cards| {
            cards.get_mut(&"CS2_106".into()).unwrap().deathrattle = [EffectOp::SummonTokenIfDied {
                card: "FP1_014t".into(),
                count: 1,
                requires: "FP1_015".into(),
            }]
            .to_vec();
        });
    }
    #[test]
    fn equip_battlecry_content_validates_references_and_keeps_the_token_out_of_decks() {
        use game_model::{CardKind, EffectOp, Rarity};
        for (new, old) in [
            (classic_equip().unwrap(), classic_class_minion_v2().unwrap()),
            (tgt_equip().unwrap(), tgt_class_minion_v2().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let body = new.card(&"EX1_398".into()).unwrap();
            assert_eq!((body.cost, body.attack, body.health), (4, 3, 3));
            assert_eq!(body.rarity, Some(Rarity::Common));
            assert_eq!(
                body.effects,
                [EffectOp::EquipWeapon {
                    card: "EX1_398t".into()
                }]
            );
            let token = new.card(&"EX1_398t".into()).unwrap();
            assert!(!token.collectible);
            assert_eq!(token.kind, CardKind::Weapon);
            assert_eq!((token.attack, token.durability), (2, 2));
            assert_eq!(token.rarity, None, "missing source rarity is not guessed");
            let warrior = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            assert_eq!(warrior.iter().filter(|id| id.0 == "EX1_398").count(), 2);
            assert!(!warrior.iter().any(|id| id.0 == "EX1_398t"));
        }
        let base = tgt_equip().unwrap();
        for mode in 0..5 {
            let mut cards = base.cards().clone();
            match mode {
                0 => cards.get_mut(&"EX1_398t".into()).unwrap().collectible = true,
                1 => cards.get_mut(&"EX1_398t".into()).unwrap().class = Class::Mage,
                2 => {
                    cards.get_mut(&"EX1_398".into()).unwrap().effects =
                        vec![EffectOp::EquipWeapon {
                            card: "missing".into(),
                        }]
                }
                3 => {
                    let body = cards.get_mut(&"EX1_398".into()).unwrap();
                    body.deathrattle = std::mem::take(&mut body.effects);
                }
                _ => {
                    let body = cards.get_mut(&"EX1_398".into()).unwrap();
                    body.kind = CardKind::Spell;
                    body.attack = 0;
                    body.health = 0;
                }
            }
            assert!(
                ContentCatalog::checked_parts(base.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        }
    }

    #[test]
    fn corrected_class_minion_rarity_is_a_new_snapshot_not_a_rewrite() {
        use game_model::{CardId, Rarity};
        for (old, new) in [
            (
                classic_class_minion().unwrap(),
                classic_class_minion_v2().unwrap(),
            ),
            (tgt_class_minion().unwrap(), tgt_class_minion_v2().unwrap()),
        ] {
            assert_eq!(old.cards().len(), new.cards().len());
            assert_eq!(old.identity().ruleset_id, new.identity().ruleset_id);
            assert_ne!(old.identity().content_digest, new.identity().content_digest);
            assert_eq!(
                old.manifest().historical_patch,
                new.manifest().historical_patch
            );
            for (id, definition) in old.cards() {
                let mut expected = definition.clone();
                if id == &CardId::from("NEW1_011") {
                    assert_eq!(
                        definition.rarity,
                        Some(Rarity::Free),
                        "published v1 is frozen"
                    );
                    expected.rarity = Some(Rarity::Common);
                    expected.revision = "4944-r2".into();
                }
                assert_eq!(new.card(id), Some(&expected));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&old.identity().release_id, class).unwrap(),
                    fixed_deck_for(&new.identity().release_id, class).unwrap()
                );
            }
        }
    }

    #[test]
    fn class_minion_snapshots_preserve_old_cards_and_bind_a_warrior_basic_body() {
        use game_model::{CardKind, Keyword, Rarity};
        for (new, old, count, digest) in [
            (
                classic_class_minion().unwrap(),
                classic_control().unwrap(),
                80,
                "sha256:052b838dbda775a99f866e77a00e7cf3e2eb6d544ce35629b8720f9378a5ddfe",
            ),
            (
                tgt_class_minion().unwrap(),
                tgt_resurrect().unwrap(),
                114,
                "sha256:1302ff0a9842a9d0f3d365c48fc99934ae475f303db8066133f96f7a222f11e4",
            ),
        ] {
            assert_eq!(new.cards().len(), count);
            assert_eq!(new.identity().content_digest, digest);
            assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
            assert_ne!(new.identity().content_digest, old.identity().content_digest);
            for (id, definition) in old.cards() {
                assert_eq!(new.card(id), Some(definition));
            }
            let elite = new.card(&"NEW1_011".into()).unwrap();
            assert_eq!(elite.class, Class::Warrior);
            assert_eq!(elite.kind, CardKind::Minion);
            assert_eq!((elite.cost, elite.attack, elite.health), (4, 4, 3));
            assert_eq!(elite.rarity, Some(Rarity::Free));
            assert_eq!(elite.keywords, [Keyword::Charge]);
            assert!(elite.collectible && elite.effects.is_empty() && elite.deathrattle.is_empty());
            let warrior = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            let mage = fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap();
            assert_eq!(warrior.len(), 30);
            assert_eq!(warrior.iter().filter(|id| id.0 == "NEW1_011").count(), 2);
            assert_eq!(mage.iter().filter(|id| id.0 == "NEW1_011").count(), 0);
            assert_eq!(
                mage,
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
        }
    }

    #[test]
    fn resurrect_coverage_adds_kelthuzad_and_keeps_the_trigger_bounded() {
        use game_model::{CardKind, EffectOp};
        let new = tgt_resurrect().unwrap();
        let old = tgt_pair().unwrap();
        assert_eq!(new.cards().len(), 113);
        assert_eq!(new.cards().values().filter(|c| c.collectible).count(), 103);
        assert_eq!(
            new.identity().content_digest,
            "sha256:0caa873e29d3181af94e5b6a2a39eeec12a1f90e69dc83f5de05c68f4b27b0d9"
        );
        for (id, def) in old.cards() {
            assert_eq!(new.card(id), Some(def));
        }
        let kel = new.card(&"FP1_013".into()).unwrap();
        assert_eq!(kel.revision, "6284-r1");
        assert_eq!(kel.kind, CardKind::Minion);
        assert_eq!((kel.cost, kel.attack, kel.health), (8, 6, 8));
        assert_eq!(kel.rarity, Some(game_model::Rarity::Legendary));
        assert!(kel.effects.is_empty() && kel.deathrattle.is_empty());
        assert_eq!(kel.end_of_turn, [EffectOp::SummonMinionsDiedThisTurn]);
        for class in [Class::Mage, Class::Warrior] {
            let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
            assert_eq!(deck.len(), 30);
            assert_eq!(deck.iter().filter(|c| c.0 == "FP1_013").count(), 1);
            assert_eq!(deck.iter().filter(|c| c.0 == "GVG_114").count(), 0);
        }
        let reject = |mutate: &dyn Fn(
            &mut std::collections::BTreeMap<game_model::CardId, game_model::CardDef>,
        )| {
            let mut cards = new.cards().clone();
            mutate(&mut cards);
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "test".into())
                    .is_err()
            );
        };
        // The trigger stays in its own list, needs a minion that stays in play,
        // and stays bounded.
        reject(&|cards| {
            cards.get_mut(&"FP1_013".into()).unwrap().effects =
                vec![EffectOp::SummonMinionsDiedThisTurn];
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_013".into()).unwrap().deathrattle =
                vec![EffectOp::SummonMinionsDiedThisTurn];
        });
        reject(&|cards| {
            cards.get_mut(&"CS2_106".into()).unwrap().end_of_turn =
                vec![EffectOp::SummonMinionsDiedThisTurn];
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_013".into()).unwrap().end_of_turn = vec![
                EffectOp::SummonMinionsDiedThisTurn,
                EffectOp::SummonMinionsDiedThisTurn,
                EffectOp::SummonMinionsDiedThisTurn,
            ];
        });
        reject(&|cards| {
            cards.get_mut(&"FP1_013".into()).unwrap().end_of_turn = vec![EffectOp::TakeControl];
        });
    }
}

#[cfg(test)]
mod water_elemental_content_tests {
    use super::*;
    #[test]
    fn immutable_water_elemental_snapshots_and_presets() {
        for (new, old) in [
            (
                classic_water_elemental().unwrap(),
                classic_cost_aura().unwrap(),
            ),
            (tgt_water_elemental().unwrap(), tgt_cost_aura().unwrap()),
        ] {
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            let water = new.card(&"CS2_033".into()).unwrap();
            assert_eq!((water.cost, water.attack, water.health), (4, 3, 6));
            assert_eq!(water.rarity, Some(game_model::Rarity::Common));
            assert_eq!(water.keywords, [game_model::Keyword::FreezeOnDamage]);
            let mage = fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap();
            assert_eq!(mage.iter().filter(|c| c.0 == "CS2_033").count(), 1);
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Warrior).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod finishers_content_tests {
    use super::*;
    #[test]
    fn finishers_preserve_definitions_and_use_existing_rule_profiles() {
        for (new, old) in [
            (
                classic_finishers().unwrap(),
                classic_water_elemental().unwrap(),
            ),
            (tgt_finishers().unwrap(), tgt_water_elemental().unwrap()),
        ] {
            assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            let pyro = new.card(&"EX1_279".into()).unwrap();
            assert_eq!(pyro.cost, 10);
            assert_eq!(pyro.rarity, Some(game_model::Rarity::Epic));
            assert_eq!(
                pyro.effects,
                [game_model::EffectOp::Damage {
                    amount: 10,
                    target: game_model::EffectTarget::Chosen
                }]
            );
            let axe = new.card(&"CS2_112".into()).unwrap();
            assert_eq!((axe.cost, axe.attack, axe.durability), (5, 5, 2));
            assert_eq!(axe.rarity, Some(game_model::Rarity::Common));
            for (class, card) in [(Class::Mage, "EX1_279"), (Class::Warrior, "CS2_112")] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|id| id.0 == card).count(), 1);
            }
        }
    }
}

#[cfg(test)]
mod cleave_content_tests {
    use super::*;
    #[test]
    fn cleave_sources_presets_and_effect_boundaries() {
        for (new, old) in [
            (classic_cleave().unwrap(), classic_finishers().unwrap()),
            (tgt_cleave().unwrap(), tgt_finishers().unwrap()),
        ] {
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            let card = new.card(&"CS2_114".into()).unwrap();
            assert_eq!(card.cost, 2);
            assert_eq!(card.rarity, Some(game_model::Rarity::Common));
            assert_eq!(
                card.effects,
                [game_model::EffectOp::DamageRandomEnemyMinions {
                    amount: 2,
                    count: 2
                }]
            );
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
            let deck = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            assert_eq!(deck.len(), 30);
            assert_eq!(deck.iter().filter(|id| id.0 == "CS2_114").count(), 1);
            for invalid in [0, 1, 3, 255] {
                let mut cards = new.cards().clone();
                cards.get_mut(&"CS2_114".into()).unwrap().effects =
                    vec![game_model::EffectOp::DamageRandomEnemyMinions {
                        amount: 2,
                        count: invalid,
                    }];
                assert!(ContentCatalog::checked_parts(
                    new.manifest().clone(),
                    cards,
                    "invalid".into()
                )
                .is_err());
            }
            let mut cards = new.cards().clone();
            cards
                .get_mut(&"CS2_114".into())
                .unwrap()
                .effects
                .push(game_model::EffectOp::Draw { count: 1 });
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "mixed".into())
                    .is_err()
            );
        }
    }
}

#[cfg(test)]
mod battle_rage_content_tests {
    use super::*;
    #[test]
    fn battle_rage_snapshots_preserve_prior_cards_and_reject_unsupported_combinations() {
        for (new, old) in [
            (classic_battle_rage().unwrap(), classic_cleave().unwrap()),
            (tgt_battle_rage().unwrap(), tgt_cleave().unwrap()),
        ] {
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            let card = new.card(&"EX1_392".into()).unwrap();
            assert_eq!(card.cost, 2);
            assert_eq!(card.rarity, Some(game_model::Rarity::Common));
            assert_eq!(
                card.effects,
                [game_model::EffectOp::DrawForDamagedFriendlyCharacters]
            );
            assert!(!card.needs_target());
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
            let deck = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            assert_eq!(deck.len(), 30);
            assert_eq!(deck.iter().filter(|id| id.0 == "EX1_392").count(), 1);
            let mut mixed = new.cards().clone();
            mixed
                .get_mut(&"EX1_392".into())
                .unwrap()
                .effects
                .push(game_model::EffectOp::Draw { count: 1 });
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), mixed, "mixed".into())
                    .is_err()
            );
            let mut wrong_kind = new.cards().clone();
            wrong_kind.get_mut(&"EX1_392".into()).unwrap().kind = game_model::CardKind::HeroPower;
            assert!(ContentCatalog::checked_parts(
                new.manifest().clone(),
                wrong_kind,
                "wrong-kind".into()
            )
            .is_err());
        }
    }
}

#[cfg(test)]
mod damage_trigger_content_tests {
    use super::*;
    #[test]
    fn new_snapshots_preserve_prior_cards_and_validate_trigger_fields_and_decks() {
        for (new, old) in [
            (
                classic_damage_triggers().unwrap(),
                classic_battle_rage().unwrap(),
            ),
            (tgt_damage_triggers().unwrap(), tgt_battle_rage().unwrap()),
        ] {
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            for (id, cost, attack) in [("EX1_402", 2, 1), ("EX1_604", 3, 2)] {
                let card = new.card(&id.into()).unwrap();
                assert_eq!((card.cost, card.attack, card.health), (cost, attack, 4));
                assert_eq!(card.rarity, Some(game_model::Rarity::Rare));
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
            let deck = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            assert_eq!(deck.len(), 30);
            for id in ["EX1_402", "EX1_604"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1);
            }
            for field in ["friendly_minion_damage_armor", "minion_damage_attack"] {
                let mut definitions = new.cards().clone();
                let c = definitions.get_mut(&"CS2_029".into()).unwrap();
                if field == "friendly_minion_damage_armor" {
                    c.friendly_minion_damage_armor = 1;
                } else {
                    c.minion_damage_attack = 1;
                }
                assert!(ContentCatalog::checked_parts(
                    new.manifest().clone(),
                    definitions,
                    "bad".into()
                )
                .is_err());
            }
        }
    }
}

#[cfg(test)]
mod conditional_damage_content_tests {
    use super::*;
    use game_model::{CardKind, EffectOp, TargetKind, TargetRequirement, Targeting};

    #[test]
    fn conditional_damage_snapshots_preserve_old_defs_and_limit_effect_shapes() {
        for (new, old) in [
            (
                classic_conditional_damage().unwrap(),
                classic_damage_triggers().unwrap(),
            ),
            (
                tgt_conditional_damage().unwrap(),
                tgt_damage_triggers().unwrap(),
            ),
        ] {
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            assert_eq!(
                new.card(&"EX1_410".into()).unwrap().rarity,
                Some(game_model::Rarity::Epic)
            );
            assert_eq!(
                new.card(&"EX1_408".into()).unwrap().rarity,
                Some(game_model::Rarity::Rare)
            );
            for id in ["EX1_410", "EX1_408"] {
                let card = new.card(&id.into()).unwrap();
                assert!(card.needs_target());
                for variant in 0..5 {
                    let mut cards = new.cards().clone();
                    let c = cards.get_mut(&id.into()).unwrap();
                    match variant {
                        0 => c.kind = CardKind::HeroPower,
                        1 => c.effects.push(EffectOp::Draw { count: 1 }),
                        2 => c.targeting = None,
                        3 => {
                            c.targeting = Some(Targeting {
                                kind: if id == "EX1_410" {
                                    TargetKind::Character
                                } else {
                                    TargetKind::Minion
                                },
                                requirement: TargetRequirement::Required,
                            })
                        }
                        _ => {
                            c.targeting.as_mut().unwrap().requirement =
                                TargetRequirement::IfAvailable
                        }
                    }
                    assert!(ContentCatalog::checked_parts(
                        new.manifest().clone(),
                        cards,
                        "bad".into()
                    )
                    .is_err());
                }
            }
            let mut cards = new.cards().clone();
            cards.get_mut(&"EX1_408".into()).unwrap().effects =
                vec![EffectOp::DamageByHeroHealth {
                    threshold: 0,
                    amount: 4,
                    low_health_amount: 6,
                }];
            assert!(ContentCatalog::checked_parts(
                new.manifest().clone(),
                cards,
                "bad-threshold".into()
            )
            .is_err());
            let deck = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            for id in ["EX1_410", "EX1_408", "EX1_402", "EX1_604"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1);
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod slam_content_tests {
    use super::*;
    use game_model::{CardKind, EffectOp, TargetKind};
    #[test]
    fn slam_keeps_prior_cards_and_rejects_partial_or_untargeted_forms() {
        for (new, old) in [
            (
                classic_slam().unwrap(),
                classic_conditional_damage().unwrap(),
            ),
            (tgt_slam().unwrap(), tgt_conditional_damage().unwrap()),
        ] {
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            let slam = new.card(&"EX1_391".into()).unwrap();
            assert_eq!(slam.cost, 2);
            assert_eq!(slam.rarity, Some(game_model::Rarity::Common));
            assert_eq!(
                slam.effects,
                [EffectOp::DamageAndDrawIfSurvives { amount: 2 }]
            );
            assert!(slam.needs_target());
            for variant in 0..5 {
                let mut cards = new.cards().clone();
                let card = cards.get_mut(&"EX1_391".into()).unwrap();
                match variant {
                    0 => card.kind = CardKind::HeroPower,
                    1 => card.effects.push(EffectOp::Draw { count: 1 }),
                    2 => card.targeting = None,
                    3 => card.targeting.as_mut().unwrap().kind = TargetKind::Character,
                    _ => card.effects = vec![EffectOp::DamageAndDrawIfSurvives { amount: 0 }],
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            let deck = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            for id in ["EX1_391", "EX1_410", "EX1_408", "EX1_402", "EX1_604"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1);
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod rage_buff_content_tests {
    use super::*;
    use game_model::{CardKind, EffectOp, TargetKind, TargetRequirement};
    #[test]
    fn rage_buff_snapshots_preserve_old_defs_and_enforce_source_target_contracts() {
        for (new, old) in [
            (classic_rage_buff().unwrap(), classic_slam().unwrap()),
            (tgt_rage_buff().unwrap(), tgt_slam().unwrap()),
        ] {
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            for id in ["EX1_607", "EX1_603"] {
                let card = new.card(&id.into()).unwrap();
                assert_eq!(card.rarity, Some(game_model::Rarity::Common));
                assert_eq!(
                    card.effects,
                    [EffectOp::GainAttackAndDamage {
                        attack: 2,
                        damage: 1
                    }]
                );
                assert!(card.needs_target());
                assert_eq!(card.cost, if id == "EX1_607" { 0 } else { 2 });
                for variant in 0..6 {
                    let mut cards = new.cards().clone();
                    let c = cards.get_mut(&id.into()).unwrap();
                    match variant {
                        0 => c.kind = CardKind::HeroPower,
                        1 => c.effects.push(EffectOp::Draw { count: 1 }),
                        2 => c.targeting = None,
                        3 => c.targeting.as_mut().unwrap().kind = TargetKind::Character,
                        4 => {
                            c.targeting.as_mut().unwrap().requirement = if id == "EX1_607" {
                                TargetRequirement::IfAvailable
                            } else {
                                TargetRequirement::Required
                            }
                        }
                        _ => {
                            c.effects = vec![EffectOp::GainAttackAndDamage {
                                attack: 0,
                                damage: 1,
                            }]
                        }
                    }
                    assert!(ContentCatalog::checked_parts(
                        new.manifest().clone(),
                        cards,
                        "bad".into()
                    )
                    .is_err());
                }
            }
            let taskmaster = new.card(&"EX1_603".into()).unwrap();
            assert_eq!((taskmaster.attack, taskmaster.health), (2, 2));
            let deck = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            for id in [
                "EX1_607", "EX1_603", "EX1_391", "EX1_410", "EX1_408", "EX1_402", "EX1_604",
            ] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1);
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod enrage_content_tests {
    use super::*;
    #[test]
    fn enrage_preserves_prior_definitions_and_limits_conditional_attack_to_minions() {
        for (new, old) in [
            (classic_enrage().unwrap(), classic_rage_buff().unwrap()),
            (tgt_enrage().unwrap(), tgt_rage_buff().unwrap()),
        ] {
            for (id, card) in old.cards() {
                assert_eq!(new.card(id), Some(card));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            let grom = new.card(&"EX1_414".into()).unwrap();
            assert_eq!(
                (grom.cost, grom.attack, grom.health, grom.damaged_attack),
                (8, 4, 9, 6)
            );
            assert_eq!(grom.rarity, Some(game_model::Rarity::Legendary));
            assert!(grom.keywords.contains(&game_model::Keyword::Charge));
            assert_eq!(new.card(&"EX1_393".into()).unwrap().damaged_attack, 3);
            for variant in 0..2 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_414".into()).unwrap();
                if variant == 0 {
                    c.damaged_attack = 31;
                } else {
                    c.kind = game_model::CardKind::Spell;
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            let deck = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            for id in ["EX1_414", "EX1_393"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1);
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod ice_lance_content_tests {
    use super::*;
    #[test]
    fn ice_lance_is_common_standalone_and_preserves_existing_freeze_cards() {
        for (new, old) in [
            (classic_ice_lance().unwrap(), classic_enrage().unwrap()),
            (tgt_ice_lance().unwrap(), tgt_enrage().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"CS2_031".into()).unwrap();
            assert_eq!((c.cost, c.rarity), (1, Some(game_model::Rarity::Common)));
            assert!(c.needs_target());
            for variant in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"CS2_031".into()).unwrap();
                match variant {
                    0 => {
                        c.effects = vec![game_model::EffectOp::FreezeOrDamageIfFrozen { amount: 0 }]
                    }
                    1 => c.kind = game_model::CardKind::Minion,
                    2 => c.targeting = None,
                    3 => c.targeting.as_mut().unwrap().kind = game_model::TargetKind::Minion,
                    _ => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                };
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            let deck = fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap();
            assert_eq!(deck.iter().filter(|c| c.0 == "CS2_031").count(), 1);
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Warrior).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod arcane_missiles_content_tests {
    use super::*;
    #[test]
    fn missiles_are_free_untargeted_standalone_and_leave_old_definitions_unchanged() {
        for (new, old) in [
            (
                classic_arcane_missiles().unwrap(),
                classic_ice_lance().unwrap(),
            ),
            (tgt_arcane_missiles().unwrap(), tgt_ice_lance().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            let c = new.card(&"EX1_277".into()).unwrap();
            assert_eq!(
                (c.cost, c.rarity, c.needs_target()),
                (1, Some(game_model::Rarity::Free), false)
            );
            for variant in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_277".into()).unwrap();
                match variant {
                    0 => c.kind = game_model::CardKind::Minion,
                    1 => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                    2 => c.effects = vec![game_model::EffectOp::DamageRandomMissiles { count: 4 }],
                    3 => {
                        c.targeting = Some(game_model::Targeting {
                            kind: game_model::TargetKind::Character,
                            requirement: game_model::TargetRequirement::Required,
                        })
                    }
                    _ => {
                        c.deathrattle = c.effects.clone();
                        c.effects.clear();
                    }
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage)
                    .unwrap()
                    .iter()
                    .filter(|c| c.0 == "EX1_277")
                    .count(),
                1
            );
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Warrior).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod cone_of_cold_content_tests {
    use super::*;
    #[test]
    fn cone_is_a_common_standalone_minion_spell_and_preserves_prior_cards() {
        for (new, old) in [
            (
                classic_cone_of_cold().unwrap(),
                classic_arcane_missiles().unwrap(),
            ),
            (tgt_cone_of_cold().unwrap(), tgt_arcane_missiles().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            let c = new.card(&"EX1_275".into()).unwrap();
            assert_eq!(
                (c.cost, c.rarity, c.needs_target()),
                (4, Some(game_model::Rarity::Common), true)
            );
            for variant in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_275".into()).unwrap();
                match variant {
                    0 => c.kind = game_model::CardKind::Minion,
                    1 => c.targeting = None,
                    2 => c.targeting.as_mut().unwrap().kind = game_model::TargetKind::Character,
                    3 => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                    _ => {
                        c.effects =
                            vec![game_model::EffectOp::DamageAndFreezeAdjacent { amount: 2 }]
                    }
                };
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            let deck = fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap();
            for id in ["EX1_275", "EX1_277", "CS2_031"] {
                assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1);
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Warrior).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod gorehowl_content_tests {
    use super::*;
    #[test]
    fn gorehowl_uses_a_weapon_only_ability_and_preserves_all_previous_definitions() {
        for (new, old) in [
            (classic_gorehowl().unwrap(), classic_cone_of_cold().unwrap()),
            (tgt_gorehowl().unwrap(), tgt_cone_of_cold().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"EX1_411".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.durability, c.rarity),
                (7, 7, 1, Some(game_model::Rarity::Epic))
            );
            assert!(c.minion_attack_reduces_attack);
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for kind in [game_model::CardKind::Minion, game_model::CardKind::Spell] {
                let mut cards = new.cards().clone();
                cards.get_mut(&"EX1_411".into()).unwrap().kind = kind;
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            let deck = fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap();
            assert_eq!(deck.iter().filter(|c| c.0 == "EX1_411").count(), 1);
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
        }
    }
}

#[cfg(test)]
mod brawl_content_tests {
    use super::*;
    #[test]
    fn brawl_is_standalone_epic_and_preserves_existing_cards_and_mage_deck() {
        for (new, old) in [
            (classic_brawl().unwrap(), classic_gorehowl().unwrap()),
            (tgt_brawl().unwrap(), tgt_gorehowl().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"EX1_407".into()).unwrap();
            assert_eq!((c.cost, c.rarity), (5, Some(game_model::Rarity::Epic)));
            assert!(!c.needs_target());
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for mutation in 0..2 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_407".into()).unwrap();
                if mutation == 0 {
                    c.kind = game_model::CardKind::Minion;
                    c.attack = 1;
                    c.health = 1;
                } else {
                    c.effects.push(game_model::EffectOp::Draw { count: 1 });
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior)
                    .unwrap()
                    .iter()
                    .filter(|c| c.0 == "EX1_407")
                    .count(),
                1
            );
        }
    }
}

#[cfg(test)]
mod charge_spell_content_tests {
    use super::*;
    #[test]
    fn charge_is_historical_three_mana_free_friendly_minion_spell_and_preserves_old_cards() {
        for (new, old) in [
            (classic_charge_spell().unwrap(), classic_brawl().unwrap()),
            (tgt_charge_spell().unwrap(), tgt_brawl().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"CS2_103".into()).unwrap();
            assert_eq!((c.cost, c.rarity), (3, Some(game_model::Rarity::Free)));
            assert!(c.needs_target());
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for mutation in 0..4 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"CS2_103".into()).unwrap();
                match mutation {
                    0 => c.targeting = None,
                    1 => c.effects = vec![game_model::EffectOp::GainAttackAndCharge { attack: 3 }],
                    2 => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                    _ => c.kind = game_model::CardKind::HeroPower,
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior)
                    .unwrap()
                    .iter()
                    .filter(|c| c.0 == "CS2_103")
                    .count(),
                1
            );
        }
    }
}

#[cfg(test)]
mod rampage_content_tests {
    use super::*;
    #[test]
    fn rampage_is_common_standalone_damaged_target_buff_and_preserves_old_definitions() {
        for (new, old) in [
            (classic_rampage().unwrap(), classic_charge_spell().unwrap()),
            (tgt_rampage().unwrap(), tgt_charge_spell().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"CS2_104".into()).unwrap();
            assert_eq!((c.cost, c.rarity), (2, Some(game_model::Rarity::Common)));
            assert!(c.needs_target());
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for mutation in 0..4 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"CS2_104".into()).unwrap();
                match mutation {
                    0 => c.targeting = None,
                    1 => {
                        c.effects = vec![game_model::EffectOp::BuffDamagedMinion {
                            attack: 3,
                            health: 2,
                        }]
                    }
                    2 => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                    _ => c.kind = game_model::CardKind::HeroPower,
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                fixed_deck_for(&old.identity().release_id, Class::Mage).unwrap()
            );
            assert_eq!(
                fixed_deck_for(&new.identity().release_id, Class::Warrior)
                    .unwrap()
                    .iter()
                    .filter(|c| c.0 == "CS2_104")
                    .count(),
                1
            );
        }
    }
}

#[cfg(test)]
mod shattered_sun_content_tests {
    use super::*;
    #[test]
    fn cleric_is_common_three_two_friendly_optional_battlecry_and_preserves_old_cards() {
        for (new, old) in [
            (classic_shattered_sun().unwrap(), classic_rampage().unwrap()),
            (tgt_shattered_sun().unwrap(), tgt_rampage().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"EX1_019".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.rarity),
                (3, 3, 2, Some(game_model::Rarity::Common))
            );
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for mutation in 0..4 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_019".into()).unwrap();
                match mutation {
                    0 => c.targeting = None,
                    1 => {
                        c.effects = vec![game_model::EffectOp::BuffFriendlyMinion {
                            attack: 1,
                            health: 2,
                        }]
                    }
                    2 => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                    _ => c.kind = game_model::CardKind::Spell,
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_019").count(), 1);
            }
        }
    }
}

#[cfg(test)]
mod thalnos_content_tests {
    use super::*;
    #[test]
    fn thalnos_combines_existing_spellpower_and_draw_without_changing_old_cards_or_rules() {
        for (new, old) in [
            (classic_thalnos().unwrap(), classic_shattered_sun().unwrap()),
            (tgt_thalnos().unwrap(), tgt_shattered_sun().unwrap()),
        ] {
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
            let c = new.card(&"EX1_012".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.spell_damage, c.rarity),
                (2, 1, 1, 1, Some(game_model::Rarity::Legendary))
            );
            assert_eq!(c.deathrattle, vec![game_model::EffectOp::Draw { count: 1 }]);
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_012").count(), 1);
            }
        }
    }
}

#[cfg(test)]
mod frozen_preset_compatibility {
    use super::*;
    #[test]
    fn iterative_presets_match_all_178_frozen_051_decks() {
        let frozen: std::collections::BTreeMap<
            String,
            std::collections::BTreeMap<String, Vec<CardId>>,
        > = serde_json::from_str(include_str!("../tests/fixtures/presets-0.51.json")).unwrap();
        assert_eq!(frozen.len(), 89);
        for (release, classes) in frozen {
            assert_eq!(classes.len(), 2);
            for (name, class) in [("Mage", Class::Mage), ("Warrior", Class::Warrior)] {
                assert_eq!(
                    fixed_deck_for(&release, class).unwrap(),
                    classes[name],
                    "{release}/{name}"
                );
            }
        }
    }
}

#[cfg(test)]
mod shield_bodies_content_tests {
    use super::*;
    #[test]
    fn shield_bodies_preserve_old_cards_rules_and_existing_random_pools() {
        for (new, old) in [
            (classic_shield_bodies().unwrap(), classic_thalnos().unwrap()),
            (tgt_shield_bodies().unwrap(), tgt_thalnos().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for cost in [2, 4] {
                let pool = |catalog: &ContentCatalog| {
                    catalog
                        .cards()
                        .iter()
                        .filter(|(_, c)| {
                            c.collectible
                                && c.kind == game_model::CardKind::Minion
                                && c.cost == cost
                        })
                        .map(|(id, _)| id.clone())
                        .collect::<Vec<_>>()
                };
                assert_eq!(pool(&new), pool(&old));
            }
            let pool = |catalog: &ContentCatalog| {
                catalog
                    .cards()
                    .iter()
                    .filter(|(_, c)| {
                        c.collectible
                            && c.kind == game_model::CardKind::Minion
                            && c.rarity == Some(game_model::Rarity::Legendary)
                    })
                    .map(|(id, _)| id.clone())
                    .collect::<Vec<_>>()
            };
            assert_eq!(pool(&new), pool(&old));
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                for id in ["EX1_067", "EX1_020", "EX1_012", "EX1_019"] {
                    assert_eq!(deck.iter().filter(|c| c.0 == id).count(), 1);
                }
            }
        }
    }
}

#[cfg(test)]
mod alexstrasza_content_tests {
    use super::*;
    #[test]
    fn alexstrasza_is_hero_only_optional_battlecry_and_rejects_other_shapes() {
        for (new, old) in [
            (
                classic_alexstrasza().unwrap(),
                classic_shield_bodies().unwrap(),
            ),
            (tgt_alexstrasza().unwrap(), tgt_shield_bodies().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_561").count(), 1);
            }
            for mutation in 0..7 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_561".into()).unwrap();
                match mutation {
                    0 => c.targeting = None,
                    1 => c.targeting.as_mut().unwrap().kind = game_model::TargetKind::Character,
                    2 => {
                        c.targeting.as_mut().unwrap().requirement =
                            game_model::TargetRequirement::Required
                    }
                    3 => c.kind = game_model::CardKind::Spell,
                    4 => c.effects = vec![game_model::EffectOp::SetHeroHealth { health: 30 }],
                    5 => c.deathrattle = vec![game_model::EffectOp::SetHeroHealth { health: 15 }],
                    _ => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod big_game_hunter_content_tests {
    use super::*;
    #[test]
    fn hunter_uses_historical_stats_and_only_optional_threshold_minion_battlecry() {
        for (new, old) in [
            (
                classic_big_game_hunter().unwrap(),
                classic_alexstrasza().unwrap(),
            ),
            (tgt_big_game_hunter().unwrap(), tgt_alexstrasza().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"EX1_005".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.rarity),
                (3, 4, 2, Some(game_model::Rarity::Epic))
            );
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_005").count(), 1);
            }
            for mutation in 0..7 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_005".into()).unwrap();
                match mutation {
                    0 => c.targeting = None,
                    1 => c.targeting.as_mut().unwrap().kind = game_model::TargetKind::Character,
                    2 => {
                        c.targeting.as_mut().unwrap().requirement =
                            game_model::TargetRequirement::Required
                    }
                    3 => c.kind = game_model::CardKind::Spell,
                    4 => {
                        c.effects =
                            vec![game_model::EffectOp::DestroyMinionWithAttackAtLeast { attack: 6 }]
                    }
                    5 => {
                        c.deathrattle =
                            vec![game_model::EffectOp::DestroyMinionWithAttackAtLeast { attack: 7 }]
                    }
                    _ => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod black_knight_content_tests {
    use super::*;
    #[test]
    fn black_knight_only_accepts_enemy_taunt_optional_battlecry() {
        for (new, old) in [
            (
                classic_black_knight().unwrap(),
                classic_big_game_hunter().unwrap(),
            ),
            (tgt_black_knight().unwrap(), tgt_big_game_hunter().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"EX1_002".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.rarity),
                (6, 4, 5, Some(game_model::Rarity::Legendary))
            );
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_002").count(), 1);
            }
            for mutation in 0..6 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_002".into()).unwrap();
                match mutation {
                    0 => c.targeting = None,
                    1 => c.targeting.as_mut().unwrap().kind = game_model::TargetKind::Character,
                    2 => {
                        c.targeting.as_mut().unwrap().requirement =
                            game_model::TargetRequirement::Required
                    }
                    3 => c.kind = game_model::CardKind::Spell,
                    4 => c.deathrattle = vec![game_model::EffectOp::DestroyEnemyTauntMinion],
                    _ => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod raging_worgen_content_tests {
    use super::*;
    #[test]
    fn worgen_is_common_conditional_attack_and_windfury_without_changing_old_defs() {
        for (new, old) in [
            (
                classic_raging_worgen().unwrap(),
                classic_black_knight().unwrap(),
            ),
            (tgt_raging_worgen().unwrap(), tgt_black_knight().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
                assert!(!serde_json::to_string(c)
                    .unwrap()
                    .contains("damaged_windfury"));
            }
            let c = new.card(&"EX1_412".into()).unwrap();
            assert_eq!(
                (
                    c.cost,
                    c.attack,
                    c.health,
                    c.damaged_attack,
                    c.damaged_windfury,
                    c.rarity
                ),
                (3, 3, 3, 1, true, Some(game_model::Rarity::Common))
            );
            for class in [Class::Mage, Class::Warrior] {
                let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                assert_eq!(deck.len(), 30);
                assert_eq!(deck.iter().filter(|c| c.0 == "EX1_412").count(), 1);
            }
            for mutation in 0..3 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_412".into()).unwrap();
                match mutation {
                    0 => c.damaged_attack = 0,
                    1 => {
                        c.kind = game_model::CardKind::Spell;
                        c.attack = 0;
                        c.health = 0;
                    }
                    _ => c.keywords.push(game_model::Keyword::Windfury),
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod acolyte_content_tests {
    use super::*;
    #[test]
    fn acolyte_keeps_old_definitions_and_zero_omission() {
        for (new, old) in [
            (classic_acolyte().unwrap(), classic_raging_worgen().unwrap()),
            (tgt_acolyte().unwrap(), tgt_raging_worgen().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, card) in old.cards() {
                assert_eq!(
                    serde_json::to_value(card).unwrap(),
                    serde_json::to_value(new.card(id).unwrap()).unwrap()
                );
            }
            let c = new.card(&"EX1_007".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.self_damage_draw),
                (3, 1, 3, 1)
            );
            let mut invalid = c.clone();
            invalid.self_damage_draw = 2;
            let text = serde_json::to_string(&invalid).unwrap();
            assert!(text.contains("self_damage_draw"));
            let mut zero = c.clone();
            zero.self_damage_draw = 0;
            assert!(!serde_json::to_string(&zero)
                .unwrap()
                .contains("self_damage_draw"));
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class).unwrap(),
                    fixed_deck_for(&old.identity().release_id, class).unwrap()
                );
            }
        }
    }
}

#[cfg(test)]
mod self_trigger_validation_tests {
    use super::*;
    #[test]
    fn gurubashi_preserves_prior_cards_and_rejects_invalid_trigger_shapes() {
        for (new, old) in [
            (classic_gurubashi().unwrap(), classic_acolyte().unwrap()),
            (tgt_gurubashi().unwrap(), tgt_acolyte().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"EX1_399".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.self_damage_attack),
                (5, 2, 7, 3)
            );
            for mutation in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_399".into()).unwrap();
                match mutation {
                    0 => c.self_damage_attack = 1,
                    1 => c.self_damage_draw = 1,
                    2 => c.kind = game_model::CardKind::Spell,
                    3 => {
                        c.self_damage_attack = 0;
                        c.self_damage_draw = 2;
                    }
                    _ => {
                        c.self_damage_attack = 0;
                        c.self_damage_draw = 1;
                        c.kind = game_model::CardKind::Spell;
                    }
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod enrage_bodies_content_tests {
    use super::*;
    #[test]
    fn enrage_bodies_reuse_rules_and_preserve_all_prior_definitions() {
        for (new, old) in [
            (
                classic_enrage_bodies().unwrap(),
                classic_gurubashi().unwrap(),
            ),
            (tgt_enrage_bodies().unwrap(), tgt_gurubashi().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let a = new.card(&"EX1_390".into()).unwrap();
            let b = new.card(&"EX1_009".into()).unwrap();
            assert_eq!((a.cost, a.attack, a.health, a.damaged_attack), (3, 2, 3, 3));
            assert!(a.keywords.contains(&game_model::Keyword::Taunt));
            assert_eq!((b.cost, b.attack, b.health, b.damaged_attack), (1, 1, 1, 5));
            assert_eq!(b.rarity, Some(game_model::Rarity::Rare));
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class).unwrap(),
                    fixed_deck_for(&old.identity().release_id, class).unwrap()
                );
            }
        }
    }
}

#[cfg(test)]
mod group_heal_content_tests {
    use super::*;
    #[test]
    fn group_heal_is_only_untargeted_single_minion_battlecry_and_preserves_parent() {
        for (new, old) in [
            (
                classic_group_heal().unwrap(),
                classic_enrage_bodies().unwrap(),
            ),
            (tgt_group_heal().unwrap(), tgt_enrage_bodies().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"DS1_055".into()).unwrap();
            assert_eq!((c.cost, c.attack, c.health), (5, 4, 5));
            assert_eq!(
                c.effects,
                vec![game_model::EffectOp::HealFriendlyCharacters { amount: 2 }]
            );
            for mutation in 0..6 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"DS1_055".into()).unwrap();
                match mutation {
                    0 => c.kind = game_model::CardKind::Spell,
                    1 => {
                        c.effects = vec![game_model::EffectOp::HealFriendlyCharacters { amount: 3 }]
                    }
                    2 => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                    3 => {
                        c.targeting = Some(game_model::Targeting {
                            kind: game_model::TargetKind::Character,
                            requirement: game_model::TargetRequirement::Required,
                        })
                    }
                    4 => {
                        c.deathrattle = c.effects.clone();
                        c.effects.clear();
                    }
                    _ => {
                        c.end_of_turn = c.effects.clone();
                        c.effects.clear();
                    }
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod auctioneer_content_tests {
    use super::*;
    #[test]
    fn auctioneer_keeps_era_costs_and_rejects_non_minion_or_multiple_draws() {
        for (new, old, cost, revision) in [
            (
                classic_auctioneer().unwrap(),
                classic_group_heal().unwrap(),
                5,
                "4944-r1",
            ),
            (
                tgt_auctioneer().unwrap(),
                tgt_group_heal().unwrap(),
                6,
                "7234-r1",
            ),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"EX1_095".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.spell_cast_draw),
                (cost, 4, 4, 1)
            );
            assert_eq!(c.revision, revision);
            assert_eq!(c.rarity, Some(game_model::Rarity::Rare));
            for mutation in 0..2 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_095".into()).unwrap();
                if mutation == 0 {
                    c.spell_cast_draw = 2;
                } else {
                    c.kind = game_model::CardKind::Spell;
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod blademaster_content_tests {
    use super::*;
    #[test]
    fn self_damage_is_single_untargeted_minion_battlecry_and_prior_cards_stay_equal() {
        for (new, old) in [
            (
                classic_blademaster().unwrap(),
                classic_auctioneer().unwrap(),
            ),
            (tgt_blademaster().unwrap(), tgt_auctioneer().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            let c = new.card(&"CS2_181".into()).unwrap();
            assert_eq!((c.cost, c.attack, c.health), (3, 4, 7));
            assert_eq!(
                c.effects,
                vec![game_model::EffectOp::DamageSelf { amount: 4 }]
            );
            for mutation in 0..6 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"CS2_181".into()).unwrap();
                match mutation {
                    0 => c.kind = game_model::CardKind::Spell,
                    1 => c.effects = vec![game_model::EffectOp::DamageSelf { amount: 3 }],
                    2 => c.effects.push(game_model::EffectOp::Draw { count: 1 }),
                    3 => {
                        c.targeting = Some(game_model::Targeting {
                            kind: game_model::TargetKind::Minion,
                            requirement: game_model::TargetRequirement::Required,
                        })
                    }
                    4 => {
                        c.deathrattle = c.effects.clone();
                        c.effects.clear();
                    }
                    _ => {
                        c.end_of_turn = c.effects.clone();
                        c.effects.clear();
                    }
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod small_stack_presets_tests {
    use super::*;
    #[test]
    fn newest_presets_fit_a_windows_main_thread_sized_stack() {
        std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(|| {
                for (release, parent) in [
                    ("classic-4944-giants-v1", "classic-4944-questing-control-v1"),
                    ("tgt-9786-giants-v1", "tgt-9786-questing-control-v1"),
                    (
                        "classic-4944-blademaster-v1",
                        "classic-4944-raging-worgen-v1",
                    ),
                    ("tgt-9786-blademaster-v1", "tgt-9786-raging-worgen-v1"),
                ] {
                    for class in [Class::Mage, Class::Warrior] {
                        assert_eq!(
                            fixed_deck_for(release, class).unwrap(),
                            fixed_deck_for(parent, class).unwrap()
                        );
                    }
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }
}

#[cfg(test)]
mod self_damage_deck_tests {
    use super::*;
    #[test]
    fn curated_decks_keep_old_definitions_and_fit_small_stack_with_intended_packages() {
        std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(|| {
                for (new, old) in [
                    (
                        classic_self_damage_decks().unwrap(),
                        classic_blademaster().unwrap(),
                    ),
                    (tgt_self_damage_decks().unwrap(), tgt_blademaster().unwrap()),
                ] {
                    assert_eq!(new.cards(), old.cards());
                    assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
                    for class in [Class::Mage, Class::Warrior] {
                        let deck = fixed_deck_for(&new.identity().release_id, class).unwrap();
                        assert_eq!(deck.len(), 30);
                        for id in ["CS2_181", "DS1_055", "EX1_007"] {
                            assert!(deck.iter().any(|c| c.0 == id));
                        }
                        if class == Class::Warrior {
                            for id in ["EX1_399", "EX1_390", "EX1_400"] {
                                assert!(deck.iter().any(|c| c.0 == id));
                            }
                            assert_eq!(deck.iter().filter(|c| c.0 == "EX1_007").count(), 2);
                        } else {
                            assert!(deck.iter().any(|c| c.0 == "EX1_095"));
                        }
                        assert_ne!(
                            deck,
                            fixed_deck_for(&old.identity().release_id, class).unwrap()
                        );
                    }
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }
}

#[cfg(test)]
mod battlecry_summon_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn summon_battlecry_limits_tokens_and_preserves_old_definitions_and_decks() {
        for (new, old) in [
            (
                classic_battlecry_summon().unwrap(),
                classic_self_damage_decks().unwrap(),
            ),
            (
                tgt_battlecry_summon().unwrap(),
                tgt_self_damage_decks().unwrap(),
            ),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 4);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            for id in ["CS2_boar", "EX1_025t"] {
                assert!(!new.card(&id.into()).unwrap().collectible);
            }
            for mutation in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"CS2_196".into()).unwrap();
                match mutation {
                    0 => {
                        c.effects = vec![EffectOp::SummonToken {
                            card: "CS2_boar".into(),
                            count: 2,
                        }]
                    }
                    1 => c.effects.push(EffectOp::Draw { count: 1 }),
                    2 => {
                        c.targeting = Some(Targeting {
                            kind: TargetKind::Minion,
                            requirement: TargetRequirement::Required,
                        })
                    }
                    3 => {
                        c.effects = vec![EffectOp::SummonToken {
                            card: "CS2_120".into(),
                            count: 1,
                        }]
                    }
                    _ => c.kind = CardKind::Weapon,
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod battlecry_summon_bodies_content_tests {
    use super::*;
    #[test]
    fn summon_bodies_keep_old_cards_presets_and_zero_cost_noncollectible_scout() {
        for (new, old) in [
            (
                classic_battlecry_summon_bodies().unwrap(),
                classic_battlecry_summon().unwrap(),
            ),
            (
                tgt_battlecry_summon_bodies().unwrap(),
                tgt_battlecry_summon().unwrap(),
            ),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 4);
            assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            for (id, cost, attack, health, collectible) in [
                ("EX1_506", 2, 2, 1, true),
                ("EX1_506a", 0, 1, 1, false),
                ("CS2_151", 5, 4, 4, true),
                ("CS2_152", 1, 2, 2, false),
            ] {
                let c = new.card(&id.into()).unwrap();
                assert_eq!(
                    (c.cost, c.attack, c.health, c.collectible),
                    (cost, attack, health, collectible)
                );
            }
        }
    }
}

#[cfg(test)]
mod frostwolf_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn frostwolf_keeps_old_definitions_and_requires_standalone_untargeted_battlecry() {
        for (new, old) in [
            (
                classic_frostwolf().unwrap(),
                classic_battlecry_summon_bodies().unwrap(),
            ),
            (
                tgt_frostwolf().unwrap(),
                tgt_battlecry_summon_bodies().unwrap(),
            ),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            for mutation in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"CS2_226".into()).unwrap();
                match mutation {
                    0 => c.kind = CardKind::Spell,
                    1 => c.effects.push(EffectOp::Draw { count: 1 }),
                    2 => {
                        c.targeting = Some(Targeting {
                            kind: TargetKind::Minion,
                            requirement: TargetRequirement::Required,
                        })
                    }
                    3 => {
                        c.deathrattle = c.effects.clone();
                        c.effects.clear();
                    }
                    _ => {
                        c.end_of_turn = c.effects.clone();
                        c.effects.clear();
                    }
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod bloodsail_raider_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn raider_preserves_previous_cards_and_requires_single_untargeted_minion_battlecry() {
        for (new, old) in [
            (
                classic_bloodsail_raider().unwrap(),
                classic_frostwolf().unwrap(),
            ),
            (tgt_bloodsail_raider().unwrap(), tgt_frostwolf().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            for mutation in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"NEW1_018".into()).unwrap();
                match mutation {
                    0 => c.kind = CardKind::Spell,
                    1 => c.effects.push(EffectOp::Draw { count: 1 }),
                    2 => {
                        c.targeting = Some(Targeting {
                            kind: TargetKind::Minion,
                            requirement: TargetRequirement::Required,
                        })
                    }
                    3 => {
                        c.deathrattle = c.effects.clone();
                        c.effects.clear();
                    }
                    _ => {
                        c.end_of_turn = c.effects.clone();
                        c.effects.clear();
                    }
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod deckhand_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn deckhand_is_conditional_charge_only_and_keeps_existing_cards_presets() {
        for (new, old) in [
            (
                classic_deckhand().unwrap(),
                classic_bloodsail_raider().unwrap(),
            ),
            (tgt_deckhand().unwrap(), tgt_bloodsail_raider().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"CS2_146".into()).unwrap();
            assert_eq!(c.keywords, vec![Keyword::ChargeWhileWeapon]);
            assert!(c.effects.is_empty());
            for mutation in 0..3 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"CS2_146".into()).unwrap();
                match mutation {
                    0 => c.keywords.push(Keyword::Charge),
                    1 => {
                        c.kind = CardKind::Spell;
                        c.attack = 0;
                        c.health = 0;
                    }
                    _ => c.keywords.push(Keyword::ChargeWhileWeapon),
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod corsair_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn corsair_preserves_previous_cards_presets_and_requires_standalone_untargeted_battlecry() {
        for (new, old) in [
            (classic_corsair().unwrap(), classic_deckhand().unwrap()),
            (tgt_corsair().unwrap(), tgt_deckhand().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"NEW1_025".into()).unwrap();
            assert_eq!(c.rarity, Some(Rarity::Rare));
            assert_eq!((c.cost, c.attack, c.health), (1, 1, 2));
            for mutation in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"NEW1_025".into()).unwrap();
                match mutation {
                    0 => c.kind = CardKind::Spell,
                    1 => c.effects.push(EffectOp::Draw { count: 1 }),
                    2 => {
                        c.targeting = Some(Targeting {
                            kind: TargetKind::Minion,
                            requirement: TargetRequirement::Required,
                        })
                    }
                    3 => {
                        c.deathrattle = c.effects.clone();
                        c.effects.clear();
                    }
                    _ => {
                        c.end_of_turn = c.effects.clone();
                        c.effects.clear();
                    }
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod dread_corsair_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn dread_corsair_adds_only_own_weapon_cost_minion_and_preserves_old_defs_presets() {
        for (new, old) in [
            (classic_dread_corsair().unwrap(), classic_corsair().unwrap()),
            (tgt_dread_corsair().unwrap(), tgt_corsair().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"NEW1_022".into()).unwrap();
            assert_eq!(c.cost_reduction, Some(CostReduction::WeaponAttack));
            assert_eq!(c.keywords, vec![Keyword::Taunt]);
            assert_eq!((c.cost, c.attack, c.health), (4, 3, 3));
            for mutation in 0..3 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"NEW1_022".into()).unwrap();
                match mutation {
                    0 => {
                        c.kind = CardKind::Spell;
                        c.attack = 0;
                        c.health = 0;
                        c.keywords.clear();
                    }
                    1 => c.collectible = false,
                    _ => c.cost = 0,
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod questing_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn questing_keeps_old_definitions_zero_omission_and_bounds_trigger_to_one_on_minion() {
        for (new, old) in [
            (
                classic_questing().unwrap(),
                classic_dread_corsair().unwrap(),
            ),
            (tgt_questing().unwrap(), tgt_dread_corsair().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
                assert!(!serde_json::to_value(c)
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .contains_key("card_play_stats"));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"EX1_044".into()).unwrap();
            assert_eq!(c.card_play_stats, 1);
            assert_eq!(
                (c.cost, c.attack, c.health, c.rarity),
                (3, 2, 2, Some(Rarity::Rare))
            );
            for mutation in 0..2 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_044".into()).unwrap();
                if mutation == 0 {
                    c.card_play_stats = 2;
                } else {
                    c.kind = CardKind::Spell;
                    c.attack = 0;
                    c.health = 0;
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod control_charge_fix_content_tests {
    use super::*;
    #[test]
    fn corrected_control_profiles_copy_parent_card_bytes_and_presets_without_rewriting_legacy() {
        for (new, old) in [
            (
                classic_control_charge_fix().unwrap(),
                classic_self_damage_decks().unwrap(),
            ),
            (
                tgt_control_charge_fix().unwrap(),
                tgt_self_damage_decks().unwrap(),
            ),
            (
                classic_questing_control_fix().unwrap(),
                classic_questing().unwrap(),
            ),
            (tgt_questing_control_fix().unwrap(), tgt_questing().unwrap()),
        ] {
            assert_eq!(new.cards(), old.cards());
            assert_ne!(new.identity().ruleset_id, old.identity().ruleset_id);
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
        }
    }
}

#[cfg(test)]
mod giants_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn giants_preserve_parents_presets_and_only_allow_high_cost_with_hero_reduction() {
        for (new, old) in [
            (
                classic_giants().unwrap(),
                classic_questing_control_fix().unwrap(),
            ),
            (tgt_giants().unwrap(), tgt_questing_control_fix().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            for (id, cost, reduction) in [
                ("EX1_620", 20, CostReduction::HeroDamage),
                ("EX1_586", 10, CostReduction::MinionsOnBattlefield),
            ] {
                let c = new.card(&id.into()).unwrap();
                assert_eq!(
                    (c.cost, c.attack, c.health, c.rarity),
                    (cost, 8, 8, Some(Rarity::Epic))
                );
                assert_eq!(c.cost_reduction, Some(reduction));
            }
            for mutation in 0..4 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_620".into()).unwrap();
                match mutation {
                    0 => c.cost_reduction = None,
                    1 => c.cost = 31,
                    2 => {
                        c.kind = CardKind::Spell;
                        c.attack = 0;
                        c.health = 0;
                    }
                    _ => c.collectible = false,
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod mountain_giant_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn mountain_giant_preserves_all_released_definitions_and_bounds_high_hand_cost() {
        for (new, old) in [
            (classic_mountain_giant().unwrap(), classic_giants().unwrap()),
            (tgt_mountain_giant().unwrap(), tgt_giants().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"EX1_105".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.rarity, c.cost_reduction),
                (
                    12,
                    8,
                    8,
                    Some(Rarity::Epic),
                    Some(CostReduction::OtherCardsInHand)
                )
            );
            for mutation in 0..4 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_105".into()).unwrap();
                match mutation {
                    0 => c.cost = 13,
                    1 => c.cost_reduction = None,
                    2 => {
                        c.kind = CardKind::Spell;
                        c.attack = 0;
                        c.health = 0;
                    }
                    _ => c.collectible = false,
                };
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod adjacent_taunt_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn adjacent_taunt_sources_preserve_old_definitions_and_restrict_standalone_battlecry_shape() {
        for (new, old) in [
            (
                classic_adjacent_taunt().unwrap(),
                classic_mountain_giant().unwrap(),
            ),
            (tgt_adjacent_taunt().unwrap(), tgt_mountain_giant().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            for (id, cost, stats) in [("EX1_058", 2, 0), ("EX1_093", 4, 1)] {
                let c = new.card(&id.into()).unwrap();
                assert_eq!(
                    (c.cost, c.attack, c.health, c.rarity),
                    (cost, 2, 3, Some(Rarity::Rare))
                );
                assert_eq!(c.effects, vec![EffectOp::GrantAdjacentTaunt { stats }]);
            }
            for mutation in 0..5 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_058".into()).unwrap();
                match mutation {
                    0 => c.effects = vec![EffectOp::GrantAdjacentTaunt { stats: 2 }],
                    1 => c.effects.push(EffectOp::Draw { count: 1 }),
                    2 => {
                        c.kind = CardKind::Spell;
                        c.attack = 0;
                        c.health = 0;
                    }
                    3 => {
                        c.targeting = Some(Targeting {
                            kind: TargetKind::Minion,
                            requirement: TargetRequirement::Required,
                        })
                    }
                    _ => {
                        c.deathrattle = c.effects.clone();
                        c.effects.clear();
                    }
                };
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod coldlight_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn coldlight_preserves_parents_and_limits_symmetric_draw_to_two_card_battlecry() {
        for (new, old) in [
            (
                classic_coldlight().unwrap(),
                classic_adjacent_taunt().unwrap(),
            ),
            (tgt_coldlight().unwrap(), tgt_adjacent_taunt().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"EX1_050".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.rarity),
                (3, 2, 2, Some(Rarity::Rare))
            );
            assert_eq!(c.effects, vec![EffectOp::DrawForBothPlayers { count: 2 }]);
            for mutation in 0..4 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_050".into()).unwrap();
                match mutation {
                    0 => c.effects = vec![EffectOp::DrawForBothPlayers { count: 1 }],
                    1 => {
                        c.kind = CardKind::Spell;
                        c.attack = 0;
                        c.health = 0;
                    }
                    2 => c.effects.push(EffectOp::Draw { count: 1 }),
                    _ => {
                        c.deathrattle = c.effects.clone();
                        c.effects.clear();
                    }
                };
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod warden_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn warden_reuses_taunt_and_keeps_old_definitions_rules_and_presets() {
        for (new, old) in [
            (classic_warden().unwrap(), classic_coldlight().unwrap()),
            (tgt_warden().unwrap(), tgt_coldlight().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            assert_eq!(new.identity().ruleset_id, old.identity().ruleset_id);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"EX1_396".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.rarity),
                (4, 1, 7, Some(Rarity::Common))
            );
            assert_eq!(c.keywords, vec![Keyword::Taunt]);
            assert!(c.effects.is_empty());
        }
    }
}

#[cfg(test)]
mod watcher_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn watcher_keeps_parents_presets_and_cannot_attack_minion_identity() {
        for (new, old) in [
            (classic_watcher().unwrap(), classic_warden().unwrap()),
            (tgt_watcher().unwrap(), tgt_warden().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"EX1_045".into()).unwrap();
            assert_eq!(
                (c.cost, c.attack, c.health, c.rarity),
                (2, 4, 5, Some(Rarity::Rare))
            );
            assert_eq!(c.keywords, vec![Keyword::CantAttack]);
            assert!(c.effects.is_empty());
            let mut cards = new.cards().clone();
            let c = cards.get_mut(&"EX1_045".into()).unwrap();
            c.kind = CardKind::Spell;
            c.attack = 0;
            c.health = 0;
            assert!(
                ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into()).is_err()
            );
        }
    }
}

#[cfg(test)]
mod heroic_strike_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn heroic_strike_keeps_parents_presets_and_rejects_targeted_or_nonspell_temporary_attack() {
        for (new, old) in [
            (classic_heroic_strike().unwrap(), classic_watcher().unwrap()),
            (tgt_heroic_strike().unwrap(), tgt_watcher().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"CS2_105".into()).unwrap();
            assert_eq!(
                (c.cost, c.class, c.kind, c.rarity),
                (2, Class::Warrior, CardKind::Spell, Some(Rarity::Free))
            );
            assert_eq!(
                c.effects,
                vec![EffectOp::GainHeroAttackThisTurn { amount: 4 }]
            );
            assert!(c.targeting.is_none());
            for invalid in 0..4 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"CS2_105".into()).unwrap();
                match invalid {
                    0 => {
                        c.kind = CardKind::Minion;
                        c.attack = 1;
                        c.health = 1;
                    }
                    1 => {
                        c.targeting = Some(Targeting {
                            kind: TargetKind::Character,
                            requirement: TargetRequirement::Required,
                        })
                    }
                    2 => c.effects = vec![EffectOp::GainHeroAttackThisTurn { amount: 5 }],
                    _ => c.deathrattle = c.effects.clone(),
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod upgrade_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn upgrade_preserves_parents_and_requires_same_class_noncollectible_weapon() {
        for (new, old) in [
            (classic_upgrade().unwrap(), classic_heroic_strike().unwrap()),
            (tgt_upgrade().unwrap(), tgt_heroic_strike().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 2);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"EX1_409".into()).unwrap();
            assert_eq!(
                (c.cost, c.rarity, c.class),
                (1, Some(Rarity::Rare), Class::Warrior)
            );
            let t = new.card(&"EX1_409t".into()).unwrap();
            assert_eq!(
                (t.attack, t.durability, t.rarity, t.collectible),
                (1, 3, None, false)
            );
            assert!(!fixed_deck_for(&new.identity().release_id, Class::Warrior)
                .unwrap()
                .contains(&"EX1_409t".into()));
            for invalid in 0..3 {
                let mut cards = new.cards().clone();
                if invalid == 0 {
                    cards.get_mut(&"EX1_409t".into()).unwrap().collectible = true;
                } else if invalid == 1 {
                    cards.get_mut(&"EX1_409t".into()).unwrap().class = Class::Mage;
                } else {
                    cards.get_mut(&"EX1_409".into()).unwrap().kind = CardKind::Minion;
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod warsong_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn warsong_preserves_parents_and_allows_only_typed_minion_threshold_three() {
        for (new, old) in [
            (classic_warsong().unwrap(), classic_upgrade().unwrap()),
            (tgt_warsong().unwrap(), tgt_upgrade().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"EX1_084".into()).unwrap();
            assert_eq!(
                (
                    c.cost,
                    c.attack,
                    c.health,
                    c.rarity,
                    c.friendly_summon_charge_max_attack
                ),
                (3, 2, 3, Some(Rarity::Free), 3)
            );
            for bad in 0..3 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"EX1_084".into()).unwrap();
                if bad == 0 {
                    c.friendly_summon_charge_max_attack = 4;
                } else if bad == 1 {
                    c.kind = CardKind::Spell;
                    c.attack = 0;
                    c.health = 0;
                } else {
                    c.effects = vec![EffectOp::Draw { count: 1 }];
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod commanding_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn commanding_shout_preserves_parent_and_requires_standalone_untargeted_spell() {
        for (new, old) in [
            (
                classic_commanding_shout().unwrap(),
                classic_warsong().unwrap(),
            ),
            (tgt_commanding_shout().unwrap(), tgt_warsong().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let c = new.card(&"NEW1_036".into()).unwrap();
            assert_eq!(
                (c.cost, c.rarity, c.kind),
                (2, Some(Rarity::Rare), CardKind::Spell)
            );
            assert_eq!(c.effects, vec![EffectOp::CommandingShout]);
            for bad in 0..3 {
                let mut cards = new.cards().clone();
                let c = cards.get_mut(&"NEW1_036".into()).unwrap();
                if bad == 0 {
                    c.kind = CardKind::Minion;
                    c.attack = 1;
                    c.health = 1;
                } else if bad == 1 {
                    c.targeting = Some(Targeting {
                        kind: TargetKind::Character,
                        requirement: TargetRequirement::Required,
                    });
                } else {
                    c.effects.push(EffectOp::Draw { count: 1 });
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod antonidas_content_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn antonidas_preserves_existing_fireball_and_accepts_only_fixed_mage_spell_generation() {
        for (new, old) in [
            (
                classic_antonidas().unwrap(),
                classic_commanding_shout().unwrap(),
            ),
            (tgt_antonidas().unwrap(), tgt_commanding_shout().unwrap()),
        ] {
            assert_eq!(new.cards().len(), old.cards().len() + 1);
            for (id, c) in old.cards() {
                assert_eq!(new.card(id), Some(c));
            }
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class),
                    fixed_deck_for(&old.identity().release_id, class)
                );
            }
            let a = new.card(&"EX1_559".into()).unwrap();
            assert_eq!(
                (a.cost, a.attack, a.health, a.rarity),
                (7, 5, 7, Some(Rarity::Legendary))
            );
            assert_eq!(a.spell_cast_add_card, Some("CS2_029".into()));
            for bad in 0..4 {
                let mut cards = new.cards().clone();
                let a = cards.get_mut(&"EX1_559".into()).unwrap();
                match bad {
                    0 => a.spell_cast_add_card = Some("CS2_034".into()),
                    1 => a.class = Class::Warrior,
                    2 => a.effects = vec![EffectOp::Draw { count: 1 }],
                    _ => {
                        cards.remove(&"CS2_029".into());
                    }
                }
                assert!(
                    ContentCatalog::checked_parts(new.manifest().clone(), cards, "bad".into())
                        .is_err()
                );
            }
        }
    }
}

#[cfg(test)]
mod secret_schema_foundation_tests {
    use super::*;
    use game_model::*;
    #[test]
    fn ice_barrier_snapshots_preserve_existing_definitions_and_presets() {
        for (new, old) in [
            (classic_ice_barrier().unwrap(), classic_antonidas().unwrap()),
            (tgt_ice_barrier().unwrap(), tgt_antonidas().unwrap()),
        ] {
            for (id, def) in old.cards() {
                assert_eq!(new.card(id), Some(def));
            }
            let secret = new.card(&"EX1_289".into()).unwrap();
            assert_eq!(
                (secret.cost, secret.class, secret.kind, secret.rarity),
                (3, Class::Mage, CardKind::Spell, Some(Rarity::Common))
            );
            assert_eq!(
                secret.secret,
                Some(SecretEffect::HeroAttackedArmor { amount: 8 })
            );
            for class in [Class::Mage, Class::Warrior] {
                assert_eq!(
                    fixed_deck_for(&new.identity().release_id, class).unwrap(),
                    fixed_deck_for(&old.identity().release_id, class).unwrap()
                );
            }
        }
    }
    #[test]
    fn first_secret_schema_accepts_only_standalone_eight_armor_mage_spell() {
        let base = tgt_antonidas().unwrap();
        let mut cards = base.cards().clone();
        let mut manifest = base.manifest().clone();
        let mut secret = cards[&CardId::from("CS2_029")].clone();
        secret.id = "TEST_SECRET_SCHEMA".into();
        secret.effects.clear();
        secret.targeting = None;
        secret.secret = Some(SecretEffect::HeroAttackedArmor { amount: 8 });
        manifest.card_ids.push(secret.id.clone());
        cards.insert(secret.id.clone(), secret.clone());
        assert!(
            ContentCatalog::checked_parts(manifest.clone(), cards.clone(), "test".into()).is_ok()
        );
        for bad in 0..4 {
            let mut candidate = secret.clone();
            match bad {
                0 => candidate.secret = Some(SecretEffect::HeroAttackedArmor { amount: 7 }),
                1 => candidate.class = Class::Warrior,
                2 => candidate.effects = vec![EffectOp::Armor { amount: 8 }],
                _ => {
                    candidate.targeting = Some(Targeting {
                        kind: TargetKind::Hero,
                        requirement: TargetRequirement::Required,
                    })
                }
            }
            let mut invalid = cards.clone();
            invalid.insert(candidate.id.clone(), candidate);
            assert!(
                ContentCatalog::checked_parts(manifest.clone(), invalid, "bad".into()).is_err()
            );
        }
        // The existing snapshots still have no secret; this validates only schema.
        assert!(base.cards().values().all(|c| c.secret.is_none()));
    }
}
