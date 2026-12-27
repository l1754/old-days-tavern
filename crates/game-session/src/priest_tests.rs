//! Session boundary regressions; all states originate in legal synthetic games.
// The shared fixtures are also imported by the real-disk storage integration test.
use super::*;
#[path = "priest_test_scenarios.rs"]
mod scenarios;

fn command(s: &Session, _actor: PlayerId, action: Action, id: &str) -> Command {
    Command {
        protocol_version: 1,
        game_id: s.id.clone(),
        request_id: id.into(),
        expected_revision: s.game.revision(),
        action,
    }
}
fn no_private_metadata(value: &serde_json::Value) {
    match value {
        serde_json::Value::Object(object) => {
            for (key, child) in object {
                assert!(
                    ![
                        "seed",
                        "rng",
                        "rng_state",
                        "deck_ids",
                        "opponent_hand",
                        "copy_candidates",
                        "source_slot",
                        "source_handle",
                        "candidate_indices"
                    ]
                    .contains(&key.as_str()),
                    "private key {key}"
                );
                no_private_metadata(child);
            }
        }
        serde_json::Value::Array(array) => array.iter().for_each(no_private_metadata),
        _ => {}
    }
}
fn assert_private(s: &Session) {
    for viewer in PlayerId::ALL {
        let snapshot = s.snapshot(viewer);
        assert_eq!(snapshot.observation.viewer, viewer);
        no_private_metadata(&serde_json::to_value(&snapshot).unwrap());
        assert!(snapshot.observation.tracking_candidates.is_empty());
        for batch in &snapshot.log {
            for event in &batch.events {
                match event {
                    PlayerEvent::Created { player, card }
                    | PlayerEvent::Drawn { player, card, .. } => {
                        if *player != viewer {
                            assert!(card.is_none(), "opponent private identity leaked");
                        }
                    }
                    PlayerEvent::CopiedSpell { .. } => {
                        panic!("private copying must not use public Cho projection")
                    }
                    _ => {}
                }
            }
        }
    }
}
#[test]
fn priest_opponent_hidden_order_and_identity_do_not_enter_normal_snapshot() {
    let rig = scenarios::scenario("copy_cross_class");
    let original = rig.replay.config.clone();
    let mut changed = original.clone();
    changed.decks[1].rotate_left(1);
    assert_ne!(original.decks[1], changed.decks[1]);
    let mut a = Session::new("hidden-a".into(), rig.content.clone(), original).unwrap();
    let mut b = Session::new("hidden-b".into(), rig.content.clone(), changed).unwrap();
    for stage in 0..3 {
        let x = a.snapshot(PlayerId::One);
        let y = b.snapshot(PlayerId::One);
        assert_eq!(x.observation, y.observation);
        assert_eq!(x.log, y.log);
        assert_ne!(
            a.game.full_information_digest(),
            b.game.full_information_digest()
        );
        if stage < 2 {
            let p = PlayerId::ALL[stage];
            let ca = command(&a, p, Action::Mulligan { cards: vec![] }, "keep");
            let cb = command(&b, p, Action::Mulligan { cards: vec![] }, "keep");
            a.submit(p, ca).unwrap();
            b.submit(p, cb).unwrap();
        }
    }
    assert_private(&a);
    assert_private(&b);
}

fn assert_same(a: &Session, b: &Session) {
    assert_eq!(
        a.game.full_information_digest(),
        b.game.full_information_digest()
    );
    assert_eq!(a.full_replay(), b.full_replay());
    for viewer in PlayerId::ALL {
        let x = a.snapshot(viewer);
        let y = b.snapshot(viewer);
        assert_eq!(x.observation, y.observation);
        assert_eq!(x.log, y.log);
        assert_eq!(x.computer_pending, y.computer_pending);
        assert_eq!(a.game.legal_actions(viewer), b.game.legal_actions(viewer));
    }
    assert_private(a);
    assert_private(b);
}

