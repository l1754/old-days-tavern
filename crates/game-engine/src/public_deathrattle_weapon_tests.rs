//! The frozen input contains only an actor observation and guessed hidden zones.
//! Mutated DTO/predicate probes below are rejection tests, not legal-prefix evidence.
use super::*;
use sha2::{Digest, Sha256};

const PUBLIC_CANDIDATE: &[u8] =
    include_bytes!("../tests/fixtures/v46-matrix46-public-invaliddeck.json");
const PUBLIC_CANDIDATE_SHA256: &str =
    "98f85247c125477f67e29df4de485757ba2776db4613a5bdc84284ac8dcb86cd";

fn frozen_candidate() -> (Arc<ContentCatalog>, PlayerObservation, HiddenHypothesis) {
    assert_eq!(
        format!("{:x}", Sha256::digest(PUBLIC_CANDIDATE)),
        PUBLIC_CANDIDATE_SHA256
    );
    let value: serde_json::Value = serde_json::from_slice(PUBLIC_CANDIDATE).unwrap();
    let content = Arc::new(game_content::classic_classes_v46().unwrap());
    let view: PlayerObservation =
        serde_json::from_value(value["actor_observation"].clone()).unwrap();
    let guessed = &value["guessed_only"];
    // This is the explicitly guessed simulation seed, never authoritative RNG state.
    let simulation_seed = guessed["simulation_seed"]
        .as_str()
        .unwrap()
        .parse::<u64>()
        .unwrap();
    let hidden = HiddenHypothesis {
        decks: serde_json::from_value(guessed["decks"].clone()).unwrap(),
        opponent_hand: serde_json::from_value(guessed["opponent_hand"].clone()).unwrap(),
        opponent_secrets: serde_json::from_value(guessed["opponent_secrets"].clone()).unwrap(),
        simulation_seed,
    };
    assert_eq!(&view.release, content.identity());
    assert_eq!(view.viewer, PlayerId::One);
    assert_eq!(value["summary"]["matrix_match_index"].as_u64(), Some(46));
    assert_eq!(value["summary"]["decision_index"].as_u64(), Some(57));
    assert_eq!(value["summary"]["public_revision"].as_str(), Some("91"));
    (content, view, hidden)
}

