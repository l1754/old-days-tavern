use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_expanded().unwrap());
    let classes = [Class::Mage, Class::Mage];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 9786,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

#[test]
fn nullifier_taunt_forces_attacks_but_blocks_magic_and_silence_removes_both() {
    let mut g = setup();
    let p = PlayerId::One;
    let enemy = minion(&mut g, p.other(), "GVG_091");
    minion(&mut g, p.other(), "AT_102");
    let attacker = minion(&mut g, p, "AT_087");
    let defender = Target::Minion(g.handle(p, enemy));
    let fireball = hand(&mut g, p, "CS2_029");
    let legal = g.legal_actions(p);
    let attacks: Vec<_> = legal
        .iter()
        .filter_map(|a| {
            if let Action::Attack {
                attacker: Target::Minion(h),
                defender,
            } = a.action
            {
                (h == g.handle(p, attacker)).then_some(defender)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(attacks, vec![defender]);
    assert!(!legal
        .iter()
        .any(|a| matches!(a.action,Action::UseHeroPower{target:Some(t)} if t==defender)));
    assert!(!legal.iter().any(|a|matches!(a.action,Action::PlayCard{card,target:Some(t),..} if card==fireball&&t==defender)));
    let owl = hand(&mut g, p, "CS2_203");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: owl,
            target: Some(defender),
            position: Some(0),
            choice: None,
        },
    );
    let m = &g.observe(p).players[1].board[0];
    assert!(m.silenced && !m.taunt && !m.elusive);
    let legal = g.legal_actions(p);
    assert!(legal.iter().any(|a| a.action
        == Action::UseHeroPower {
            target: Some(defender)
        }));
    assert!(legal.iter().any(|a|matches!(a.action,Action::PlayCard{card,target:Some(t),..} if card==fireball&&t==defender)));
    assert!(legal.iter().any(|a| matches!(
        a.action,
        Action::Attack {
            defender: Target::Hero(PlayerId::Two),
            ..
        }
    )));
}

#[test]
fn kodo_ignores_nullifier_protection_and_taunt_and_discounts_a_followup_drake() {
    let mut g = setup();
    let p = PlayerId::One;
    minion(&mut g, p.other(), "GVG_091");
    minion(&mut g, p.other(), "AT_102");
    hand(&mut g, p, "BRM_025");
    hand(&mut g, p, "BRM_003");
    let kodo = hand(&mut g, p, "NEW1_041");
    let calls = g.state.rng.calls;
    let result = apply(
        &mut g,
        p,
        Action::PlayCard {
            card: kodo,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.state.rng.calls, calls + 1);
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e,PlayerEvent::Died{owner:PlayerId::Two,card} if card.0=="GVG_091")));
    assert!(!result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged { .. } | PlayerEvent::ShieldLost { .. }
    )));
    let view = g.observe(p);
    assert_eq!(view.minions_died_this_turn, 1);
    assert_eq!(
        view.hand
            .iter()
            .find(|c| c.card_id.0 == "BRM_003")
            .unwrap()
            .cost,
        4
    );
    let drake = view.hand.iter().find(|c| c.card_id.0 == "BRM_025").unwrap();
    assert_eq!(drake.cost, 5);
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: drake.handle,
            target: None,
            position: Some(1),
            choice: None,
        },
    );
    assert_eq!(g.p(p).mana, 0);
}

#[test]
fn hypotheses_keep_both_nullifier_flags_and_reject_inconsistent_public_combinations() {
    let mut g = setup();
    for p in PlayerId::ALL {
        minion(&mut g, p, "GVG_091");
    }
    let view = g.observe(PlayerId::One);
    let hidden = |v: &PlayerObservation| HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); v.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); v.players[1].hand_count],

        simulation_seed: 7,
    };
    let simulation = Game::from_hypothesis(g.content.clone(), &view, hidden(&view)).unwrap();
    assert_eq!(simulation.observe(PlayerId::One), view);
    for owner in PlayerId::ALL {
        for taunt in [true, false] {
            let mut forged = view.clone();
            let m = &mut forged.players[owner.index()].board[0];
            if taunt {
                m.taunt = false;
            } else {
                m.elusive = false;
            }
            assert!(Game::from_hypothesis(g.content.clone(), &forged, hidden(&forged)).is_err());
        }
    }
}