#[test]
fn priest_dual_view_restore_and_retry_never_repeats_rng_draw_or_return() {
    for name in scenarios::CASES {
        let rig = scenarios::scenario(name);
        // Retry every action, including random copy, healing draws, skill replacement,
        // mulligan and EndTurn returns. The full digest includes authoritative RNG.
        let mut live = Session::new(
            format!("live-{name}"),
            rig.content.clone(),
            rig.replay.config.clone(),
        )
        .unwrap();
        let mut previous: Option<(PlayerId, Command, Ack)> = None;
        for (index, step) in rig.replay.steps.iter().enumerate() {
            let cmd = command(
                &live,
                step.actor,
                step.request.action.clone(),
                &format!("request-{index}"),
            );
            let ack = live.submit(step.actor, cmd.clone()).unwrap();
            let digest = live.game.full_information_digest();
            let replay = live.full_replay().clone();
            let views = PlayerId::ALL.map(|p| (live.snapshot(p).observation, live.snapshot(p).log));
            assert_eq!(live.submit(step.actor, cmd.clone()).unwrap(), ack);
            assert_eq!(live.game.full_information_digest(), digest);
            assert_eq!(live.full_replay(), &replay);
            assert_eq!(
                views,
                PlayerId::ALL.map(|p| (live.snapshot(p).observation, live.snapshot(p).log))
            );
            if let Some((actor, prior, prior_ack)) = &previous {
                assert_eq!(live.submit(*actor, prior.clone()).unwrap(), *prior_ack);
                assert_eq!(live.game.full_information_digest(), digest);
                assert_eq!(live.full_replay(), &replay);
                assert_eq!(
                    views,
                    PlayerId::ALL.map(|p| (live.snapshot(p).observation, live.snapshot(p).log))
                );
            }
            previous = Some((step.actor, cmd.clone(), ack));
            let mut conflict = cmd;
            conflict.action = Action::Concede;
            assert_eq!(
                live.submit(step.actor, conflict),
                Err(SessionError::DuplicateConflict)
            );
            assert_eq!(live.game.full_information_digest(), digest);
            assert_eq!(digest, step.digest);
            assert_private(&live);
        }
        for checkpoint in &rig.checkpoints {
            // The storage integration test separately persists the exact same prefixes
            // as both Save and Replay. No fake session-side rules or state mutation.
            let mut a = Session::from_replay(
                format!("a-{name}"),
                rig.content.clone(),
                checkpoint.replay.clone(),
            )
            .unwrap();
            let mut b = Session::from_replay(
                format!("b-{name}"),
                rig.content.clone(),
                checkpoint.replay.clone(),
            )
            .unwrap();
            assert_same(&a, &b);
            assert!(!checkpoint.name.is_empty());
            for viewer in PlayerId::ALL {
                if !checkpoint.witness[viewer.index()].is_empty() {
                    assert_eq!(
                        a.snapshot(viewer).log.last().unwrap().events,
                        checkpoint.witness[viewer.index()]
                    );
                }
            }
            let mut continued = 0;
            for offset in 0..3 {
                let next = rig.replay.steps.get(checkpoint.replay.steps.len() + offset);
                let actor = next.map_or_else(
                    || {
                        if a.game.phase() == Phase::Mulligan {
                            PlayerId::ALL
                                .into_iter()
                                .find(|p| {
                                    a.game
                                        .legal_actions(*p)
                                        .iter()
                                        .any(|l| matches!(l.action, Action::Mulligan { .. }))
                                })
                                .unwrap()
                        } else {
                            a.game.active_player()
                        }
                    },
                    |step| step.actor,
                );
                let action = next.map_or_else(
                    || {
                        if a.game.phase() == Phase::Mulligan {
                            Action::Mulligan { cards: vec![] }
                        } else {
                            Action::EndTurn
                        }
                    },
                    |step| step.request.action.clone(),
                );
                let ca = command(&a, actor, action.clone(), &format!("continue-{offset}"));
                let cb = command(&b, actor, action, &format!("continue-{offset}"));
                assert_eq!(b.submit(actor, ca.clone()), Err(SessionError::WrongGame));
                let ack = a.submit(actor, ca.clone()).unwrap();
                b.submit(actor, cb).unwrap();
                assert_same(&a, &b);
                let digest = a.game.full_information_digest();
                assert_eq!(a.submit(actor, ca).unwrap(), ack);
                assert_eq!(a.game.full_information_digest(), digest);
                assert_same(&a, &b);
                continued += 1;
            }
            assert!(continued > 0);
        }
    }
}
