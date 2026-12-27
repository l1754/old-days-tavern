use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_heroic_strike().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "CS2_105", "CS2_105", "CS2_106", "CS2_112", "EX1_411", "NEW1_018", "NEW1_022",
            "CS2_182", "CS2_120", "CS2_179", "EX1_105",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 9,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, id: &str) {
    let card = hand(g, PlayerId::One, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion)
        .then_some(g.p(PlayerId::One).board.len() as u8);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    );
}
fn swing(g: &mut Game, defender: Target) {
    apply(
        g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender,
        },
    );
}
fn atomic_invalid(g: &mut Game, action: Action) {
    let digest = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action
            }
        )
        .is_err());
    assert_eq!(digest, g.full_information_digest());
    assert_eq!(rng, g.state.rng);
}
#[test]
fn heroic_strike_unarmed_attack_uses_armor_and_normal_minion_retaliation() {
    let mut g = setup();
    let rng = g.state.rng.clone();
    play(&mut g, "CS2_105");
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 4);
    assert_eq!(g.state.rng, rng);
    assert!(g.p(PlayerId::One).weapon.is_none());
    g.pm(PlayerId::Two).armor = 2;
    swing(&mut g, Target::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).armor, 0);
    assert_eq!(g.p(PlayerId::Two).health, 28);
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
    let mut g = setup();
    play(&mut g, "CS2_105");
    let id = minion(&mut g, PlayerId::Two, "CS2_120");
    g.pm(PlayerId::One).armor = 1;
    let target = Target::Minion(g.handle(PlayerId::One, id));
    swing(&mut g, target);
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert_eq!(g.p(PlayerId::One).health, 29);
    assert_eq!(g.p(PlayerId::One).armor, 0);
}
#[test]
fn heroic_strike_stack_does_not_refresh_attacks_and_expires_before_opposing_turn() {
    let mut g = setup();
    play(&mut g, "CS2_105");
    swing(&mut g, Target::Hero(PlayerId::Two));
    play(&mut g, "CS2_105");
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 8);
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
    atomic_invalid(
        &mut g,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        },
    );
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 0);
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 0);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 0);
    let mut g = setup();
    play(&mut g, "CS2_105");
    play(&mut g, "CS2_105");
    swing(&mut g, Target::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).health, 22);
}
#[test]
fn heroic_strike_stacks_with_weapon_but_replacement_break_and_expiry_keep_weapon_separate() {
    let mut g = setup();
    play(&mut g, "CS2_106");
    play(&mut g, "CS2_105");
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 7);
    let id = minion(&mut g, PlayerId::Two, "CS2_182");
    let t = Target::Minion(g.handle(PlayerId::One, id));
    swing(&mut g, t);
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().durability, 1);
    assert_eq!(
        g.weapon_attack(PlayerId::One, g.p(PlayerId::One).weapon.as_ref().unwrap()),
        3
    );
    play(&mut g, "CS2_112");
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 9);
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
    g.effects(
        PlayerId::Two,
        &[EffectOp::DestroyOpposingWeapon],
        None,
        true,
        None,
        &mut vec![],
    );
    assert!(g.p(PlayerId::One).weapon.is_none());
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 4);
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 0);
}
#[test]
fn heroic_strike_gorehowl_loses_only_weapon_attack_and_weapon_sensitive_cards_ignore_hero_bonus() {
    let mut g = setup();
    play(&mut g, "EX1_411");
    play(&mut g, "CS2_105");
    let id = minion(&mut g, PlayerId::Two, "EX1_105");
    let t = Target::Minion(g.handle(PlayerId::One, id));
    swing(&mut g, t);
    let w = g.p(PlayerId::One).weapon.as_ref().unwrap();
    assert_eq!((g.weapon_attack(PlayerId::One, w), w.durability), (6, 1));
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 10);
    assert_eq!(g.p(PlayerId::One).health, 22);
    let corsair = g.def(&"NEW1_022".into()).clone();
    assert_eq!(g.card_cost(PlayerId::One, &corsair), 0);
    g.pm(PlayerId::One).mana = 10;
    play(&mut g, "NEW1_018");
    assert_eq!(g.minion_attack(g.p(PlayerId::One).board.last().unwrap()), 8);
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
}
#[test]
fn heroic_strike_freeze_taunt_and_invalid_target_remain_atomic() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "CS2_105");
    atomic_invalid(
        &mut g,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    play(&mut g, "CS2_105");
    g.pm(PlayerId::One).frozen = true;
    assert!(!g.legal_actions(PlayerId::One).iter().any(|a| matches!(
        a.action,
        Action::Attack {
            attacker: Target::Hero(_),
            ..
        }
    )));
    atomic_invalid(
        &mut g,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        },
    );
    g.pm(PlayerId::One).frozen = false;
    minion(&mut g, PlayerId::Two, "CS2_179");
    atomic_invalid(
        &mut g,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        },
    );
}
#[test]
fn heroic_strike_new_state_defaults_and_old_profile_rejection_preserve_compatibility() {
    let mut g = setup();
    let zero = serde_json::to_value(&g.state).unwrap();
    assert!(zero["players"][0].get("hero_attack_bonus").is_none());
    play(&mut g, "CS2_105");
    let value = serde_json::to_value(&g.state).unwrap();
    assert_eq!(value["players"][0]["hero_attack_bonus"], 4);
    let back: State = serde_json::from_value(value).unwrap();
    assert_eq!(g.state, back);
    let current = game_content::tgt_heroic_strike().unwrap();
    let mut manifest = current.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v60".into();
    let bad =
        ContentCatalog::checked_parts(manifest, current.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&bad).is_none());
}

#[test]
fn heroic_strike_zero_attack_gorehowl_keeps_negative_debt_behind_displayed_zero() {
    let mut g = setup();
    play(&mut g, "EX1_411");
    g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = 7;
    play(&mut g, "CS2_105");
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 4);
    let id = minion(&mut g, PlayerId::Two, "CS2_120");
    let t = Target::Minion(g.handle(PlayerId::One, id));
    swing(&mut g, t);
    let weapon = g.p(PlayerId::One).weapon.as_ref().unwrap();
    assert_eq!(weapon.attack_loss, 8);
    assert_eq!(g.weapon_attack(PlayerId::One, weapon), 0);
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 4);
    let view = g.observe(PlayerId::One);
    let public = view.players[0].weapon.as_ref().unwrap();
    assert_eq!(
        (public.attack, public.attack_deficit, public.durability),
        (0, 1, 1)
    );
    let corsair = g.def(&"NEW1_022".into()).clone();
    assert_eq!(g.card_cost(PlayerId::One, &corsair), 4);
    g.pm(PlayerId::One).mana = 10;
    play(&mut g, "NEW1_018");
    assert_eq!(g.minion_attack(g.p(PlayerId::One).board.last().unwrap()), 2);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(
        g.observe(PlayerId::Two).players[0]
            .weapon
            .as_ref()
            .unwrap()
            .attack_deficit,
        1
    );
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().attack_loss, 8);
}
