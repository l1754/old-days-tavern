use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

/// Neutral bodies used to fill a legal 30-card deck around the cards a test
/// actually needs. None of them appear in the extra lists below.
const FILLER: [&str; 15] = [
    "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120", "CS2_125", "CS2_124",
    "CS2_182", "CS2_179", "CS2_200", "CS2_189", "EX1_011", "CS2_131", "CS2_150",
];
/// The Druid seat always holds two copies of each v27 Choose One card: the
/// archived preset only carries one, and the suites below play both again.
const ONE: [&str; 4] = ["NEW1_007", "NEW1_007", "EX1_166", "EX1_166"];
/// An unsilenced elusive body and a deathrattle body on the opposing side.
const TWO: [&str; 2] = ["NEW1_023", "EX1_110"];

fn deck_with(extra: &[&str]) -> Vec<CardId> {
    assert!(
        extra.len().is_multiple_of(2) && extra.len() <= 6,
        "extras must keep the deck at 30 with paired fillers"
    );
    let pairs = (30 - extra.len()) / 2;
    let mut deck: Vec<CardId> = FILLER[..pairs]
        .iter()
        .flat_map(|id| [CardId::from(*id), CardId::from(*id)])
        .collect();
    deck.extend(extra.iter().map(|id| CardId::from(*id)));
    deck
}

