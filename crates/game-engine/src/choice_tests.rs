use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_classes_v26().unwrap());
    let classes = [Class::Druid, Class::Warrior];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 29,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

fn body(g: &mut Game, owner: PlayerId) -> EntityId {
    let id = g
        .p(owner)
        .deck
        .iter()
        .chain(g.p(owner).hand.iter())
        .find(|c| g.def(&c.card).kind == CardKind::Minion)
        .unwrap()
        .card
        .0
        .clone();
    minion(g, owner, &id)
}

fn play(card: EntityHandle, branch: Option<&str>, target: Option<Target>) -> Action {
    Action::PlayCard {
        card,
        target,
        position: None,
        choice: branch.map(CardId::from),
    }
}

fn rejected(g: &Game, action: &Action) -> bool {
    matches!(
        g.validate_action(PlayerId::One, action),
        Err(RuleError::InvalidAction)
    )
}

fn fatigue_hits(transition: &Transition) -> usize {
    transition
        .events
        .iter()
        .filter(|e| {
            matches!(
                e,
                PlayerEvent::Damaged {
                    source: Some(LogSource::Fatigue { .. }),
                    ..
                }
            )
        })
        .count()
}

#[test]
fn both_branches_are_public_legal_actions_and_never_omit_a_choice() {
    let mut g = setup();
    let enemy = body(&mut g, PlayerId::Two);
    let friendly = body(&mut g, PlayerId::One);
    let wrath = hand(&mut g, PlayerId::One, "EX1_154");
    let nourish = hand(&mut g, PlayerId::One, "EX1_164");
    let plays: Vec<Action> = g
        .legal_actions(PlayerId::One)
        .into_iter()
        .map(|a| a.action)
        .filter(
            |a| matches!(a, Action::PlayCard { card, .. } if *card == wrath || *card == nourish),
        )
        .collect();
    // Wrath offers each branch for every legal minion on the board, and only
    // minions: the archived branches never fall back to a hero target.
    let wrath_actions: Vec<&Action> = plays
        .iter()
        .filter(|a| matches!(a, Action::PlayCard { card, .. } if *card == wrath))
        .collect();
    assert_eq!(wrath_actions.len(), 4);
    for action in &wrath_actions {
        let Action::PlayCard { target, choice, .. } = action else {
            unreachable!()
        };
        assert!(
            choice.is_some(),
            "a Choose One card is never offered without a branch"
        );
        assert!(
            matches!(target, Some(Target::Minion(_))),
            "both Wrath branches need a minion"
        );
    }
    for branch in ["EX1_154a", "EX1_154b"] {
        for minion_id in [enemy, friendly] {
            let expected = play(
                wrath,
                Some(branch),
                Some(Target::Minion(g.handle(PlayerId::One, minion_id))),
            );
            assert!(
                wrath_actions.iter().any(|action| **action == expected),
                "missing {branch} for {minion_id:?}"
            );
        }
    }
    // Nourish needs no target at all and stays playable on an empty board.
    let nourish_actions: Vec<&Action> = plays
        .iter()
        .filter(|a| matches!(a, Action::PlayCard { card, .. } if *card == nourish))
        .collect();
    assert_eq!(nourish_actions.len(), 2);
    assert!(nourish_actions
        .iter()
        .any(|action| **action == play(nourish, Some("EX1_164a"), None)));
    assert!(nourish_actions
        .iter()
        .any(|action| **action == play(nourish, Some("EX1_164b"), None)));
}

