//! Rule-unit fixtures, not legal-prefix/replay, AI, storage or full-class evidence.
//! State setup is synthetic; all observations under test come from Game::observe.
use super::*;
use crate::tests::{apply, begin, hand, set_active};

fn fixture_with(content: ContentCatalog, classes: [Class; 2], required: [&[&str]; 2]) -> Game {
    let decks = std::array::from_fn(|i| {
        let mut deck: Vec<CardId> = required[i].iter().map(|id| CardId::from(*id)).collect();
        for choice in deck_rules(&content, classes[i]).unwrap().choices {
            let def = content.card(&choice.card_id).unwrap();
            // Neutral non-Demons keep Sense's fallback setup explicit.
            if def.class != Class::Neutral || def.race == Some(Race::Demon) {
                continue;
            }
            while deck.len() < 30
                && deck.iter().filter(|id| **id == choice.card_id).count()
                    < usize::from(choice.max_copies)
            {
                deck.push(choice.card_id.clone());
            }
        }
        assert!(inspect_deck(&content, classes[i], &deck).is_empty());
        deck
    });
    let mut g = Game::new(
        Arc::new(content),
        GameConfig {
            seed: 108,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn fixture(classes: [Class; 2], required: [&[&str]; 2]) -> Game {
    fixture_with(
        game_content::classic_classes_v46().unwrap(),
        classes,
        required,
    )
}
fn known(g: &Game) -> HiddenHypothesis {
    HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(g.active_player().other())
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        opponent_secrets: g
            .p(g.active_player().other())
            .secrets
            .iter()
            .map(|s| s.card.card.clone())
            .collect(),
        simulation_seed: 19,
    }
}
fn exact(g: &Game) -> Game {
    let before = g.full_information_digest();
    let view = g.observe(g.active_player());
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, known(g)).unwrap();
    assert_eq!(rebuilt.observe(view.viewer), view);
    assert_eq!(g.full_information_digest(), before);
    rebuilt
}
fn play(g: &mut Game, p: PlayerId, id: &str, target: Option<EntityId>) {
    // Fixture-only mana setup. Not claimed as an initial legal action prefix.
    set_active(g, p);
    let handle = hand(g, p, id);
    let target = target.map(|id| Target::Minion(g.handle(p, id)));
    let action = g.observe(p).legal_actions.iter().find(|a| {
        matches!(a.action, Action::PlayCard { card, target: t, .. } if card == handle && t == target)
    }).unwrap_or_else(|| panic!("no action for {id}")).action.clone();
    apply(g, p, action);
}
fn create(g: &mut Game, p: PlayerId, id: &str) {
    g.create_hand_card(p, id.into(), &mut vec![]);
    g.refresh_handles();
}
fn use_power(g: &mut Game, target: Option<Target>) {
    let p = g.active_player();
    g.pm(p).mana = 10;
    let action = g
        .observe(p)
        .legal_actions
        .iter()
        .find(|a| matches!(a.action, Action::UseHeroPower { target: t } if t == target))
        .unwrap()
        .action
        .clone();
    apply(g, p, action);
}
fn rejected(g: &Game, view: &PlayerObservation) {
    assert!(Game::from_hypothesis(g.content.clone(), view, known(g)).is_err());
}

#[test]
fn v108_hero_inferno_mana_and_actual_power_roundtrip() {
    let mut g = fixture(
        [Class::Warlock, Class::Priest],
        [&["EX1_301", "EX1_323"], &[]],
    );
    play(&mut g, PlayerId::One, "EX1_301", None);
    assert_eq!(g.p(PlayerId::One).max_mana, 9);
    assert_eq!(g.p(PlayerId::One).mana, 7);
    exact(&g);
    play(&mut g, PlayerId::One, "EX1_323", None);
    let rebuilt = exact(&g);
    assert_eq!(
        rebuilt.p(PlayerId::One).hero_card_id,
        Some("EX1_323h".into())
    );
    assert_eq!(
        rebuilt.p(PlayerId::One).hero_power_override,
        Some("EX1_tk33".into())
    );
    let public = &rebuilt.observe(PlayerId::One).players[0];
    assert_eq!(
        (public.health, public.hero_max_health, public.hero_race),
        (15, Some(15), Some(Race::Demon))
    );
    assert_eq!(public.hero_power_card_id, Some("EX1_tk33".into()));
    use_power(&mut g, None);
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_tk34"));
    exact(&g);
}

#[test]
fn v108_foreign_hero_shadowform_keeps_identity_and_clears_old_power_attack() {
    // No Warlock and no random legendary generator in this Classic catalog:
    // this fabricated hero must be rejected rather than widening sources.
    let mut no_source = fixture([Class::Druid, Class::Priest], [&[], &[]]);
    create(&mut no_source, PlayerId::One, "EX1_323");
    play(&mut no_source, PlayerId::One, "EX1_323", None);
    rejected(&no_source, &no_source.observe(PlayerId::One));

    let mut g = fixture([Class::Druid, Class::Warlock], [&["CS2_005"], &[]]);
    use_power(&mut g, None);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 1);
    // Foreign minion copying plus return is a catalog-supported hand path.
    create(&mut g, PlayerId::One, "EX1_323");
    play(&mut g, PlayerId::One, "EX1_323", None);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 0);
    exact(&g);
    play(&mut g, PlayerId::One, "CS2_005", None);
    use_power(&mut g, None);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 2);
    exact(&g);
    let mut impossible = g.observe(PlayerId::One);
    impossible.players[0].hero_attack_bonus = 100_000;
    rejected(&g, &impossible);

    let mut priest = fixture(
        [Class::Priest, Class::Warlock],
        [&["EX1_625", "EX1_625"], &[]],
    );
    create(&mut priest, PlayerId::One, "EX1_323");
    play(&mut priest, PlayerId::One, "EX1_323", None);
    for power in ["EX1_625t", "EX1_625t2"] {
        play(&mut priest, PlayerId::One, "EX1_625", None);
        let rebuilt = exact(&priest);
        assert_eq!(rebuilt.power(PlayerId::One).id.0, power);
        assert_eq!(rebuilt.hero_max_health(PlayerId::One), 15);
        assert_eq!(rebuilt.p(PlayerId::One).class, Class::Priest);
    }
    use_power(&mut priest, Some(Target::Hero(PlayerId::Two)));
    exact(&priest);
}

