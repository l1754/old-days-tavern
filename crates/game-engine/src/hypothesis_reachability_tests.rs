//! Regression fixtures use only known synthetic games, never hidden witness data.
#[path = "hypothesis_return_source_tests.rs"]
mod return_source_tests;
#[path = "hypothesis_secret_source_tests.rs"]
mod secret_source_tests;
#[test]
fn reconstruction_opening_coin_is_hand_only_and_never_constructed() {
    let g = fixture(
        game_content::tgt_heroic_strike().unwrap(),
        [Class::Warrior; 2],
        [&[], &[]],
    );
    assert_eq!(
        g.state
            .players
            .iter()
            .flat_map(|p| &p.hand)
            .filter(|c| c.card.0 == "GAME_005")
            .count(),
        1
    );
    exact(&g);
    let mut hidden = known_fixture_hypothesis(&g);
    hidden.decks[0][0] = "GAME_005".into();
    assert!(
        Game::from_hypothesis(g.content.clone(), &g.observe(g.active_player()), hidden).is_err()
    );
}
#[test]
fn reconstruction_returned_polymorph_token_requires_actual_catalog_source() {
    let mut g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Mage, Class::Warrior],
        [&["CS2_120", "CS2_022", "EX1_049"], &[]],
    );
    play(&mut g, PlayerId::One, "CS2_120", None);
    let body = g.p(PlayerId::One).board[0].card.id;
    play(
        &mut g,
        PlayerId::One,
        "CS2_022",
        Some(InternalTarget::Minion(body)),
    );
    let sheep = g.p(PlayerId::One).board[0].card.id;
    play(
        &mut g,
        PlayerId::One,
        "EX1_049",
        Some(InternalTarget::Minion(sheep)),
    );
    assert!(g
        .observe(PlayerId::One)
        .hand
        .iter()
        .any(|card| card.card_id.0 == "CS2_tk1"));
    exact(&g);
    let c = game_content::classic_classes_v43().unwrap();
    let mut cards = c.cards().clone();
    cards.remove(&CardId::from("CS2_022"));
    let mut manifest = c.manifest().clone();
    manifest.card_ids.retain(|id| id.0 != "CS2_022");
    let no_source =
        ContentCatalog::checked_parts(manifest, cards, "without-polymorph".into()).unwrap();
    assert!(!generated_hand_choices(&no_source, Class::Mage)
        .unwrap()
        .contains(&"CS2_tk1".into()));
    let mut g = fixture(no_source, [Class::Mage, Class::Warrior], [&[], &[]]);
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(PlayerId::One).hand.push(CardInstance {
        id,
        card: "CS2_tk1".into(),
        cost_reduction: 0,
        cost_increase: 0,
    });
    g.refresh_handles();
    assert!(rebuild(&g).is_err());
}
use super::*;
use crate::tests::{apply, begin, hand, set_active};
fn deck(content: &ContentCatalog, class: Class, required: &[&str]) -> Vec<CardId> {
    let mut cards: Vec<CardId> = required.iter().map(|id| CardId::from(*id)).collect();
    for choice in deck_rules(content, class).unwrap().choices {
        while cards.len() < 30
            && cards.iter().filter(|id| **id == choice.card_id).count()
                < usize::from(choice.max_copies)
        {
            cards.push(choice.card_id.clone());
        }
    }
    assert!(inspect_deck(content, class, &cards).is_empty());
    cards
}
fn fixture(content: ContentCatalog, classes: [Class; 2], required: [&[&str]; 2]) -> Game {
    let decks = std::array::from_fn(|i| deck(&content, classes[i], required[i]));
    let mut g = Game::new(
        Arc::new(content),
        GameConfig {
            seed: 71,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, p: PlayerId, id: &str, target: Option<InternalTarget>) -> Transition {
    assert_eq!(g.active_player(), p);
    let h = hand(g, p, id);
    let target = target.map(|t| match t {
        InternalTarget::Hero(p) => Target::Hero(p),
        InternalTarget::Minion(id) => Target::Minion(g.handle(p, id)),
    });
    let action = g
        .observe(p)
        .legal_actions
        .iter()
        .find(
            |entry| matches!(entry.action,Action::PlayCard{card,target:t,..}if card==h&&t==target),
        )
        .unwrap_or_else(|| panic!("no legal action for {id}"))
        .action
        .clone();
    apply(g, p, action)
}
fn known_fixture_hypothesis(g: &Game) -> HiddenHypothesis {
    let p = g.active_player();
    HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g.p(p.other()).hand.iter().map(|c| c.card.clone()).collect(),
        opponent_secrets: g
            .p(p.other())
            .secrets
            .iter()
            .map(|s| s.card.card.clone())
            .collect(),
        simulation_seed: 5,
    }
}
fn rebuild(g: &Game) -> Result<Game, RuleError> {
    Game::from_hypothesis(
        g.content.clone(),
        &g.observe(g.active_player()),
        known_fixture_hypothesis(g),
    )
}
fn exact(g: &Game) {
    let before = g.full_information_digest();
    let view = g.observe(g.active_player());
    assert_eq!(rebuild(g).unwrap().observe(g.active_player()), view);
    assert_eq!(g.full_information_digest(), before);
    let wire = serde_json::to_string(&view).unwrap();
    assert!(!wire.contains("\"seed\":"));
    assert!(!wire.contains("\"rng\":"));
}
#[test]
fn reconstruction_druid_real_power_claw_bite_roar_and_power_of_wild() {
    for (power, spells, expected) in [
        (true, vec![], 1),
        (false, vec!["CS2_005"], 2),
        (true, vec!["CS2_005"], 3),
        (false, vec!["EX1_570"], 4),
        (true, vec!["EX1_570"], 5),
        (false, vec!["CS2_011"], 2),
        (true, vec!["CS2_011"], 3),
        (false, vec!["EX1_160"], 0),
    ] {
        let mut g = fixture(
            game_content::classic_classes_v43().unwrap(),
            [Class::Druid, Class::Mage],
            [&["CS2_005", "EX1_570", "CS2_011", "EX1_160"], &[]],
        );
        if power {
            apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
        }
        for id in spells {
            play(&mut g, PlayerId::One, id, None);
        }
        assert_eq!(g.p(PlayerId::One).hero_attack_bonus, expected);
        exact(&g);
    }
}
#[test]
fn reconstruction_mage_copied_bite_after_cho_dies_and_venture_cost_tax() {
    let mut g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Mage, Class::Druid],
        [&["EX1_100", "CS2_227", "EX1_557"], &["EX1_570", "EX1_173"]],
    );
    hand(&mut g, PlayerId::One, "EX1_557");
    let played = play(&mut g, PlayerId::One, "EX1_100", None);
    assert!(played
        .events
        .iter()
        .any(|e| matches!(e,PlayerEvent::Played{card,..}if card.0=="EX1_100")));
    let cho = g.p(PlayerId::One).board[0].card.id;
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "EX1_570", None);
    play(
        &mut g,
        PlayerId::Two,
        "EX1_173",
        Some(InternalTarget::Minion(cho)),
    );
    assert!(g.locate(cho).is_none());
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    play(&mut g, PlayerId::One, "EX1_570", None);
    play(&mut g, PlayerId::One, "CS2_227", None);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 4);
    assert_eq!(g.p(PlayerId::One).armor, 4);
    let view = g.observe(PlayerId::One);
    assert_eq!(
        view.hand
            .iter()
            .find(|c| c.card_id.0 == "EX1_557")
            .unwrap()
            .cost,
        5
    );
    exact(&g);
    let mut bad = view.clone();
    bad.hand
        .iter_mut()
        .find(|c| c.card_id.0 == "EX1_557")
        .unwrap()
        .cost += 1;
    assert!(Game::from_hypothesis(g.content.clone(), &bad, known_fixture_hypothesis(&g)).is_err());
}
#[test]
fn reconstruction_rejects_attack_without_source_wrong_total_unused_power_and_resource_excess() {
    let g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Mage, Class::Druid],
        [&[], &[]],
    );
    let (level, _) = rules_profile(&g.content.identity().ruleset_id).unwrap();
    let mut view = g.observe(PlayerId::One);
    view.players[0].hero_attack_bonus = 1;
    assert!(!public_hero_attack_is_reachable(&g.content, &view, PlayerId::One, level, 10).unwrap());
    view.players[0].hero_attack_bonus = 4;
    assert!(public_hero_attack_is_reachable(&g.content, &view, PlayerId::One, level, 10).unwrap());
    assert!(!public_hero_attack_is_reachable(&g.content, &view, PlayerId::One, level, 0).unwrap());
    view.players[0].hero_attack_bonus = 100_001;
    assert!(
        !public_hero_attack_is_reachable(&g.content, &view, PlayerId::One, level, 100_000).unwrap()
    );
    view.players[1].hero_attack_bonus = 1;
    assert!(!public_hero_attack_is_reachable(&g.content, &view, PlayerId::Two, level, 10).unwrap());
    let g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Druid, Class::Mage],
        [&[], &[]],
    );
    let mut view = g.observe(PlayerId::One);
    view.players[0].hero_attack_bonus = 3;
    view.players[0].power_used = false;
    assert!(!public_hero_attack_is_reachable(&g.content, &view, PlayerId::One, level, 10).unwrap());
    view.players[0].power_used = true;
    assert!(public_hero_attack_is_reachable(&g.content, &view, PlayerId::One, level, 10).unwrap());
    view.players[0].hero_attack_bonus = 2;
    assert!(!public_hero_attack_is_reachable(&g.content, &view, PlayerId::One, level, 10).unwrap());
}
#[test]
fn reconstruction_legacy_heroic_strike_keeps_finite_deck_bound() {
    let mut g = fixture(
        game_content::tgt_heroic_strike().unwrap(),
        [Class::Warrior; 2],
        [&["CS2_105", "CS2_105"], &[]],
    );
    play(&mut g, PlayerId::One, "CS2_105", None);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 4);
    exact(&g);
    play(&mut g, PlayerId::One, "CS2_105", None);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 8);
    exact(&g);
    let (level, _) = rules_profile(&g.content.identity().ruleset_id).unwrap();
    let mut view = g.observe(PlayerId::One);
    for invalid in [1, 6, 12, 100_000] {
        view.players[0].hero_attack_bonus = invalid;
        assert!(
            !public_hero_attack_is_reachable(&g.content, &view, PlayerId::One, level, 100).unwrap()
        );
    }
}
#[test]
fn reconstruction_real_mukla_bananas_are_generated_not_constructed_inventory() {
    let mut g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Warrior, Class::Mage],
        [&["EX1_014"], &[]],
    );
    play(&mut g, PlayerId::One, "EX1_014", None);
    assert_eq!(
        g.p(PlayerId::Two)
            .hand
            .iter()
            .filter(|c| c.card.0 == "EX1_014t")
            .count(),
        2
    );
    let passive = g.observe(PlayerId::One);
    assert!(!serde_json::to_string(&passive)
        .unwrap()
        .contains("EX1_014t"));
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(
        g.observe(PlayerId::Two)
            .hand
            .iter()
            .filter(|c| c.card_id.0 == "EX1_014t")
            .count(),
        2
    );
    exact(&g);
    for class in [
        Class::Druid,
        Class::Hunter,
        Class::Mage,
        Class::Paladin,
        Class::Priest,
        Class::Rogue,
        Class::Shaman,
        Class::Warlock,
        Class::Warrior,
    ] {
        assert!(generated_hand_choices(&g.content, class)
            .unwrap()
            .contains(&"EX1_014t".into()));
    }
    let mut invalid = deck(&g.content, Class::Mage, &[]);
    invalid[0] = "EX1_014t".into();
    assert!(!inspect_deck(&g.content, Class::Mage, &invalid).is_empty());
    let mut hidden = known_fixture_hypothesis(&g);
    hidden.decks[0][0] = "EX1_014t".into();
    assert!(Game::from_hypothesis(g.content.clone(), &g.observe(PlayerId::Two), hidden).is_err());
    let mut overflow = deck(&g.content, Class::Mage, &[]);
    overflow.push("CS2_120".into());
    assert!(inspect_deck(&g.content, Class::Mage, &overflow)
        .iter()
        .any(|e| matches!(e, DeckIssue::Size { expected: 30, .. })));
}
#[test]
fn reconstruction_rejects_banana_without_gift_source_and_unknown_generated_cards() {
    let c = game_content::classic_classes_v43().unwrap();
    let mut cards = c.cards().clone();
    cards.remove(&CardId::from("EX1_014"));
    let mut manifest = c.manifest().clone();
    manifest.card_ids.retain(|id| id.0 != "EX1_014");
    let no_source = ContentCatalog::checked_parts(manifest, cards, "without-mukla".into()).unwrap();
    assert!(!generated_hand_choices(&no_source, Class::Mage)
        .unwrap()
        .contains(&"EX1_014t".into()));
    let mut g = fixture(no_source, [Class::Mage, Class::Warrior], [&[], &[]]);
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(PlayerId::One).hand.push(CardInstance {
        id,
        card: "EX1_014t".into(),
        cost_reduction: 0,
        cost_increase: 0,
    });
    g.refresh_handles();
    assert!(rebuild(&g).is_err());
    let mut view = g.observe(PlayerId::One);
    view.hand.last_mut().unwrap().card_id = "UNREGISTERED_GENERATED".into();
    assert!(Game::from_hypothesis(g.content.clone(), &view, known_fixture_hypothesis(&g)).is_err());
}
#[test]
fn reconstruction_real_cho_third_flamestrike_does_not_change_deck_copy_limit() {
    let mut g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Mage; 2],
        [&["CS2_032", "CS2_032"], &["EX1_100", "CS2_032"]],
    );
    while g
        .p(PlayerId::One)
        .hand
        .iter()
        .filter(|c| c.card.0 == "CS2_032")
        .count()
        < 2
    {
        hand(&mut g, PlayerId::One, "CS2_032");
    }
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "EX1_100", None);
    play(&mut g, PlayerId::Two, "CS2_032", None);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert_eq!(
        g.observe(PlayerId::One)
            .hand
            .iter()
            .filter(|c| c.card_id.0 == "CS2_032")
            .count(),
        3
    );
    exact(&g);
    let mut illegal = deck(&g.content, Class::Mage, &["CS2_032", "CS2_032"]);
    let i = illegal.iter().position(|id| id.0 != "CS2_032").unwrap();
    illegal[i] = "CS2_032".into();
    assert!(inspect_deck(&g.content, Class::Mage, &illegal)
        .iter()
        .any(|e| matches!(e,DeckIssue::TooManyCopies{card,..}if card.0=="CS2_032")));
}
#[test]
fn reconstruction_real_cho_warrior_active_hunter_secret_keeps_identity_private() {
    let mut g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Warrior, Class::Hunter],
        [&["EX1_100"], &["EX1_609"]],
    );
    play(&mut g, PlayerId::One, "EX1_100", None);
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "EX1_609", None);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    play(&mut g, PlayerId::One, "EX1_609", None);
    assert_eq!(
        g.observe(PlayerId::One).players[0].secrets[0].card_id,
        Some("EX1_609".into())
    );
    assert!(g.observe(PlayerId::Two).players[0].secrets[0]
        .card_id
        .is_none());
    exact(&g);
    let mut leaked = g.observe(PlayerId::One);
    leaked.players[1].secrets[0].card_id = Some("EX1_609".into());
    assert!(
        Game::from_hypothesis(g.content.clone(), &leaked, known_fixture_hypothesis(&g)).is_err()
    );
    let mut unknown = g.observe(PlayerId::One);
    unknown.players[0].secrets[0].card_id = Some("UNKNOWN_SECRET".into());
    assert!(
        Game::from_hypothesis(g.content.clone(), &unknown, known_fixture_hypothesis(&g)).is_err()
    );
}
#[test]
fn reconstruction_noncollectible_rogue_power_weapon_remains_battlefield_not_deck() {
    let mut g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Rogue, Class::Mage],
        [&[], &[]],
    );
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    assert!(g.p(PlayerId::One).weapon.is_some());
    exact(&g);
}