#[test]
fn missing_forged_foreign_and_duplicate_branches_are_rejected_atomically() {
    let mut g = setup();
    let target = body(&mut g, PlayerId::Two);
    let wrath = hand(&mut g, PlayerId::One, "EX1_154");
    let nourish = hand(&mut g, PlayerId::One, "EX1_164");
    let at_minion = Some(Target::Minion(g.handle(PlayerId::One, target)));
    let illegal = [
        // omitted: the old contract shape, now illegal for a Choose One card
        play(wrath, None, at_minion),
        // forged: a branch id that exists nowhere
        play(wrath, Some("EX1_154c"), at_minion),
        // foreign: a real branch of the other Choose One card
        play(wrath, Some("EX1_164a"), at_minion),
        // the parent card is not its own branch
        play(wrath, Some("EX1_154"), at_minion),
        // wrong target kind: Wrath cannot hit a hero
        play(wrath, Some("EX1_154a"), Some(Target::Hero(PlayerId::Two))),
        // Nourish has no targeting at all
        play(nourish, Some("EX1_164b"), at_minion),
        // a branch offered without its own target
        play(wrath, Some("EX1_154b"), None),
    ];
    for action in &illegal {
        let before = g.full_information_digest();
        let revision = g.revision();
        let mana = g.p(PlayerId::One).mana;
        let hand = g.p(PlayerId::One).hand.len();
        assert!(rejected(&g, action), "{action:?} must be rejected");
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: revision.clone(),
                    action: action.clone(),
                },
            )
            .is_err());
        assert_eq!(
            g.full_information_digest(),
            before,
            "{action:?} changed state"
        );
        assert_eq!(g.revision(), revision);
        assert_eq!(
            g.p(PlayerId::One).mana,
            mana,
            "mana was paid before rejection"
        );
        assert_eq!(g.p(PlayerId::One).hand.len(), hand);
    }
    // A registered branch cannot be replayed twice: the second copy is stale.
    let once = play(wrath, Some("EX1_154a"), at_minion);
    apply(&mut g, PlayerId::One, once.clone());
    let after = g.full_information_digest();
    assert!(rejected(&g, &once));
    assert_eq!(g.full_information_digest(), after);
}

#[test]
fn wrath_three_damage_branch_adds_spell_damage() {
    let mut g = setup();
    let target = body(&mut g, PlayerId::Two);
    body(&mut g, PlayerId::One);
    g.pm(PlayerId::Two).board[0].health_bonus = 10;
    g.pm(PlayerId::One).board[0].spell_damage_bonus = 1;
    let card = hand(&mut g, PlayerId::One, "EX1_154");
    let at_target = Some(Target::Minion(g.handle(PlayerId::One, target)));
    apply(
        &mut g,
        PlayerId::One,
        play(card, Some("EX1_154a"), at_target),
    );
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 4);
    assert!(g.locate(target).is_some());
}

#[test]
fn wrath_branch_hits_divine_shield_without_damage() {
    let mut g = setup();
    let target = body(&mut g, PlayerId::Two);
    body(&mut g, PlayerId::One);
    g.pm(PlayerId::Two).board[0].health_bonus = 10;
    g.pm(PlayerId::Two).board[0].divine_shield = true;
    g.pm(PlayerId::One).board[0].spell_damage_bonus = 1;
    let card = hand(&mut g, PlayerId::One, "EX1_154");
    let at_target = Some(Target::Minion(g.handle(PlayerId::One, target)));
    let transition = apply(
        &mut g,
        PlayerId::One,
        play(card, Some("EX1_154a"), at_target),
    );
    assert!(!g.p(PlayerId::Two).board[0].divine_shield);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 0);
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ShieldLost { .. })));
}

#[test]
fn wrath_one_damage_branch_resolves_damage_then_draws() {
    let mut g = setup();
    let target = body(&mut g, PlayerId::Two);
    // One remaining point of life: this hit is fatal.
    let max = g.minion_max_health(&g.p(PlayerId::Two).board[0]);
    g.pm(PlayerId::Two).board[0].damage = max - 1;
    let card = hand(&mut g, PlayerId::One, "EX1_154");
    let hand_before = g.p(PlayerId::One).hand.len();
    let deck_before = g.p(PlayerId::One).deck.len();
    let at_target = Some(Target::Minion(g.handle(PlayerId::One, target)));
    let transition = apply(
        &mut g,
        PlayerId::One,
        play(card, Some("EX1_154b"), at_target),
    );
    let damage = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Damaged { amount: 1, .. }))
        .unwrap();
    let death = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    let draw = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Drawn { .. }))
        .unwrap();
    assert!(
        damage < death && death < draw,
        "the archived order is damage, death, then draw"
    );
    assert!(g.locate(target).is_none());
    assert_eq!(g.p(PlayerId::One).hand.len(), hand_before);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck_before - 1);
}

