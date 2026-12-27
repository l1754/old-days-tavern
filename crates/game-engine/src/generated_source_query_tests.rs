//! Public query probes only; DTO changes below are not legal-gameplay evidence.
use super::*;

fn public_query_view(content: &ContentCatalog, classes: [Class; 2]) -> PlayerObservation {
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    Game::new(
        Arc::new(content.clone()),
        GameConfig {
            seed: 46,
            classes,
            decks,
        },
    )
    .unwrap()
    .observe(PlayerId::One)
}

#[test]
fn v117_query_excludes_unreachable_tokens_and_preserves_other_candidates() {
    let content = game_content::classic_classes_v46().unwrap();
    let view = public_query_view(&content, [Class::Mage, Class::Paladin]);
    for class in [Class::Mage, Class::Paladin] {
        let upper = generated_hand_choices(&content, class).unwrap();
        assert!(upper.contains(&CardId::from("EX1_317t")));
        assert!(upper.contains(&CardId::from("EX1_tk34")));
        let expected: Vec<_> = upper
            .into_iter()
            .filter(|id| id.0 != "EX1_317t" && id.0 != "EX1_tk34")
            .collect();
        assert_eq!(
            generated_hand_choices_for_view(&content, class, &view).unwrap(),
            expected
        );
    }
}

#[test]
fn v117_query_keeps_sense_imp_with_public_warlock_source() {
    let content = game_content::classic_classes_v46().unwrap();
    let view = public_query_view(&content, [Class::Mage, Class::Warlock]);
    for class in [Class::Mage, Class::Warlock] {
        let choices = generated_hand_choices_for_view(&content, class, &view).unwrap();
        assert!(choices.contains(&CardId::from("EX1_317t")));
        assert!(!choices.contains(&CardId::from("EX1_tk34")));
    }
}

#[test]
fn v117_infernal_query_requires_public_jaraxxus_id_dto_probe() {
    let content = game_content::classic_classes_v46().unwrap();
    let mut view = public_query_view(&content, [Class::Mage, Class::Paladin]);
    // Deliberate query-only DTO probe, not a valid hero replacement or prefix.
    view.players[0].hero_power_card_id = Some("EX1_tk33".into());
    assert!(
        !generated_hand_choices_for_view(&content, Class::Mage, &view)
            .unwrap()
            .contains(&CardId::from("EX1_tk34"))
    );
    for owner in PlayerId::ALL {
        let mut with_hero = view.clone();
        with_hero.players[owner.index()].hero_card_id = Some("EX1_323h".into());
        assert!(
            generated_hand_choices_for_view(&content, Class::Mage, &with_hero)
                .unwrap()
                .contains(&CardId::from("EX1_tk34"))
        );
    }
}

#[test]
fn legacy_query_matches_view_free_upper_bound_through_level_116() {
    let current = game_content::classic_classes_v46().unwrap();
    let mut view = public_query_view(&current, [Class::Mage, Class::Paladin]);
    // The old-profile path must not apply the new view predicates at all.
    view.players[0].class = Class::Neutral;
    for content in [
        game_content::classic_slice().unwrap(),
        game_content::classic_classes_v45().unwrap(),
    ] {
        for class in [Class::Mage, Class::Paladin] {
            assert_eq!(
                generated_hand_choices_for_view(&content, class, &view).unwrap(),
                generated_hand_choices(&content, class).unwrap()
            );
        }
    }
}

#[test]
fn v117_query_propagates_base_and_source_errors() {
    let content = game_content::classic_classes_v46().unwrap();
    let mut view = public_query_view(&content, [Class::Mage, Class::Paladin]);
    assert!(matches!(
        generated_hand_choices_for_view(&content, Class::Neutral, &view),
        Err(RuleError::InvalidDeck)
    ));
    // Invalid DTO solely to test propagation, never a reachable-game claim.
    view.players[0].class = Class::Neutral;
    assert!(matches!(
        generated_hand_choices_for_view(&content, Class::Mage, &view),
        Err(RuleError::InvalidDeck)
    ));
}