#[test]
fn v108_hero_metadata_and_override_forgeries_rejected() {
    let mut g = fixture([Class::Warlock, Class::Mage], [&["EX1_323"], &[]]);
    play(&mut g, PlayerId::One, "EX1_323", None);
    let valid = g.observe(PlayerId::One);
    exact(&g);
    let mut variants = Vec::new();
    let mut v = valid.clone();
    v.players[0].hero_card_id = Some("EX1_323".into());
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].hero_card_id = Some("UNKNOWN_HERO".into());
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].hero_max_health = Some(30);
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].hero_max_health = None;
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].hero_race = None;
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].hero_race = Some(Race::Beast);
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].health = 16;
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].hero_power_card_id = Some("CS2_056".into());
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].hero_power_card_id = Some("EX1_625t".into());
    variants.push(v);
    let mut v = valid.clone();
    v.players[0].hero_power_card_id = None;
    variants.push(v);
    for v in variants {
        rejected(&g, &v);
    }
    let normal = fixture([Class::Mage, Class::Warrior], [&[], &[]]);
    let mut v = normal.observe(PlayerId::One);
    v.players[0].hero_power_card_id = Some("EX1_tk33".into());
    rejected(&normal, &v);
}

#[test]
fn v108_hero_never_enters_physical_hand_deck_or_board() {
    let mut g = fixture([Class::Warlock, Class::Mage], [&["CS2_065"], &[]]);
    play(&mut g, PlayerId::One, "CS2_065", None);
    let view = g.observe(PlayerId::One);
    exact(&g);
    let mut v = view.clone();
    v.hand[0].card_id = "EX1_323h".into();
    rejected(&g, &v);
    let mut v = view.clone();
    v.players[0].board[0].card_id = "EX1_323h".into();
    rejected(&g, &v);
    let mut h = known(&g);
    h.decks[0][0] = "EX1_323h".into();
    assert!(Game::from_hypothesis(g.content.clone(), &view, h).is_err());
    let mut h = known(&g);
    h.opponent_hand[0] = "EX1_323h".into();
    assert!(Game::from_hypothesis(g.content.clone(), &view, h).is_err());
    let mut h = known(&g);
    h.decks[0].fill("CS2_065".into());
    assert!(Game::from_hypothesis(g.content.clone(), &view, h).is_err());
}