#[test]
fn wrath_three_damage_branch_draws_nothing() {
    let mut g = setup();
    let target = body(&mut g, PlayerId::Two);
    g.pm(PlayerId::Two).board[0].health_bonus = 10;
    let card = hand(&mut g, PlayerId::One, "EX1_154");
    let deck_before = g.p(PlayerId::One).deck.len();
    let at_target = Some(Target::Minion(g.handle(PlayerId::One, target)));
    apply(
        &mut g,
        PlayerId::One,
        play(card, Some("EX1_154a"), at_target),
    );
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 3);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck_before);
}

#[test]
fn nourish_two_crystals_at_nine_crystals() {
    let mut g = setup();
    g.pm(PlayerId::One).max_mana = 9;
    g.pm(PlayerId::One).mana = 9;
    let card = hand(&mut g, PlayerId::One, "EX1_164");
    let hand_before = g.p(PlayerId::One).hand.len();
    apply(&mut g, PlayerId::One, play(card, Some("EX1_164a"), None));
    assert_eq!(g.p(PlayerId::One).max_mana, 10);
    // Gaining crystals never refills the playable pool: only the cost was paid.
    assert_eq!(g.p(PlayerId::One).mana, 4);
    assert_eq!(g.p(PlayerId::One).hand.len(), hand_before - 1);
}

#[test]
fn nourish_two_crystals_at_the_cap_are_lost_without_compensation() {
    let mut g = setup();
    g.pm(PlayerId::One).max_mana = 10;
    g.pm(PlayerId::One).mana = 10;
    let card = hand(&mut g, PlayerId::One, "EX1_164");
    let hand_before = g.p(PlayerId::One).hand.len();
    let deck_before = g.p(PlayerId::One).deck.len();
    apply(&mut g, PlayerId::One, play(card, Some("EX1_164a"), None));
    assert_eq!(g.p(PlayerId::One).max_mana, 10);
    assert_eq!(g.p(PlayerId::One).mana, 5);
    assert_eq!(g.p(PlayerId::One).hand.len(), hand_before - 1);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck_before);
}

#[test]
fn nourish_draw_three_burns_on_a_full_hand() {
    let mut g = setup();
    while g.p(PlayerId::One).hand.len() < 10 {
        let card = g.pm(PlayerId::One).deck.pop().unwrap();
        g.pm(PlayerId::One).hand.push(card);
    }
    g.refresh_handles();
    let card = hand(&mut g, PlayerId::One, "EX1_164");
    // Ten cards in hand: the played card leaves, then all three draws burn.
    let deck_before = g.p(PlayerId::One).deck.len();
    let transition = apply(&mut g, PlayerId::One, play(card, Some("EX1_164b"), None));
    // The played card frees one slot, so the first draw fits and the last two
    // are burned: nothing is silently dropped from the hand size.
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck_before - 3);
    assert_eq!(
        transition
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Burned { .. }))
            .count(),
        2
    );
    assert_eq!(
        transition
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Drawn { .. }))
            .count(),
        1
    );
}

#[test]
fn nourish_draw_three_fatigues_on_an_empty_deck() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "EX1_164");
    g.pm(PlayerId::One).deck.clear();
    g.pm(PlayerId::One).hand.retain(|c| c.card.0 == "EX1_164");
    let health = g.p(PlayerId::One).health;
    let transition = apply(&mut g, PlayerId::One, play(card, Some("EX1_164b"), None));
    assert_eq!(g.p(PlayerId::One).fatigue, 3);
    assert_eq!(g.p(PlayerId::One).health, health - 6);
    assert_eq!(fatigue_hits(&transition), 3);
}

#[test]
fn nourish_two_crystal_branch_is_playable_on_an_empty_board() {
    let mut g = setup();
    g.pm(PlayerId::One).board.clear();
    g.pm(PlayerId::Two).board.clear();
    g.pm(PlayerId::One).max_mana = 3;
    let card = hand(&mut g, PlayerId::One, "EX1_164");
    apply(&mut g, PlayerId::One, play(card, Some("EX1_164a"), None));
    assert_eq!(g.p(PlayerId::One).max_mana, 5);
}