fn sync_death_caches(view: &mut PlayerObservation) {
    view.died_this_game = view
        .death_log
        .iter()
        .map(|death| death.card.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    view.minions_died_this_turn = view
        .death_log
        .iter()
        .filter(|death| death.turn == view.turn)
        .count() as u32;
}

fn rejects(
    content: Arc<ContentCatalog>,
    view: &PlayerObservation,
    hidden: HiddenHypothesis,
    expected: RuleError,
) {
    match Game::from_hypothesis(content, view, hidden) {
        Err(error) => assert_eq!(error, expected),
        Ok(_) => panic!("forged public hypothesis unexpectedly rebuilt"),
    }
}

fn source_reachable(
    content: &ContentCatalog,
    view: &PlayerObservation,
    owner: PlayerId,
    weapon: &str,
) -> bool {
    public_deathrattle_weapon_is_reachable(content, view, owner, &CardId::from(weapon)).unwrap()
}

#[test]
fn v117_frozen_matrix46_public_candidate_rebuilds_exactly() {
    let (content, view, hidden) = frozen_candidate();
    let weapon = view.players[PlayerId::Two.index()].weapon.as_ref().unwrap();
    assert_eq!(weapon.card_id, CardId::from("EX1_383t"));
    assert_eq!(view.players[PlayerId::Two.index()].hero_card_id, None);
    assert!(source_reachable(&content, &view, PlayerId::Two, "EX1_383t"));
    let rebuilt = Game::from_hypothesis(content, &view, hidden).unwrap();
    // Full equality includes legal actions, observed hand costs and all stat marks.
    assert_eq!(rebuilt.observe(PlayerId::One), view);
}

#[test]
fn v117_ashbringer_stays_out_of_generated_hand_choices() {
    let (content, view, _) = frozen_candidate();
    for class in [Class::Priest, Class::Paladin] {
        assert!(!generated_hand_choices(&content, class)
            .unwrap()
            .contains(&CardId::from("EX1_383t")));
        assert!(!generated_hand_choices_for_view(&content, class, &view)
            .unwrap()
            .contains(&CardId::from("EX1_383t")));
        assert!(!deck_rules(&content, class)
            .unwrap()
            .choices
            .iter()
            .any(|c| c.card_id == CardId::from("EX1_383t")));
    }
}

#[test]
fn v117_public_deathrattle_weapon_requires_matching_owner_death() {
    for other_owner_only in [false, true] {
        let (content, mut view, hidden) = frozen_candidate();
        if other_owner_only {
            for death in &mut view.death_log {
                if death.card == CardId::from("EX1_383") {
                    death.owner = PlayerId::One;
                }
            }
        } else {
            view.death_log
                .retain(|death| death.card != CardId::from("EX1_383"));
        }
        sync_death_caches(&mut view);
        assert!(!source_reachable(
            &content,
            &view,
            PlayerId::Two,
            "EX1_383t"
        ));
        rejects(content, &view, hidden, RuleError::InvalidDeck);
    }
}

#[test]
fn v117_public_deathrattle_weapon_requires_exact_equip_edge() {
    let (content, mut view, hidden) = frozen_candidate();
    // A valid Tirion death equips Ashbringer, never this different weapon.
    assert!(!source_reachable(&content, &view, PlayerId::Two, "CS2_082"));
    for death in &mut view.death_log {
        if death.card == CardId::from("EX1_383") {
            death.card = CardId::from("EX1_382");
        }
    }
    sync_death_caches(&mut view);
    // Aldor is a defined, reachable Minion but has no EquipWeapon deathrattle.
    assert!(!source_reachable(
        &content,
        &view,
        PlayerId::Two,
        "EX1_383t"
    ));
    rejects(content, &view, hidden, RuleError::InvalidDeck);
}

#[test]
fn v117_public_deathrattle_weapon_requires_reachable_source() {
    let (content, mut view, _) = frozen_candidate();
    // An isolated, checked catalog eliminates ALL copy/control/generation/return routes.
    // Keeping both archived definitions preserves the exact valid EquipWeapon edge.
    let cards: BTreeMap<_, _> = ["EX1_383", "EX1_383t"]
        .into_iter()
        .map(|id| {
            let card = content.card(&CardId::from(id)).unwrap().clone();
            (card.id.clone(), card)
        })
        .collect();
    let mut manifest = content.manifest().clone();
    manifest.card_ids = cards.keys().cloned().collect();
    let isolated =
        ContentCatalog::checked_parts(manifest, cards, "public-weapon-isolated-probe".into())
            .unwrap();
    assert_eq!(isolated.cards().len(), 2);
    assert!(deck_rules(&isolated, Class::Priest)
        .unwrap()
        .choices
        .is_empty());
    assert_eq!(
        deck_rules(&isolated, Class::Paladin).unwrap().choices.len(),
        1
    );
    assert!(!source_reachable(
        &isolated,
        &view,
        PlayerId::Two,
        "EX1_383t"
    ));
    // Positive control: the same edge/log is reachable for its actual deck class.
    for death in &mut view.death_log {
        if death.card == CardId::from("EX1_383") {
            death.owner = PlayerId::One;
        }
    }
    assert!(source_reachable(
        &isolated,
        &view,
        PlayerId::One,
        "EX1_383t"
    ));
}

#[test]
fn v117_public_deathrattle_weapon_rejects_invalid_death_turns() {
    for future in [false, true] {
        let (content, mut view, hidden) = frozen_candidate();
        let invalid_turn = if future { view.turn + 1 } else { 0 };
        for death in &mut view.death_log {
            if death.card == CardId::from("EX1_383") {
                death.turn = invalid_turn;
            }
        }
        sync_death_caches(&mut view);
        assert!(!source_reachable(
            &content,
            &view,
            PlayerId::Two,
            "EX1_383t"
        ));
        // Global death-log validation precedes the weapon source guard.
        rejects(content, &view, hidden, RuleError::InvalidAction);
    }
}

#[test]
fn v117_public_deathrattle_weapon_requires_defined_minion_source_and_weapon_output() {
    let (content, mut view, _) = frozen_candidate();
    assert!(!source_reachable(&content, &view, PlayerId::Two, "EX1_383"));
    assert!(!source_reachable(
        &content,
        &view,
        PlayerId::Two,
        "public-weapon-unknown"
    ));
    view.death_log
        .retain(|death| death.card != CardId::from("EX1_383"));
    for source in ["public-source-unknown", "EX1_383t"] {
        let mut probe = view.clone();
        probe.death_log.push(DeathRecordView {
            turn: probe.turn,
            owner: PlayerId::Two,
            card: CardId::from(source),
        });
        assert!(!source_reachable(
            &content,
            &probe,
            PlayerId::Two,
            "EX1_383t"
        ));
    }
}

#[test]
fn v117_public_deathrattle_weapon_preserves_weapon_stats_guard() {
    for (attack, durability) in [(6, 3), (4, 3), (5, 0), (5, 4)] {
        let (content, mut view, hidden) = frozen_candidate();
        assert!(source_reachable(&content, &view, PlayerId::Two, "EX1_383t"));
        let weapon = view.players[PlayerId::Two.index()].weapon.as_mut().unwrap();
        weapon.attack = attack;
        weapon.durability = durability;
        rejects(content, &view, hidden, RuleError::InvalidAction);
    }
    let (content, mut view, hidden) = frozen_candidate();
    view.players[PlayerId::Two.index()]
        .weapon
        .as_mut()
        .unwrap()
        .card_id = CardId::from("EX1_383");
    rejects(content, &view, hidden, RuleError::InvalidAction);
}

#[test]
fn v117_public_deathrattle_weapon_does_not_authorize_token_inventory() {
    for zone in ["opponent_hand", "deck", "actor_hand"] {
        let (content, mut view, mut hidden) = frozen_candidate();
        assert!(source_reachable(&content, &view, PlayerId::Two, "EX1_383t"));
        match zone {
            "opponent_hand" => hidden.opponent_hand[0] = CardId::from("EX1_383t"),
            "deck" => hidden.decks[PlayerId::Two.index()][0] = CardId::from("EX1_383t"),
            "actor_hand" => view.hand[0].card_id = CardId::from("EX1_383t"),
            _ => unreachable!(),
        }
        rejects(content, &view, hidden, RuleError::InvalidDeck);
    }
}

#[test]
fn v117_public_deathrattle_weapon_preserves_jaraxxus_hero_binding() {
    let (content, mut view, hidden) = frozen_candidate();
    assert_eq!(view.players[PlayerId::Two.index()].hero_card_id, None);
    view.players[PlayerId::Two.index()]
        .weapon
        .as_mut()
        .unwrap()
        .card_id = CardId::from("EX1_323w");
    assert!(!source_reachable(
        &content,
        &view,
        PlayerId::Two,
        "EX1_323w"
    ));
    rejects(content, &view, hidden, RuleError::InvalidAction);
}