fn setup() -> Game {
    let content = Arc::new(game_content::classic_classes_v27().unwrap());
    let classes = [Class::Druid, Class::Warrior];
    let decks = [deck_with(&ONE), deck_with(&TWO)];
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 27,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

fn play(
    card: EntityHandle,
    branch: Option<&str>,
    target: Option<Target>,
    position: Option<u8>,
) -> Action {
    Action::PlayCard {
        card,
        target,
        position,
        choice: branch.map(CardId::from),
    }
}

fn rejected(g: &Game, action: &Action) -> bool {
    matches!(
        g.validate_action(PlayerId::One, action),
        Err(RuleError::InvalidAction)
    )
}

fn plays_of(g: &Game, card: EntityHandle) -> Vec<Action> {
    g.legal_actions(PlayerId::One)
        .into_iter()
        .map(|a| a.action)
        .filter(|a| matches!(a, Action::PlayCard { card: c, .. } if *c == card))
        .collect()
}

fn targets(actions: &[Action]) -> Vec<Option<Target>> {
    actions
        .iter()
        .map(|a| match a {
            Action::PlayCard { target, .. } => *target,
            _ => unreachable!(),
        })
        .collect()
}

fn branch_of(action: &Action) -> &str {
    match action {
        Action::PlayCard {
            choice: Some(choice),
            ..
        } => choice.0.as_str(),
        _ => panic!("a Choose One action always names a branch: {action:?}"),
    }
}

fn only(actions: &[Action], branch: &str) -> Vec<Action> {
    actions
        .iter()
        .filter(|a| branch_of(a) == branch)
        .cloned()
        .collect()
}

fn branch_field(action: &Action) -> Option<CardId> {
    match action {
        Action::PlayCard { choice, .. } => choice.clone(),
        _ => unreachable!(),
    }
}

#[test]
fn starfall_with_an_empty_board_only_offers_its_untargeted_sweep() {
    let mut g = setup();
    let starfall = hand(&mut g, PlayerId::One, "NEW1_007");
    let keeper = hand(&mut g, PlayerId::One, "EX1_166");
    assert!(g.p(PlayerId::One).board.is_empty() && g.p(PlayerId::Two).board.is_empty());
    // The five-damage branch needs a minion target, so an empty board leaves
    // exactly the archived sweep.
    assert_eq!(
        plays_of(&g, starfall),
        vec![play(starfall, Some("NEW1_007a"), None, None)]
    );
    // Keeper is a minion: its placement is enumerated, and the silence branch
    // has no legal target at all.
    assert_eq!(
        plays_of(&g, keeper),
        vec![
            play(
                keeper,
                Some("EX1_166a"),
                Some(Target::Hero(PlayerId::One)),
                Some(0)
            ),
            play(
                keeper,
                Some("EX1_166a"),
                Some(Target::Hero(PlayerId::Two)),
                Some(0)
            ),
        ]
    );
    // A Choose One card is never offered without a branch.
    for action in plays_of(&g, starfall)
        .iter()
        .chain(plays_of(&g, keeper).iter())
    {
        assert!(branch_field(action).is_some());
    }
}

#[test]
fn starfall_targets_every_minion_on_both_sides_but_never_a_hero_or_an_elusive_body() {
    let mut g = setup();
    let starfall = hand(&mut g, PlayerId::One, "NEW1_007");
    let friendly = minion(&mut g, PlayerId::One, "CS2_231");
    let elusive = minion(&mut g, PlayerId::Two, "NEW1_023");
    let threat = minion(&mut g, PlayerId::Two, "EX1_110");
    let actions = plays_of(&g, starfall);
    assert_eq!(
        only(&actions, "NEW1_007a"),
        vec![play(starfall, Some("NEW1_007a"), None, None)]
    );
    // The sweep never borrows a target.
    let hit = only(&actions, "NEW1_007b");
    assert_eq!(
        targets(&hit),
        vec![
            Some(Target::Minion(g.handle(PlayerId::One, friendly))),
            Some(Target::Minion(g.handle(PlayerId::One, threat))),
        ]
    );
    assert!(!targets(&hit)
        .iter()
        .any(|t| matches!(t, Some(Target::Hero(_)))));
    assert!(!targets(&hit).contains(&Some(Target::Minion(g.handle(PlayerId::One, elusive)))));
}

#[test]
fn keeper_offers_heroes_on_its_damage_branch_and_only_minions_for_silence() {
    let mut g = setup();
    let keeper = hand(&mut g, PlayerId::One, "EX1_166");
    let friendly = minion(&mut g, PlayerId::One, "CS2_231");
    let elusive = minion(&mut g, PlayerId::Two, "NEW1_023");
    let actions = plays_of(&g, keeper);
    let damage = only(&actions, "EX1_166a");
    let silence = only(&actions, "EX1_166b");
    // Two heroes plus the friendly body, each with every legal placement (the
    // one-slot board has two insertion points).
    assert_eq!(damage.len(), 6);
    assert_eq!(silence.len(), 2);
    let friendly_target = Some(Target::Minion(g.handle(PlayerId::One, friendly)));
    assert_eq!(targets(&silence), vec![friendly_target, friendly_target]);
    let damage_targets = targets(&damage);
    for hero in [PlayerId::One, PlayerId::Two] {
        assert!(
            damage_targets.contains(&Some(Target::Hero(hero))),
            "the character branch must reach {hero:?}"
        );
    }
    assert!(!damage_targets.contains(&Some(Target::Minion(g.handle(PlayerId::One, elusive)))));
    // Keeper always needs a slot; the branch contract never supplies placement.
    for action in &actions {
        let Action::PlayCard { position, .. } = action else {
            unreachable!()
        };
        assert!(
            position.is_some() && *position <= Some(1),
            "a minion Choose One card needs a legal slot: {action:?}"
        );
    }
}

#[test]
fn keeper_damage_branch_hits_the_opposing_hero_and_enters_play() {
    let mut g = setup();
    let keeper = hand(&mut g, PlayerId::One, "EX1_166");
    let health = g.p(PlayerId::Two).health;
    apply(
        &mut g,
        PlayerId::One,
        play(
            keeper,
            Some("EX1_166a"),
            Some(Target::Hero(PlayerId::Two)),
            Some(0),
        ),
    );
    assert_eq!(g.p(PlayerId::Two).health, health - 2);
    // Keeper is a minion, so its branch resolves as its own battlecry and never
    // as a spell: no spell power is added here.
    assert_eq!(g.p(PlayerId::One).board.len(), 1);
    let body = &g.p(PlayerId::One).board[0];
    assert_eq!(body.card.card.0, "EX1_166");
    assert_eq!((body.damage, g.minion_max_health(body)), (0, 4));
    assert_eq!(g.p(PlayerId::One).mana, 6);
}

#[test]
fn keeper_silence_branch_clears_public_enchantments() {
    let mut g = setup();
    let keeper = hand(&mut g, PlayerId::One, "EX1_166");
    let target = minion(&mut g, PlayerId::Two, "EX1_110");
    g.pm(PlayerId::Two).board[0].attack_bonus = 2;
    g.pm(PlayerId::Two).board[0].divine_shield = true;
    g.pm(PlayerId::Two).board[0].granted_taunt = true;
    let at_target = Target::Minion(g.handle(PlayerId::One, target));
    apply(
        &mut g,
        PlayerId::One,
        play(keeper, Some("EX1_166b"), Some(at_target), Some(0)),
    );
    let silenced = &g.p(PlayerId::Two).board[0];
    assert!(silenced.silenced);
    assert_eq!(silenced.attack_bonus, 0);
    assert!(!silenced.divine_shield);
    assert!(!silenced.granted_taunt);
    assert!(g.locate(target).is_some());
}

#[test]
fn starfall_sweep_adds_spell_power_and_resolves_deaths_after_the_whole_batch() {
    let mut g = setup();
    let starfall = hand(&mut g, PlayerId::One, "NEW1_007");
    let friend = minion(&mut g, PlayerId::One, "CS2_231");
    let doomed = minion(&mut g, PlayerId::Two, "EX1_110");
    let survivor = minion(&mut g, PlayerId::Two, "NEW1_023");
    // One point of spell damage on the friendly board, and exactly lethal damage
    // on the first enemy body.
    g.pm(PlayerId::One).board[0].spell_damage_bonus = 1;
    let max = g.minion_max_health(&g.p(PlayerId::Two).board[0]);
    g.pm(PlayerId::Two).board[0].damage = max - 1;
    g.pm(PlayerId::Two).board[1].health_bonus = 10;
    let transition = apply(
        &mut g,
        PlayerId::One,
        play(starfall, Some("NEW1_007a"), None, None),
    );
    // The enemy bodies take 3 (2 + spell power); the friendly body takes none.
    assert!(g.locate(doomed).is_none());
    assert!(g.locate(survivor).is_some());
    let hit = g.locate(survivor).unwrap();
    assert_eq!(g.p(hit.0).board[hit.1].damage, 3);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    let last_damage = transition
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    let first_death = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert!(
        last_damage < first_death,
        "the whole sweep resolves before the death checkpoint"
    );
    assert!(g.locate(friend).is_some());
}

#[test]
fn starfall_sweep_snapshots_the_enemy_set_before_deaths_resolve() {
    let mut g = setup();
    let starfall = hand(&mut g, PlayerId::One, "NEW1_007");
    let cairne = minion(&mut g, PlayerId::Two, "EX1_110");
    let other = minion(&mut g, PlayerId::Two, "CS2_231");
    g.pm(PlayerId::Two).board[1].health_bonus = 10;
    // Cairne dies to the sweep and its deathrattle summons Baine. The set taken
    // before the damage events must not include the body that enters afterwards.
    let max = g.minion_max_health(&g.p(PlayerId::Two).board[0]);
    g.pm(PlayerId::Two).board[0].damage = max - 1;
    apply(
        &mut g,
        PlayerId::One,
        play(starfall, Some("NEW1_007a"), None, None),
    );
    assert!(g.locate(cairne).is_none());
    assert!(
        g.p(PlayerId::Two)
            .board
            .iter()
            .any(|m| m.card.card.0 == "EX1_110t"),
        "Baine enters play at the death checkpoint"
    );
    let baine = g
        .p(PlayerId::Two)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_110t")
        .unwrap();
    assert_eq!(baine.damage, 0);
    let survivor = g
        .p(PlayerId::Two)
        .board
        .iter()
        .find(|m| m.card.id == other)
        .unwrap();
    assert_eq!(survivor.damage, 2);
}

#[test]
fn starfall_five_damage_branch_shows_spell_power_and_a_divine_shield_stops_it() {
    let mut g = setup();
    let first = hand(&mut g, PlayerId::One, "NEW1_007");
    let second = hand(&mut g, PlayerId::One, "NEW1_007");
    let armored = minion(&mut g, PlayerId::Two, "EX1_110");
    // A plain body: an unsilenced elusive minion is never a branch target, which
    // the targetability suite above asserts separately.
    let shield_holder = minion(&mut g, PlayerId::Two, "CS2_231");
    g.pm(PlayerId::Two).board[0].health_bonus = 10;
    g.pm(PlayerId::Two).board[1].divine_shield = true;
    g.pm(PlayerId::Two).board[1].health_bonus = 10;
    let at_armored = Target::Minion(g.handle(PlayerId::One, armored));
    let at_shield = Target::Minion(g.handle(PlayerId::One, shield_holder));
    apply(
        &mut g,
        PlayerId::One,
        play(first, Some("NEW1_007b"), Some(at_armored), None),
    );
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 5);
    let transition = apply(
        &mut g,
        PlayerId::One,
        play(second, Some("NEW1_007b"), Some(at_shield), None),
    );
    assert!(!g.p(PlayerId::Two).board[1].divine_shield);
    assert_eq!(g.p(PlayerId::Two).board[1].damage, 0);
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ShieldLost { .. })));
}

