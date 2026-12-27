use super::tests::{apply, begin, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_water_elemental().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for (index, id) in ["EX1_032", "CS2_200"].into_iter().enumerate() {
        if !decks[1].iter().any(|c| c.0 == id) {
            decks[1][index] = id.into();
        }
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}
fn attack(g: &mut Game, a: EntityId, d: Target) -> Transition {
    apply(
        g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Minion(g.handle(PlayerId::One, a)),
            defender: d,
        },
    )
}
#[test]
fn armor_only_damage_freezes_hero_without_extra_rng_and_prevents_attack() {
    let mut g = setup();
    let water = minion(&mut g, PlayerId::One, "CS2_033");
    g.pm(PlayerId::Two).armor = 5;
    let rng = g.state.rng.clone();
    let transition = attack(&mut g, water, Target::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).armor, 2);
    assert_eq!(g.p(PlayerId::Two).health, 30);
    assert!(g.p(PlayerId::Two).frozen);
    assert_eq!(g.state.rng, rng);
    assert_eq!(
        transition
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Frozen { .. }))
            .count(),
        1
    );
}
#[test]
fn shield_blocks_freeze_but_dying_water_still_freezes_in_retaliation() {
    let mut g = setup();
    let water = minion(&mut g, PlayerId::One, "CS2_033");
    let shield = minion(&mut g, PlayerId::Two, "EX1_032");
    let target = Target::Minion(g.handle(PlayerId::One, shield));
    attack(&mut g, water, target);
    assert!(!g.p(PlayerId::Two).board[0].frozen);
    let mut g = setup();
    let ogre = minion(&mut g, PlayerId::Two, "CS2_200");
    minion(&mut g, PlayerId::One, "CS2_033");
    set_active(&mut g, PlayerId::Two);
    let action = Action::Attack {
        attacker: Target::Minion(g.handle(PlayerId::Two, ogre)),
        defender: Target::Minion(g.observe(PlayerId::Two).players[0].board[0].handle),
    };
    apply(&mut g, PlayerId::Two, action);
    assert!(g.p(PlayerId::One).board.is_empty());
    assert!(g.p(PlayerId::Two).board[0].frozen);
}
#[test]
fn silence_disables_freeze_and_illegal_attack_is_atomic() {
    let mut g = setup();
    let water = minion(&mut g, PlayerId::One, "CS2_033");
    g.pm(PlayerId::One).board[0].silenced = true;
    attack(&mut g, water, Target::Hero(PlayerId::Two));
    assert!(!g.p(PlayerId::Two).frozen);
    let before = g.full_information_digest();
    let request = ActionRequest {
        expected_revision: g.revision(),
        action: Action::Attack {
            attacker: Target::Minion(g.handle(PlayerId::One, water)),
            defender: Target::Hero(PlayerId::Two),
        },
    };
    assert!(g.apply(PlayerId::One, request).is_err());
    assert_eq!(g.full_information_digest(), before);
}
#[test]
fn old_profiles_and_noncombat_damage_sources_are_rejected() {
    let g = setup();
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v22".into();
    let content =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "test".into()).unwrap();
    assert!(semantics_for(&content).is_none());
    let mut cards = g.content.cards().clone();
    cards
        .get_mut(&"CS2_033".into())
        .unwrap()
        .effects
        .push(EffectOp::Damage {
            target: EffectTarget::OpposingHero,
            amount: 1,
        });
    let content =
        ContentCatalog::checked_parts(g.content.manifest().clone(), cards, "test".into()).unwrap();
    assert!(semantics_for(&content).is_none());
}

#[test]
fn frozen_observation_rebuilds_and_zero_damage_does_not_freeze() {
    let mut g = setup();
    let water = minion(&mut g, PlayerId::One, "CS2_033");
    attack(&mut g, water, Target::Hero(PlayerId::Two));
    let view = g.observe(PlayerId::One);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 7,
    };
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    assert!(rebuilt.freezes_on_damage(InternalTarget::Minion(
        rebuilt.p(PlayerId::One).board[0].card.id
    )));
    // A zero-attack minion's retaliation must not freeze, even with the ability.
    let mut cards = g.content.cards().clone();
    cards.get_mut(&"CS2_033".into()).unwrap().attack = 0;
    let content =
        ContentCatalog::checked_parts(g.content.manifest().clone(), cards, "zero".into()).unwrap();
    let mut zero = setup();
    zero.content = Arc::new(content);
    minion(&mut zero, PlayerId::One, "CS2_033");
    let ogre = minion(&mut zero, PlayerId::Two, "CS2_200");
    set_active(&mut zero, PlayerId::Two);
    let action = Action::Attack {
        attacker: Target::Minion(zero.handle(PlayerId::Two, ogre)),
        defender: Target::Minion(zero.observe(PlayerId::Two).players[0].board[0].handle),
    };
    apply(&mut zero, PlayerId::Two, action);
    assert!(!zero.p(PlayerId::Two).board[0].frozen);
}