#[test]
fn v108_corruption_po_after_silence_and_faceless_roundtrip() {
    let mut g = fixture(
        [Class::Warlock; 2],
        [&["CS2_065", "EX1_316", "EX1_564"], &["CS2_063"]],
    );
    play(&mut g, PlayerId::One, "CS2_065", None);
    let body = g.p(PlayerId::One).board[0].card.id;
    // Synthetic silenced, unenchanted body, then use real spell actions.
    g.pm(PlayerId::One).board[0].silenced = true;
    play(&mut g, PlayerId::One, "EX1_316", Some(body));
    play(&mut g, PlayerId::Two, "CS2_063", Some(body));
    exact(&g);
    play(&mut g, PlayerId::One, "EX1_564", Some(body));
    let rebuilt = exact(&g);
    assert_eq!(rebuilt.p(PlayerId::One).board.len(), 2);
    for m in &rebuilt.p(PlayerId::One).board {
        assert!(m.silenced);
        assert!(m.expires_this_turn);
        assert_eq!(m.corruption_casters, [PlayerId::Two]);
        assert_eq!((m.attack_bonus, m.health_bonus), (4, 4));
    }
    let valid = g.observe(PlayerId::One);
    for markers in [
        vec![PlayerId::Two, PlayerId::Two],
        vec![PlayerId::Two, PlayerId::One],
        vec![PlayerId::One; 3],
    ] {
        let mut v = valid.clone();
        v.players[0].board[0].corruption_casters = markers;
        rejected(&g, &v);
    }
}

#[test]
fn v108_marker_and_po_without_public_source_rejected() {
    let mut g = fixture([Class::Mage, Class::Warrior], [&["CS2_231"], &[]]);
    play(&mut g, PlayerId::One, "CS2_231", None);
    exact(&g);
    g.pm(PlayerId::One).board[0].corruption_casters = vec![PlayerId::One];
    rejected(&g, &g.observe(PlayerId::One));
    g.pm(PlayerId::One).board[0].corruption_casters.clear();
    let m = &mut g.pm(PlayerId::One).board[0];
    m.expires_this_turn = true;
    m.attack_bonus = 4;
    m.health_bonus = 4;
    rejected(&g, &g.observe(PlayerId::One));
    // Invalid enum values are rejected by the public DTO parser as well.
    assert!(serde_json::from_str::<PlayerId>("\"Three\"").is_err());
}

#[test]
fn v108_sense_and_bane_keep_generated_zones_and_sources() {
    let mut g = fixture(
        [Class::Warlock, Class::Mage],
        [&["EX1_317", "EX1_320"], &["CS2_231"]],
    );
    play(&mut g, PlayerId::One, "EX1_317", None);
    assert_eq!(
        g.p(PlayerId::One)
            .hand
            .iter()
            .filter(|c| c.card.0 == "EX1_317t")
            .count(),
        2
    );
    exact(&g);
    play(&mut g, PlayerId::Two, "CS2_231", None);
    let target = g.p(PlayerId::Two).board[0].card.id;
    play(&mut g, PlayerId::One, "EX1_320", Some(target));
    let summoned = &g.p(PlayerId::One).board[0].card.card.0;
    assert!(
        ["EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064"]
            .contains(&summoned.as_str())
    );
    exact(&g);
    let mut h = known(&g);
    h.decks[0][0] = "EX1_317t".into();
    assert!(Game::from_hypothesis(g.content.clone(), &g.observe(PlayerId::One), h).is_err());
    let mut no_source = fixture([Class::Mage, Class::Warrior], [&[], &[]]);
    create(&mut no_source, PlayerId::One, "EX1_317t");
    rejected(&no_source, &no_source.observe(PlayerId::One));
    let mut no_source = fixture([Class::Mage, Class::Warrior], [&[], &[]]);
    // Ordinary summon, not an Inferno cast: a fabricated token lacks a hero source.
    no_source.summon_token(PlayerId::One, &"EX1_tk34".into(), 0, &mut vec![]);
    no_source.refresh_handles();
    rejected(&no_source, &no_source.observe(PlayerId::One));
}

#[test]
fn v107_new_fields_remain_absent_and_illegal() {
    let mut g = fixture_with(
        game_content::classic_classes_v45().unwrap(),
        [Class::Mage, Class::Warrior],
        [&["CS2_231"], &[]],
    );
    play(&mut g, PlayerId::One, "CS2_231", None);
    exact(&g);
    let view = g.observe(PlayerId::One);
    let state_wire = serde_json::to_string(&g.state).unwrap();
    let view_wire = serde_json::to_string(&view).unwrap();
    for key in [
        "hero_card_id",
        "hero_power_override",
        "hero_max_health",
        "hero_race",
        "corruption_casters",
    ] {
        assert!(!state_wire.contains(key));
        assert!(!view_wire.contains(key));
    }
    let mut v = view.clone();
    v.players[0].hero_max_health = Some(30);
    rejected(&g, &v);
    let mut v = view.clone();
    v.players[0].hero_card_id = Some("EX1_323h".into());
    rejected(&g, &v);
    let mut v = view.clone();
    v.players[0].hero_race = Some(Race::Demon);
    rejected(&g, &v);
    let mut v = view.clone();
    v.players[0].board[0].corruption_casters = vec![PlayerId::Two];
    rejected(&g, &v);
    g.pm(PlayerId::One).board[0].expires_this_turn = true;
    rejected(&g, &g.observe(PlayerId::One));
}