#[test]
fn keeper_damage_branch_never_adds_spell_power_and_loses_to_a_divine_shield() {
    let mut g = setup();
    let first = hand(&mut g, PlayerId::One, "EX1_166");
    let second = hand(&mut g, PlayerId::One, "EX1_166");
    let armored = minion(&mut g, PlayerId::Two, "EX1_110");
    let shielded = minion(&mut g, PlayerId::Two, "CS2_231");
    let source = minion(&mut g, PlayerId::One, "CS2_231");
    g.pm(PlayerId::Two).board[0].health_bonus = 10;
    g.pm(PlayerId::Two).board[1].health_bonus = 10;
    g.pm(PlayerId::Two).board[1].divine_shield = true;
    // Two points of friendly spell damage must not change a minion battlecry.
    g.pm(PlayerId::One).board[0].spell_damage_bonus = 2;
    let at_armored = Target::Minion(g.handle(PlayerId::One, armored));
    let at_shielded = Target::Minion(g.handle(PlayerId::One, shielded));
    apply(
        &mut g,
        PlayerId::One,
        play(first, Some("EX1_166a"), Some(at_armored), Some(1)),
    );
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 2);
    let transition = apply(
        &mut g,
        PlayerId::One,
        play(second, Some("EX1_166a"), Some(at_shielded), Some(2)),
    );
    assert!(!g.p(PlayerId::Two).board[1].divine_shield);
    assert_eq!(g.p(PlayerId::Two).board[1].damage, 0);
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ShieldLost { .. })));
    assert!(g.locate(source).is_some());
}