#[test]
fn copied_upgrade_weapon_requires_public_source() {
    for opponent in [Class::Warrior, Class::Hunter] {
        let mut g = fixture(
            game_content::gvg_classes_v1().unwrap(),
            [Class::Priest, opponent],
            [&[], &[]],
        );
        let id = EntityId(g.state.next_entity);
        g.state.next_entity += 1;
        g.pm(PlayerId::One).hand.push(CardInstance {
            id,
            card: "EX1_409".into(),
            cost_reduction: 0,
            cost_increase: 0,
        });
        play(&mut g, PlayerId::One, "EX1_409", None);
        assert_eq!(
            g.p(PlayerId::One).weapon.as_ref().unwrap().card.card.0,
            "EX1_409t"
        );
        apply(&mut g, PlayerId::One, Action::EndTurn);
        if opponent == Class::Warrior {
            exact(&g)
        } else {
            assert!(matches!(rebuild(&g), Err(RuleError::InvalidDeck)))
        }
    }
}

#[test]
fn greenskin_after_both_upgrades_rebuilds_before_gvg() {
    let mut g = fixture(
        game_content::naxx_classes_v2().unwrap(),
        [Class::Warrior, Class::Shaman],
        [&["CS2_106", "EX1_409", "EX1_409", "NEW1_024"], &[]],
    );
    for id in ["CS2_106", "EX1_409", "EX1_409", "NEW1_024"] {
        play(&mut g, PlayerId::One, id, None);
    }
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().upgrades, 3);
    exact(&g);
}

#[test]
fn copied_excess_mana_is_hand_only() {
    let mut g = fixture(
        game_content::classic_classes_v48().unwrap(),
        [Class::Priest, Class::Druid],
        [&[], &[]],
    );
    g.create_hand_card(PlayerId::One, "CS2_013t".into(), &mut vec![]);
    g.refresh_handles();
    exact(&g);
    let mut hidden = known_fixture_hypothesis(&g);
    hidden.decks[0][0] = "CS2_013t".into();
    assert!(Game::from_hypothesis(g.content.clone(), &g.observe(PlayerId::One), hidden).is_err());
}
