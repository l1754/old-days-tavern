use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let classes = [Class::Hunter, Class::Hunter];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v38().unwrap()),
        GameConfig {
            seed: 38,
            classes,
            decks: classes.map(|class| {
                game_content::fixed_deck_for("classic-4944-classes-v38", class).unwrap()
            }),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn inject(g: &mut Game, owner: PlayerId, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(owner).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}
fn body(g: &mut Game, owner: PlayerId, id: &str) -> EntityId {
    inject(g, owner, id);
    minion(g, owner, id)
}
fn target(g: &Game, id: EntityId) -> Target {
    Target::Minion(g.handle(PlayerId::One, id))
}
fn play(g: &mut Game, id: &str, target: Option<Target>) {
    g.pm(PlayerId::One).mana = 10;
    inject(g, PlayerId::One, id);
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
}

#[test]
fn mark_sets_maximum_not_damage_and_silence_restores_with_aura() {
    let mut g = setup();
    let enemy = body(&mut g, PlayerId::Two, "CS2_182");
    let own = body(&mut g, PlayerId::One, "CS2_182");
    let t = target(&g, enemy);
    play(&mut g, "CS2_084", Some(t));
    let m = &g.p(PlayerId::Two).board[g.locate(enemy).unwrap().1];
    assert_eq!((g.minion_max_health(m), m.damage), (1, 0));
    let t = target(&g, own);
    play(&mut g, "CS2_084", Some(t));
    assert_eq!(
        g.minion_max_health(&g.p(PlayerId::One).board[g.locate(own).unwrap().1]),
        1
    );
    let t = target(&g, enemy);
    inject(&mut g, PlayerId::One, "CS2_203");
    let card = hand(&mut g, PlayerId::One, "CS2_203");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(t),
            position: Some(0),
            choice: None,
        },
    );
    let m = &g.p(PlayerId::Two).board[g.locate(enemy).unwrap().1];
    assert_eq!(g.minion_max_health(m), 5);
}

#[test]
fn wrath_targets_enemy_beast_and_prevents_damage_not_destroy() {
    let mut g = setup();
    let enemy = body(&mut g, PlayerId::Two, "EX1_534t");
    let nonbeast = body(&mut g, PlayerId::Two, "CS2_182");
    inject(&mut g, PlayerId::One, "EX1_549");
    let card = hand(&mut g, PlayerId::One, "EX1_549");
    assert_eq!(
        g.validate_action(
            PlayerId::One,
            &Action::PlayCard {
                card,
                target: Some(target(&g, nonbeast)),
                position: None,
                choice: None
            }
        ),
        Err(RuleError::InvalidAction)
    );
    let t = target(&g, enemy);
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(t),
            position: None,
            choice: None,
        },
    );
    let m = &g.p(PlayerId::Two).board[g.locate(enemy).unwrap().1];
    assert_eq!(g.minion_attack(m), 4);
    assert!(m.immune_this_turn);
    let mut events = Vec::new();
    assert!(!g.damage(InternalTarget::Minion(enemy), 5, None, &mut events));
    assert_eq!(
        g.p(PlayerId::Two).board[g.locate(enemy).unwrap().1].damage,
        0
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Prevented {
            cause: PreventCause::Immune,
            ..
        }
    )));
    let mut events = Vec::new();
    g.checkpoint_with_destroyed(&mut events, &[enemy]);
    assert!(g.locate(enemy).is_none());
}

#[test]
fn longbow_only_protects_during_attack_not_other_damage() {
    let mut g = setup();
    let enemy = body(&mut g, PlayerId::Two, "CS2_182");
    play(&mut g, "DS1_188", None);
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().durability, 2);
    let mut events = Vec::new();
    g.damage(InternalTarget::Hero(PlayerId::One), 2, None, &mut events);
    assert_eq!(g.p(PlayerId::One).health, 28);
    let t = target(&g, enemy);
    apply(
        &mut g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: t,
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 28);
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().durability, 1);
    assert!(g.state.longbow_attack_window.is_none());
    let mut events = Vec::new();
    g.damage(InternalTarget::Hero(PlayerId::One), 1, None, &mut events);
    assert_eq!(g.p(PlayerId::One).health, 27);
}