#[test]
fn older_releases_reject_the_choice_field_and_a_new_ruleset_gates_the_semantics() {
    let old = game_content::classic_classes_v25().unwrap();
    assert_eq!(semantics_for(&old), Some("engine-slice-v88"));
    let latest = game_content::classic_classes_v26().unwrap();
    assert_eq!(semantics_for(&latest), Some("engine-slice-v89"));
    // v25 content never learns the field: the same action shape is illegal.
    let classes = [Class::Druid, Class::Warrior];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&old.identity().release_id, class).unwrap());
    let mut g = Game::new(
        Arc::new(old.clone()),
        GameConfig {
            seed: 29,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    let card = hand(&mut g, PlayerId::One, "CS2_011");
    let forged = Action::PlayCard {
        card,
        target: None,
        position: None,
        choice: Some("EX1_154a".into()),
    };
    assert!(rejected(&g, &forged));
    // The plain shape still works on the old release.
    assert!(g
        .validate_action(PlayerId::One, &play(card, None, None))
        .is_ok());
    // Older content bundled with v26 definitions is refused outright.
    let mut manifest = latest.manifest().clone();
    manifest.ruleset_id = old.identity().ruleset_id.clone();
    let error =
        ContentCatalog::checked_parts(manifest, latest.cards().clone(), "test".into()).unwrap_err();
    assert_eq!(error, "invalid Choose One branch metadata");
}

#[test]
fn old_json_without_a_choice_round_trips_byte_identically() {
    let old = r#"{"type":"PlayCard","card":7,"target":null,"position":null}"#;
    let action: Action = serde_json::from_str(old).unwrap();
    assert_eq!(
        action,
        Action::PlayCard {
            card: EntityHandle(7),
            target: None,
            position: None,
            choice: None,
        }
    );
    assert_eq!(serde_json::to_string(&action).unwrap(), old);
    let old_target = r#"{"type":"PlayCard","card":7,"target":{"Minion":3},"position":1}"#;
    let action: Action = serde_json::from_str(old_target).unwrap();
    assert_eq!(serde_json::to_string(&action).unwrap(), old_target);
    // A registered branch is serialized next to the target and survives a round trip.
    let chosen = play(
        EntityHandle(7),
        Some("EX1_154a"),
        Some(Target::Minion(EntityHandle(3))),
    );
    let text = serde_json::to_string(&chosen).unwrap();
    assert!(text.contains(r#""choice":"EX1_154a""#));
    assert_eq!(serde_json::from_str::<Action>(&text).unwrap(), chosen);
    // Old requests keep their exact bytes too.
    let request: ActionRequest =
        serde_json::from_str(r#"{"expected_revision":"12","action":{"type":"Concede"}}"#).unwrap();
    assert_eq!(
        serde_json::to_string(&request).unwrap(),
        r#"{"expected_revision":"12","action":{"type":"Concede"}}"#
    );
}

#[test]
fn opponent_observation_never_names_a_hidden_branch() {
    let mut g = setup();
    body(&mut g, PlayerId::Two);
    hand(&mut g, PlayerId::One, "EX1_154");
    hand(&mut g, PlayerId::One, "EX1_164");
    // The owner sees their own branch ids: that is the control for this test.
    let mine = serde_json::to_string(&g.observe(PlayerId::One)).unwrap();
    assert!(mine.contains("EX1_154a") && mine.contains("EX1_164a"));
    // The opponent sees neither the cards nor any branch of them.
    let theirs = serde_json::to_string(&g.observe(PlayerId::Two)).unwrap();
    for hidden in [
        "EX1_154a", "EX1_154b", "EX1_164a", "EX1_164b", "EX1_154", "EX1_164",
    ] {
        assert!(
            !theirs.contains(hidden),
            "opponent observation leaked {hidden}"
        );
    }
    assert!(g
        .observe(PlayerId::Two)
        .legal_actions
        .iter()
        .all(|a| !matches!(a.action, Action::PlayCard { .. })));
}