#[test]
fn starfall_sweep_on_an_empty_enemy_board_spends_mana_without_damage() {
    let mut g = setup();
    let starfall = hand(&mut g, PlayerId::One, "NEW1_007");
    let friend = minion(&mut g, PlayerId::One, "CS2_231");
    let transition = apply(
        &mut g,
        PlayerId::One,
        play(starfall, Some("NEW1_007a"), None, None),
    );
    assert_eq!(g.p(PlayerId::One).mana, 5);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert!(!transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    assert!(g.locate(friend).is_some());
}

#[test]
fn missing_forged_foreign_and_wrong_target_branches_are_rejected_atomically() {
    let mut g = setup();
    let starfall = hand(&mut g, PlayerId::One, "NEW1_007");
    let keeper = hand(&mut g, PlayerId::One, "EX1_166");
    let body = minion(&mut g, PlayerId::Two, "EX1_110");
    let at_minion = Some(Target::Minion(g.handle(PlayerId::One, body)));
    let illegal = [
        // omitted: the pre-v26 shape is illegal for a Choose One card
        play(starfall, None, None, None),
        play(keeper, None, Some(Target::Hero(PlayerId::Two)), Some(0)),
        // forged: a branch id that exists nowhere
        play(starfall, Some("NEW1_007c"), None, None),
        play(keeper, Some("EX1_166c"), at_minion, Some(0)),
        // foreign: a real branch of another Choose One card
        play(starfall, Some("EX1_166a"), None, None),
        play(keeper, Some("EX1_154a"), at_minion, Some(0)),
        // the parent card is not its own branch
        play(starfall, Some("NEW1_007"), None, None),
        play(keeper, Some("EX1_166"), at_minion, Some(0)),
        // wrong target class: the sweep takes no target at all
        play(starfall, Some("NEW1_007a"), at_minion, None),
        // the silence branch is minion-only
        play(
            keeper,
            Some("EX1_166b"),
            Some(Target::Hero(PlayerId::Two)),
            Some(0),
        ),
        // the archived five damage needs a minion, not a hero
        play(
            starfall,
            Some("NEW1_007b"),
            Some(Target::Hero(PlayerId::Two)),
            None,
        ),
        // a branch that needs a target never gets a placement instead
        play(keeper, Some("EX1_166a"), None, Some(0)),
        // a minion Choose One card always needs a slot
        play(
            keeper,
            Some("EX1_166a"),
            Some(Target::Hero(PlayerId::Two)),
            None,
        ),
    ];
    for action in &illegal {
        let before = g.full_information_digest();
        let revision = g.revision();
        let mana = g.p(PlayerId::One).mana;
        let hand_len = g.p(PlayerId::One).hand.len();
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
        assert_eq!(g.p(PlayerId::One).mana, mana, "mana paid before rejection");
        assert_eq!(g.p(PlayerId::One).hand.len(), hand_len);
    }
    // A registered branch cannot be replayed twice: the second copy is stale.
    let once = play(starfall, Some("NEW1_007b"), at_minion, None);
    apply(&mut g, PlayerId::One, once.clone());
    let after = g.full_information_digest();
    assert!(rejected(&g, &once));
    assert_eq!(g.full_information_digest(), after);
}

#[test]
fn v26_rejects_the_new_branches_and_v89_content_refuses_the_v27_cards() {
    let v26 = game_content::classic_classes_v26().unwrap();
    let v27 = game_content::classic_classes_v27().unwrap();
    assert_eq!(semantics_for(&v26), Some("engine-slice-v89"));
    assert_eq!(semantics_for(&v27), Some("engine-slice-v90"));
    assert!(v26.card(&"NEW1_007".into()).is_none());
    assert!(v26.card(&"EX1_166".into()).is_none());
    // Branch ids are internal options, never playable cards.
    for id in ["NEW1_007a", "NEW1_007b", "EX1_166a", "EX1_166b"] {
        assert!(v27.card(&id.into()).is_none(), "{id} must not be a card");
    }
    // The v26 release never learns the new branch ids: a v89 game rejects them.
    let classes = [Class::Druid, Class::Warrior];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&v26.identity().release_id, class).unwrap());
    let mut g = Game::new(
        Arc::new(v26.clone()),
        GameConfig {
            seed: 27,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    let swipe = hand(&mut g, PlayerId::One, "CS2_012");
    // Swipe is a character-targeted v25 card, so a hero target keeps this about
    // the branch field rather than about any board state.
    let at_hero = Some(Target::Hero(PlayerId::Two));
    assert!(rejected(&g, &play(swipe, Some("NEW1_007a"), at_hero, None)));
    assert!(rejected(&g, &play(swipe, Some("EX1_166a"), at_hero, None)));
    // The identical target without a branch stays legal on the old release.
    assert!(g
        .validate_action(PlayerId::One, &play(swipe, None, at_hero, None))
        .is_ok());
    // v89 content bundled with the v27 definitions is refused outright.
    let mut manifest = v27.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v89".into();
    let error =
        ContentCatalog::checked_parts(manifest, v27.cards().clone(), "test".into()).unwrap_err();
    assert_eq!(error, "invalid Choose One branch metadata");
    // The same narrowing applies in reverse: a v90 catalog keeps admitting the
    // frozen v26 branches unchanged.
    let mut manifest = v26.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v90".into();
    let widened = ContentCatalog::checked_parts(manifest, v26.cards().clone(), "test".into())
        .expect("the v26 branches stay valid at level 99");
    assert_eq!(semantics_for(&widened), Some("engine-slice-v90"));
    // Older material bundled with the new definitions is refused by the engine.
    let mut manifest = v27.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v88".into();
    let stale =
        ContentCatalog::checked_parts(manifest, v27.cards().clone(), "test".into()).unwrap_err();
    assert_eq!(stale, "invalid Choose One branch metadata");
}

#[test]
fn opponent_observation_never_names_a_hidden_v27_branch() {
    let mut g = setup();
    minion(&mut g, PlayerId::Two, "CS2_231");
    hand(&mut g, PlayerId::One, "NEW1_007");
    hand(&mut g, PlayerId::One, "EX1_166");
    // The owner sees their own branch ids: that is the control for this test.
    let mine = serde_json::to_string(&g.observe(PlayerId::One)).unwrap();
    assert!(mine.contains("NEW1_007a") && mine.contains("EX1_166a"));
    let theirs = serde_json::to_string(&g.observe(PlayerId::Two)).unwrap();
    for hidden in [
        "NEW1_007a",
        "NEW1_007b",
        "EX1_166a",
        "EX1_166b",
        "NEW1_007",
        "EX1_166",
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

#[test]
fn branch_ids_are_never_buildable_deck_cards() {
    let content = game_content::classic_classes_v27().unwrap();
    for id in ["NEW1_007a", "NEW1_007b", "EX1_166a", "EX1_166b"] {
        let deck: Vec<CardId> = (0..30).map(|_| CardId::from(id)).collect();
        let issues = inspect_deck(&content, Class::Druid, &deck);
        assert!(
            issues
                .iter()
                .any(|i| matches!(i, DeckIssue::UnknownCard { .. })),
            "{id} must be an unknown card, never a collection entry: {issues:?}"
        );
    }
}