#[test]
fn marked_minion_keeps_damage_and_live_health_aura_changes_lethality() {
    let mut g = setup();
    let target_id = body(&mut g, PlayerId::One, "CS2_182");
    let source = body(&mut g, PlayerId::One, "CS2_222");
    g.recompute_auras();
    let t = target(&g, target_id);
    play(&mut g, "CS2_084", Some(t));
    let m = &g.p(PlayerId::One).board[g.locate(target_id).unwrap().1];
    assert_eq!((g.minion_max_health(m), m.damage), (2, 0));
    let mut events = Vec::new();
    assert!(g.damage(InternalTarget::Minion(target_id), 1, None, &mut events));
    assert_eq!(
        g.p(PlayerId::One).board[g.locate(target_id).unwrap().1].damage,
        1
    );
    g.checkpoint_with_destroyed(&mut events, &[source]);
    assert!(g.locate(target_id).is_none());
    assert!(g.locate(source).is_none());
}

#[test]
fn wrath_shield_is_not_consumed_and_enchantment_expires_or_silences() {
    let mut g = setup();
    let beast = body(&mut g, PlayerId::One, "EX1_534t");
    let t = target(&g, beast);
    play(&mut g, "EX1_549", Some(t));
    let index = g.locate(beast).unwrap().1;
    g.pm(PlayerId::One).board[index].divine_shield = true;
    let mut events = Vec::new();
    assert!(!g.damage(InternalTarget::Minion(beast), 10, None, &mut events));
    assert!(g.p(PlayerId::One).board[g.locate(beast).unwrap().1].divine_shield);
    assert_eq!(
        g.p(PlayerId::One).board[g.locate(beast).unwrap().1].damage,
        0
    );
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let m = &g.p(PlayerId::One).board[g.locate(beast).unwrap().1];
    assert!(!m.immune_this_turn);
    assert_eq!(g.minion_attack(m), 2);
    set_active(&mut g, PlayerId::One);
    let t = target(&g, beast);
    play(&mut g, "EX1_549", Some(t));
    let mut events = Vec::new();
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(beast)),
        false,
        None,
        &mut events,
    );
    let m = &g.p(PlayerId::One).board[g.locate(beast).unwrap().1];
    assert!(!m.immune_this_turn);
    assert_eq!(g.minion_attack(m), 2);
}

#[test]
fn longbow_does_not_protect_while_defending() {
    let mut g = setup();
    play(&mut g, "DS1_188", None);
    let foe = body(&mut g, PlayerId::Two, "EX1_534t");
    set_active(&mut g, PlayerId::Two);
    let start = g.p(PlayerId::One).health;
    let t = Target::Minion(g.handle(PlayerId::Two, foe));
    apply(
        &mut g,
        PlayerId::Two,
        Action::Attack {
            attacker: t,
            defender: Target::Hero(PlayerId::One),
        },
    );
    assert_eq!(g.p(PlayerId::One).health, start - 2);
    assert!(g.state.longbow_attack_window.is_none());
}
#[test]
fn enchantments_follow_copy_and_controller_until_global_turn_end() {
    let mut g = setup();
    let beast = body(&mut g, PlayerId::One, "EX1_534t");
    let t = target(&g, beast);
    play(&mut g, "CS2_084", Some(t));
    let t = target(&g, beast);
    play(&mut g, "EX1_549", Some(t));
    let copy = body(&mut g, PlayerId::One, "EX1_564");
    let mut events = Vec::new();
    g.copy_minion_state(copy, beast, &mut events);
    let copied = &g.p(PlayerId::One).board[g.locate(copy).unwrap().1];
    assert_eq!(copied.set_max_health, Some(1));
    assert!(copied.immune_this_turn);
    g.take_control(PlayerId::Two, &mut events);
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
    assert_eq!(g.p(PlayerId::Two).board[0].set_max_health, Some(1));
    assert!(g.p(PlayerId::Two).board[0].immune_this_turn);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert!(!g.p(PlayerId::Two).board[0].immune_this_turn);
    assert_eq!(g.p(PlayerId::Two).board[0].set_max_health, Some(1));
}

#[test]
fn marked_aura_health_heals_only_to_its_current_maximum() {
    let mut g = setup();
    let marked = body(&mut g, PlayerId::One, "CS2_182");
    body(&mut g, PlayerId::One, "CS2_222");
    g.recompute_auras();
    let t = target(&g, marked);
    play(&mut g, "CS2_084", Some(t));
    let mut events = Vec::new();
    g.damage(InternalTarget::Minion(marked), 1, None, &mut events);
    g.heal(InternalTarget::Minion(marked), 9, None, &mut events);
    let m = &g.p(PlayerId::One).board[g.locate(marked).unwrap().1];
    assert_eq!((g.minion_max_health(m), m.damage), (2, 0));
}
