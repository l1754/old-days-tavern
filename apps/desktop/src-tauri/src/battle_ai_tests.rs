use super::*;
use game_engine::GameConfig;
use game_model::Class;
use std::sync::Mutex;

fn game() -> (Arc<ContentCatalog>, Session) {
    let content = Arc::new(game_content::classic_classes_v48().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    let session = Session::new(
        "test".into(),
        content.clone(),
        GameConfig {
            seed: 198374,
            classes,
            decks,
        },
    )
    .unwrap();
    (content, session)
}
fn setup(mode: Mode, base: String) -> Setup {
    let seat = |model: &str| Model {
        model: model.into(),
        base: base.clone(),
        key: format!("test-{model}"),
        effort: Effort::Default,
        max_tokens: 0,
        auto_tokens: false,
    };
    Setup {
        mode,
        one: Some(seat("alpha")),
        two: seat("beta"),
        limit: 300,
        delay_ms: None,
        descriptions: Default::default(),
    }
}
#[test]
fn duel_view_is_read_only_seat_scoped_and_rejects_takeover() {
    let (_, session) = game();
    let mut ai = Match::new(Some(setup(Mode::Duel, String::new())));
    for viewer in [PlayerId::One, PlayerId::Two] {
        ai.history.push(Entry {
            turn: 1,
            viewer,
            model: "test".into(),
            messages: json!({"prompt":"private"}),
            answer: json!({"action_id":2,"reason":format!("{viewer:?}"),"plan":"留牌","private":"secret"}),
        });
    }
    assert!(ai.spectator_view(&session, "old", PlayerId::One).is_err());
    for viewer in [PlayerId::One, PlayerId::Two] {
        let view = ai.spectator_view(&session, "test", viewer).unwrap();
        let mut expected = session.snapshot(viewer).observation;
        expected.legal_actions.clear();
        assert_eq!(view.snapshot.observation, expected);
        assert_eq!(
            view.notes,
            vec![json!({"turn":1,"model":"test","lines":[format!("{viewer:?}"),"留牌"]})]
        );
    }
    ai.setup = Some(setup(Mode::Hybrid, String::new()));
    assert!(ai.spectator_view(&session, "test", PlayerId::Two).is_err());
    ai.setup = None;
    assert!(ai.spectator_view(&session, "test", PlayerId::Two).is_err());
}

#[test]
fn hybrid_filters_search_choices_and_limits_calls() {
    let (_, mut session) = game();
    let mut ai = Match::new(Some(setup(Mode::Hybrid, "http://127.0.0.1:1/v1".into())));
    assert!(ai.ticket(&session).is_none());
    let duel = Match::new(Some(setup(Mode::Duel, "http://127.0.0.1:1/v1".into())));
    let one = duel.ticket(&session).unwrap();
    let keep = one
        .observation
        .legal_actions
        .iter()
        .find(|a| matches!(&a.action,Action::Mulligan{cards} if cards.is_empty()))
        .unwrap()
        .action_id;
    commit(&mut session, &one, keep).unwrap();
    let mut view = ai.ticket(&session).unwrap().observation;
    let (model, ids) = ai.begin(&view, &[]).unwrap();
    assert_eq!(model.model, "beta");
    assert!(ids.len() > 2);
    assert!(ai.begin(&view, &[]).is_none());
    view.phase = Phase::Playing;
    assert!(ai.begin(&view, &ids[..1]).is_none());
    assert!(ids.len() >= 6);
    assert_eq!(ai.begin(&view, &ids[..6]).unwrap().1, ids[..6]);
    assert!(ai.begin(&view, &ids[..2]).is_none());
    assert_eq!(ai.requests, 2);
}
#[test]
fn untrusted_response_cannot_expand_candidates_or_start_another_action() {
    for output in [
        r#"{"action_id":4}"#,
        r#"{"action_id":1,"follow_up":[42]}"#,
        r#"{"action_id":1,"follow_up":[{"type":"Concede"}]}"#,
        r#"{"action_id":1,"follow_up":[{"type":"TurnTimeout"}]}"#,
        r#"{"action_id":1,"focus":"illegal"}"#,
        r#"{"action_id":1,"action":"Concede"}"#,
        "not json",
    ] {
        assert!(parse(json!({"choices":[{"message":{"content":output}}]}), &[1, 2]).is_err());
    }
    let mut settings = setup(Mode::Duel, "http://example.org".into());
    assert!(settings.validate().is_err());
    settings = setup(Mode::Duel, "https://example.org/v1".into());
    settings.one = None;
    assert!(settings.validate().is_err());
    settings.mode = Mode::Pure;
    assert!(settings.validate().is_ok());
    settings.limit = 100000;
    assert!(settings.validate().is_ok());
    settings.limit = 0;
    assert!(settings.validate().is_ok());
    settings.limit = u64::MAX;
    assert!(settings.validate().is_err());
}
#[test]
fn failed_or_cancelled_calls_keep_the_authoritative_state_unchanged() {
    let (catalog, mut session) = game();
    let setup = |mode| Match::new(Some(setup(mode, "file:///invalid".into())));
    let first = setup(Mode::Duel).ticket(&session).unwrap();
    let keep = first
        .observation
        .legal_actions
        .iter()
        .find(|a| matches!(&a.action,Action::Mulligan{cards} if cards.is_empty()))
        .unwrap()
        .action_id;
    commit(&mut session, &first, keep).unwrap();
    let ticket = session.computer_ticket().unwrap();
    let id = ticket.observation.legal_actions[0].action_id;
    for mode in [Mode::Hybrid, Mode::Pure, Mode::Duel] {
        let controller = Mutex::new(Controller {
            ai: setup(mode),
            ..Default::default()
        });
        assert_eq!(
            choose(
                &controller,
                &ticket,
                &catalog,
                &[],
                Some(id),
                &AtomicBool::new(true)
            ),
            None
        );
        assert_eq!(controller.lock().unwrap().ai.requests, 0);
        let decision = choose(
            &controller,
            &ticket,
            &catalog,
            &[],
            Some(id),
            &AtomicBool::new(false),
        );
        assert_eq!(decision, (mode == Mode::Hybrid).then_some(id));
        assert_eq!(controller.lock().unwrap().ai.blocked, mode != Mode::Hybrid);
        assert_eq!(
            ticket.observation,
            session.computer_ticket().unwrap().observation
        );
    }
}

#[test]
#[cfg(windows)]
fn loopback_duel_plays_to_completion_with_separate_seats_and_replays() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        time::Duration,
    };
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let cfg = setup(
        Mode::Duel,
        format!("http://{}/v1", server.local_addr().unwrap()),
    );
    cfg.validate().unwrap();
    let (catalog, mut session) = game();
    let controller = Mutex::new(Controller {
        ai: Match::new(Some(cfg)),
        ..Default::default()
    });
    let mut seen = [0, 0];
    let mut asked = [None; 2];
    let mut continuations = 0;
    let mut avoided_requests = 0;
    for _ in 0..200 {
        let Some(ticket) = controller.lock().unwrap().ai.ticket(&session) else {
            break;
        };
        let view = &ticket.observation;
        let seat = view.viewer.index();
        let model = ["alpha", "beta"][seat];
        let offered: Vec<_> = view
            .legal_actions
            .iter()
            .filter(|a| !matches!(a.action, Action::Concede | Action::TurnTimeout))
            .collect();
        let end = offered
            .iter()
            .find(|a| {
                matches!(&a.action,Action::Mulligan{cards} if cards.is_empty())
                    || matches!(a.action, Action::EndTurn)
            })
            .unwrap()
            .action_id;
        let key = (view.phase, view.turn);
        let fresh = asked[seat] != Some(key);
        let pick = if fresh && view.phase == Phase::Playing {
            offered
                .iter()
                .find(|a| matches!(a.action, Action::UseHeroPower { .. }))
                .map_or(end, |a| a.action_id)
        } else {
            end
        };
        if !fresh && offered.len() > 1 {
            continuations += 1;
        }
        // One seat explicitly finishes after its power. The other leaves
        // the choice open and must be consulted again if options remain.
        let explicit_finish = view.viewer == PlayerId::Two;
        let reuse = explicit_finish && !fresh && offered.len() > 1;
        let before = controller.lock().unwrap().ai.requests;
        let id = std::thread::scope(|scope| {
            if offered.len() > 1 && !reuse {
                asked[seat] = Some(key);
                seen[seat] += 1;
                scope.spawn(||{
                    server.set_nonblocking(true).unwrap();
                    let check = fresh && view.turn==8 && view.phase==Phase::Playing;
                    for attempt in 0..=2*usize::from(check) {
                    let pick=if check && attempt==0 {end} else {pick};
                    let start=std::time::Instant::now();
                    let (mut socket,_)=loop{if let Ok(s)=server.accept(){break s;}assert!(start.elapsed()<Duration::from_secs(5));std::thread::sleep(Duration::from_millis(2));};
                    socket.set_nonblocking(false).unwrap();
                    socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                    let mut data=Vec::new();
                    loop{
                        let mut chunk=[0;8192];let n=socket.read(&mut chunk).unwrap();assert_ne!(n,0);
                        data.extend_from_slice(&chunk[..n]);
                        let s=String::from_utf8_lossy(&data);
                        if let Some((head,body))=s.split_once("\r\n\r\n"){
                            if let Ok(request)=serde_json::from_str::<Value>(body){
                                assert!(head.contains(&format!("Bearer test-{model}")));
                                assert_eq!(request["model"],model);
                                let input:Value=serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
                                if attempt>0 {
                                    assert_eq!(input["context"]["review"]["proposed_id"],end);
                                    assert!(input["context"]["review"]["warning"].as_str().unwrap().contains("法力"));
                                } else {assert!(input["context"]["review"].is_null());}
                                assert!(input.get("local_pick").is_none());assert_eq!(input["viewer"],json!(view.viewer));
                                assert_eq!(input["your_hand"].as_array().unwrap().len(),view.hand.len());
                                assert!(input["choices"][pick.to_string()].get("type").is_some());
                                if view.phase==Phase::Playing {
                                    let memory=&input["context"]["strategy"];
                                    assert_eq!(memory["opening"],format!("{model}-开局"));
                                    assert_eq!(memory["plan"],format!("{model}-后续"));
                                    assert_eq!(memory["opponent"],format!("{model}-猜测"));
                                }
                                for player in ["One","Two"]{
                                    for hidden in ["hand","deck","secrets","seed","rng"]{assert!(input[player].get(hidden).is_none());}
                                }
                                assert!(!body.contains("198374")&&!body.contains("Concede")&&!body.contains("test-alpha"));
                                break;
                            }
                        }
                    }
                    let reply=json!({"usage":{"prompt_tokens":345,"completion_tokens":67,"private":"not for display"},"choices":[{"message":{"content":json!({"action_id":if attempt==1{u32::MAX}else{pick},"comment":"ignored","finish_turn":explicit_finish,"reason":"保留手牌","opening":format!("{model}-开局"),"plan":format!("{model}-后续"),"opponent":format!("{model}-猜测")}).to_string()}}]}).to_string();
                    write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",reply.len(),reply).unwrap();
                    }
                });
            }
            let decide = || {
                choose(
                    &controller,
                    &ticket,
                    &catalog,
                    &[],
                    Some(end),
                    &AtomicBool::new(false),
                )
            };
            let first = decide();
            if fresh && view.turn == 8 && view.phase == Phase::Playing {
                assert!(first.is_none());
                unblock(&mut controller.lock().unwrap(), false).unwrap();
                decide().unwrap()
            } else {
                first.unwrap()
            }
        });
        assert_eq!(id, pick);
        if reuse {
            assert_eq!(controller.lock().unwrap().ai.requests, before);
            avoided_requests += 1;
        }
        commit(&mut session, &ticket, id).unwrap();
    }
    assert!(avoided_requests > 0 && continuations > avoided_requests);
    assert!(seen.iter().all(|n| *n > 2));
    {
        let guard = controller.lock().unwrap();
        assert_eq!(guard.ai.history.len() as u64, guard.ai.requests);
        assert_eq!(
            guard
                .ai
                .history
                .iter()
                .filter(|e| !e.answer["review"].is_null())
                .count(),
            2
        );
        for entry in &guard.ai.history {
            assert_eq!(entry.answer["usage"], json!({"input":345,"output":67}));
            let shown = entry.visible(false, true);
            assert_eq!(
                shown.get("messages").is_some(),
                entry.viewer == PlayerId::One
            );
            assert_eq!(shown.get("answer").is_some(), entry.viewer == PlayerId::One);
            if entry.viewer == PlayerId::Two {
                assert!(shown["public"]["One"].is_object());
                assert!(shown.get("usage").is_none());
                for field in [
                    "choices",
                    "your_hand",
                    "tracking",
                    "reason",
                    "action_id",
                    "strategy",
                    "opponent_plays",
                ] {
                    assert!(!shown["public"].to_string().contains(field));
                }
            }
            assert!(entry.visible(true, true)["messages"][1]["content"].is_string());
            if entry.answer["error"].is_null() {
                assert!(entry.visible(true, false)["answer"]["action_id"].is_number());
            } else {
                assert_eq!(entry.turn, 8);
                assert!(entry.answer["review"].is_object());
            }
        }
    }
    assert_eq!(
        controller.lock().unwrap().ai.requests,
        seen.iter().sum::<u64>() + 2 // One review and its retry on turn eight
    );
    let replay = session.full_replay();
    let restored = replay.replay(catalog).unwrap();
    for p in PlayerId::ALL {
        let view = session.snapshot(p).observation;
        assert_eq!(view.phase, Phase::Finished);
        assert_eq!(view, restored.observe(p));
    }
}

#[test]
fn request_cap_freezes_clock_until_control_is_returned() {
    let (catalog, session) = game();
    let mut cfg = setup(Mode::Duel, "https://example.org".into());
    cfg.limit = 1;
    let mut ai = Match::new(Some(cfg));
    let ticket = ai.ticket(&session).unwrap();
    ai.requests = 1;
    let ctrl = Mutex::new(Controller {
        ai,
        session: Some(session),
        cancel: None,
    });
    assert_eq!(
        choose(&ctrl, &ticket, &catalog, &[], None, &AtomicBool::new(false)),
        None
    );
    let mut guard = ctrl.lock().unwrap();
    assert!(guard.ai.blocked && guard.session.as_ref().unwrap().timer().paused);
    assert_eq!(guard.ai.requests, 1);
    unblock(&mut guard, true).unwrap();
    assert!(!guard.session.as_ref().unwrap().timer().paused);
    assert!(guard.ai.setup.is_none());
}

#[test]
fn recent_history_skips_secrets_and_private_zones() {
    use game_model::PlayerEvent;
    let (catalog, _) = game();
    let player = PlayerId::Two;
    let secret = game_model::CardId::from("EX1_295");
    assert!(catalog.card(&secret).unwrap().secret.is_some());
    let log = [game_session::EventBatch {
        actor: player,
        sequence: "1".into(),
        events: vec![
            PlayerEvent::SecretPlayed {
                player,
                card: Some(secret.clone()),
            },
            PlayerEvent::Played {
                player,
                card: secret,
                attack: None,
                health: None,
            },
            PlayerEvent::Played {
                player,
                card: "CS2_029".into(),
                attack: None,
                health: None,
            },
        ],
    }];
    assert_eq!(
        public_plays(&log, &catalog),
        vec![(player, "火球术".into())]
    );
}

#[test]
fn valid_plans_rebind_ids_and_only_hybrid_falls_back_locally() {
    let (_, session) = game();
    for mode in [Mode::Hybrid, Mode::Pure, Mode::Duel] {
        let mut ai = Match::new(Some(setup(mode, "http://127.0.0.1:1".into())));
        let mut v = Match::new(Some(setup(Mode::Duel, "http://127.0.0.1:1".into())))
            .ticket(&session)
            .unwrap()
            .observation;
        v.phase = Phase::Playing;
        v.viewer = PlayerId::Two;
        v.legal_actions = vec![
            game_model::LegalAction {
                action_id: 2,
                action: Action::UseHeroPower { target: None },
            },
            game_model::LegalAction {
                action_id: 3,
                action: Action::EndTurn,
            },
        ];
        let parsed = parse(json!({"choices":[{"message":{"content":r#"{"action_id":2,"follow_up":[{"type":"EndTurn"}]}"#}}]}), &[2,3]).unwrap();
        assert_eq!(parsed.follow_up[0].resolve(&v), Some(Action::EndTurn));
        assert!(Step::Future(Action::UseHeroPower {
            target: Some(game_model::Target::Hero(PlayerId::One))
        })
        .resolve(&v)
        .is_none());
        ai.begin(&v, &[2, 3]).unwrap();
        ai.plans[1].push_back(v.legal_actions[0].action.clone());
        v.legal_actions[0].action_id = 9;
        v.legal_actions[1].action_id = 2;
        assert!(ai.begin(&v, &[2, 9]).is_none());
        assert_eq!(ai.continued(&v, &[2, 9], Some(2)), Some(9));
        ai.plans[1].push_back(Action::Attack {
            attacker: game_model::Target::Hero(PlayerId::Two),
            defender: game_model::Target::Hero(PlayerId::One),
        });
        assert_eq!(
            ai.continued(&v, &[], Some(2)),
            (mode == Mode::Hybrid).then_some(2)
        );
        assert_eq!(ai.requests, 1);
        if mode != Mode::Hybrid {
            assert!(ai.begin(&v, &[]).is_some());
            ai.plans[1].push_back(Action::EndTurn);
            assert_eq!(ai.continued(&v, &[], Some(9)), Some(2));
            ai.plans[1].push_back(Action::EndTurn);
            let mut drawn = v.hand[0].clone();
            drawn.handle = game_model::EntityHandle(9999);
            v.hand.push(drawn);
            assert_eq!(ai.continued(&v, &[], Some(2)), None);
            assert!(ai.begin(&v, &[]).is_some());
        }
        let before = ai.requests;
        v.turn += 1;
        assert!(ai.begin(&v, &[2, 9]).is_some());
        assert_eq!(ai.requests, before + 1);
    }
}

#[test]
fn coin_power_and_secret_replanning() {
    let (catalog, mut session) = game();
    let mut ai = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
    for _ in 0..3 {
        let t = ai.ticket(&session).unwrap();
        let step = t
            .observation
            .legal_actions
            .iter()
            .find(|a| {
                matches!(&a.action,Action::Mulligan{cards} if cards.is_empty())
                    || matches!(a.action, Action::EndTurn)
            })
            .unwrap();
        commit(&mut session, &t, step.action_id).unwrap();
    }
    let t = ai.ticket(&session).unwrap();
    let v = &t.observation;
    let (model, ids) = ai.begin(v, &[]).unwrap();
    let payload = request(v, &catalog, &ids, &model, &[], None, json!({}));
    let data: Value =
        serde_json::from_str(payload["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(v.viewer, PlayerId::One);
    let power = Action::UseHeroPower {
        target: Some(game_model::Target::Hero(PlayerId::Two)),
    };
    assert!(!v.legal_actions.iter().any(|a| a.action == power));
    assert_eq!(data["future_actions"]["UseHeroPower"]["cost"], 2);
    assert_eq!(
        data["future_actions"]["UseHeroPower"]["base_needs_target"],
        true
    );
    let plan =
        json!({"action_id":data["coin"]["action_id"],"follow_up":[power],"finish_turn":true});
    let mut choice = parse(
        json!({"choices":[{"message":{"content":plan.to_string()}}]}),
        &ids,
    )
    .unwrap();
    choice.prepare(v, &ids).unwrap();
    ai.plans[0] = choice
        .follow_up
        .iter()
        .map(|s| s.resolve(v).unwrap())
        .collect();
    commit(&mut session, &t, choice.action_id).unwrap();
    for expected in [power, Action::EndTurn] {
        let t = ai.ticket(&session).unwrap();
        if matches!(expected, Action::UseHeroPower { .. }) {
            let mut wrong = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
            wrong.begin(v, &[]).unwrap();
            wrong.plans[0].extend([Action::UseHeroPower { target: None }, Action::EndTurn]);
            assert!(wrong.continued(&t.observation, &[], Some(1)).is_none());
            assert!(wrong.plans[0].is_empty());
            assert!(wrong.begin(&t.observation, &[]).is_some());
        }
        let id = ai.continued(&t.observation, &[], None).unwrap();
        assert!(t
            .observation
            .legal_actions
            .iter()
            .any(|a| a.action_id == id && a.action == expected));
        commit(&mut session, &t, id).unwrap();
    }
    assert_eq!(
        session.snapshot(PlayerId::Two).observation.players[1].health,
        29
    );
    assert_eq!(ai.requests, 1);
    let mut next = session.snapshot(PlayerId::Two).observation;
    next.players[0].secrets.push(game_model::SecretView {
        play_order: 1,
        card_id: None,
    });
    ai.begin(&next, &[]).unwrap();
    ai.plans[1].push_back(Action::EndTurn);
    next.players[0].secrets.clear();
    assert_eq!(ai.continued(&next, &[], Some(1)), None);
    assert!(ai.begin(&next, &[]).is_some());
}

#[test]
fn planned_minion_attack_waits_for_taunt_removal() {
    use game_model::{EntityHandle, LegalAction, Target};
    let (catalog, session) = game();
    let mut view = session.snapshot(PlayerId::One).observation;
    view.phase = Phase::Playing;
    view.hand.clear();
    let minion = |handle: u32, taunt: bool| {
        serde_json::from_value(json!({
            "handle":handle,"taunt":taunt,"can_attack":!taunt,"name":"fixture",
            "card_id":"TEST","attack":3,"health":2,"max_health":2
        }))
        .unwrap()
    };
    view.players[0].board = vec![minion(60, false), minion(61, false)];
    view.players[1].board = vec![minion(62, true)];
    let swing = |id, defender| Action::Attack {
        attacker: Target::Minion(EntityHandle(id)),
        defender,
    };
    let guard = Target::Minion(EntityHandle(62));
    let face = swing(61, Target::Hero(PlayerId::Two));
    view.legal_actions = vec![
        LegalAction {
            action_id: 1,
            action: swing(60, guard),
        },
        LegalAction {
            action_id: 2,
            action: swing(61, guard),
        },
        LegalAction {
            action_id: 3,
            action: Action::EndTurn,
        },
    ];
    let mut ai = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
    let (model, ids) = ai.begin(&view, &[]).unwrap();
    let payload = request(&view, &catalog, &ids, &model, &[], None, json!({}));
    let data: Value =
        serde_json::from_str(payload["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert!(data["future_actions"]["Attack"].is_object());
    assert_eq!(data["One"]["ready_minion_attack"], 6);
    assert!(matches!(
        difficulty(&view, &catalog, &ids),
        Difficulty::Tactical
    ));
    assert!(Step::Future(swing(62, Target::Hero(PlayerId::Two)))
        .resolve(&view)
        .is_none());
    let step = Step::Future(face.clone()).resolve(&view).unwrap();
    ai.plans[0].push_back(step.clone());
    assert!(ai.continued(&view, &[], None).is_none());
    ai.begin(&view, &[]).unwrap();
    ai.plans[0].push_back(step);
    view.players[1].board.clear();
    view.legal_actions = vec![LegalAction {
        action_id: 7,
        action: face,
    }];
    assert_eq!(ai.continued(&view, &[], None), Some(7));
}

#[test]
fn future_weapon_rebinds_only_after_coin_spent() {
    let (catalog, seed_session) = game();
    let mut config = seed_session.full_replay().config.clone();
    let axe = game_model::CardId::from("CS2_106");
    if !config.decks[1].contains(&axe) {
        config.decks[1][0] = axe.clone();
    }
    for seed in 1..=100 {
        config.seed = seed;
        let mut session = Session::new("combo".into(), catalog.clone(), config.clone()).unwrap();
        let mut ai = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
        for _ in 0..3 {
            let t = ai.ticket(&session).unwrap();
            let step = t
                .observation
                .legal_actions
                .iter()
                .find(|a| {
                    matches!(&a.action, Action::Mulligan{cards} if cards.is_empty())
                        || matches!(a.action, Action::EndTurn)
                })
                .unwrap();
            commit(&mut session, &t, step.action_id).unwrap();
        }
        let t = ai.ticket(&session).unwrap();
        let v = &t.observation;
        let Some(card) = v.hand.iter().find(|c| c.card_id == axe) else {
            continue;
        };
        let coin = v.hand.iter().find(|c| c.card_id.0 == "GAME_005").unwrap();
        let (_, ids) = ai.begin(v, &[]).unwrap();
        let first = v
            .legal_actions
            .iter()
            .find(|a| matches!(a.action, Action::PlayCard{card,..} if card==coin.handle))
            .unwrap()
            .action_id;
        let payload = request(v, &catalog, &ids, &test_model(), &[], None, json!({}));
        let data: Value =
            serde_json::from_str(payload["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert!(data.get("allowed_action_ids").is_none());
        assert_eq!(data["choices"].as_object().unwrap().len(), ids.len());
        assert!(ids
            .iter()
            .all(|id| data["choices"].get(id.to_string()).is_some()));
        assert_eq!(data["coin"]["action_id"], first);
        let retry = request(
            v,
            &catalog,
            &ids,
            &test_model(),
            &[],
            None,
            json!({"strategy":{"minimal_retry":true}}),
        );
        let minimal: Value =
            serde_json::from_str(retry["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert!(minimal.get("coin").is_none() && minimal.get("future_actions").is_none());
        assert_eq!(minimal["choices"], data["choices"]);
        assert_eq!(data["coin"]["enemy_health"], v.players[0].health);
        assert_eq!(data["coin"]["enemy_armor"], v.players[0].armor);
        assert!(data["choices"][first.to_string()].get("target").is_none());
        assert!(data["your_hand"][0].get("name").is_none());
        let original: Vec<_> = v
            .legal_actions
            .iter()
            .filter(|a| ids.contains(&a.action_id))
            .collect();
        assert!(data["choices"].to_string().len() < json!(original).to_string().len());
        assert!(data["coin"]["new_cost_matches"]
            .as_array()
            .unwrap()
            .iter()
            .any(|option| option["equip"]["card"] == json!(card.handle) && option["attack"] == 3));
        let attack = Action::Attack {
            attacker: game_model::Target::Hero(PlayerId::Two),
            defender: game_model::Target::Hero(PlayerId::One),
        };
        let equip = json!({"type":"PlayCard","card":card.handle,"target":null,"position":null});
        let prepare = |steps: Value| {
            let plan = json!({"action_id":first,"follow_up":steps,"finish_turn":true});
            let mut reply = parse(
                json!({"choices":[{"message":{"content":plan.to_string()}}]}),
                &ids,
            )
            .unwrap();
            reply.prepare(v, &ids).unwrap();
            reply
        };
        let repeated = prepare(json!([first, equip, attack]));
        assert_eq!(repeated.follow_up.len(), 3);
        assert!(repeated.adjustment.is_some());
        assert_eq!(repeated.follow_up[1].resolve(v), Some(attack.clone()));
        assert_eq!(repeated.follow_up[2].resolve(v), Some(Action::EndTurn));
        let expired = prepare(json!([equip,{"type":"PlayCard","card":99999},attack]));
        assert_eq!(expired.follow_up.len(), 1);
        assert!(expired.adjustment.is_some());
        let replayed = prepare(json!([equip, first, attack]));
        assert_eq!(replayed.follow_up.len(), 1);
        assert!(replayed.adjustment.is_some());
        assert_eq!(data["future_actions"]["Attack"], json!(attack));
        let plan = json!({"action_id":first,"follow_up":[equip,attack]});
        let answer = parse(
            json!({"choices":[{"message":{"content":plan.to_string()}}]}),
            &ids,
        )
        .unwrap();
        let action = answer.follow_up[0].resolve(v).unwrap();
        assert!(!v.legal_actions.iter().any(|a| a.action == action));
        ai.plans[1].push_back(action);
        ai.plans[1].push_back(answer.follow_up[1].resolve(v).unwrap());
        for target in [PlayerId::One, PlayerId::Two] {
            assert!(Step::Future(Action::Attack {
                attacker: game_model::Target::Hero(target),
                defender: game_model::Target::Hero(PlayerId::Two),
            })
            .resolve(v)
            .is_none());
        }
        commit(&mut session, &t, first).unwrap();
        let next = ai.ticket(&session).unwrap();
        let id = ai.continued(&next.observation, &[], None).unwrap();
        commit(&mut session, &next, id).unwrap();
        let view = session.snapshot(PlayerId::Two).observation;
        assert_eq!(view.players[1].weapon.as_ref().unwrap().card_id, axe);
        let next = ai.ticket(&session).unwrap();
        let id = ai.continued(&next.observation, &[], None).unwrap();
        commit(&mut session, &next, id).unwrap();
        assert_eq!(
            session.snapshot(PlayerId::Two).observation.players[0].health,
            27
        );
        assert_eq!(ai.requests, 1);
        return;
    }
    panic!("no axe opening");
}

#[test]
fn private_inventory_is_unordered_and_tactics_never_cross_seats() {
    let (catalog, session) = game();
    let mut cfg = setup(Mode::Duel, "https://example.org".into());
    let first = session.full_replay().config.decks[0][0].clone();
    cfg.descriptions
        .insert(first.clone(), "当期中文牌文".into());
    let mut ai = Match::new(Some(cfg));
    for viewer in PlayerId::ALL {
        ai.history.push(Entry {
            turn: 1,
            viewer,
            model: "test".into(),
            messages: Value::Null,
            answer: json!({"reason":format!("plan-{viewer:?}")}),
        });
    }
    let view = session.snapshot(PlayerId::One).observation;
    let mut config = session.full_replay().config.clone();
    let expected = session.deck_inventory(PlayerId::One);
    assert_eq!(expected.values().map(|v| v[0]).sum::<usize>(), 30);
    assert_eq!(
        expected.values().map(|v| v[1]).sum::<usize>(),
        view.players[0].deck_count
    );
    config.seed += 1;
    let other = Session::new("other".into(), catalog.clone(), config).unwrap();
    let ctrl = Controller {
        session: Some(session),
        ai,
        ..Default::default()
    };
    let details = context(&ctrl, &view, &catalog);
    assert_eq!(
        details["previous_plans"],
        json!([{"turn":1,"plan":"plan-One"}])
    );
    assert_eq!(details["cards"][&first.0]["text"], "当期中文牌文");
    for (id, counts) in &expected {
        let card = &details["cards"][&id.0];
        assert_eq!(card["start"], counts[0]);
        assert_eq!(card["left"], counts[1]);
    }
    let hidden = other.full_replay().config.decks[1]
        .iter()
        .find(|id| !other.full_replay().config.decks[0].contains(id))
        .unwrap();
    assert!(details["cards"].get(&hidden.0).is_none());
    let payload = request(&view, &catalog, &[1], &test_model(), &[], None, details);
    let content = payload["messages"][1]["content"].as_str().unwrap();
    assert!(content.starts_with(r#"{"deck":{"#));
    let sent: Value = serde_json::from_str(content).unwrap();
    for (id, counts) in &expected {
        let key = id.0.as_str();
        assert_eq!(sent["deck"][key]["start"], counts[0]);
        assert!(sent["deck"][key].get("left").is_none());
        assert_eq!(sent["remaining"][key], counts[1]);
        assert!(sent["context"]["cards"].get(key).is_none());
    }
    let entry = Entry {
        viewer: PlayerId::Two,
        turn: 1,
        model: "test".into(),
        answer: Value::Null,
        messages: payload["messages"].clone(),
    };
    assert!(entry.visible(false, true)["public"]
        .get("context")
        .is_none());
}
#[test]
fn deepseek_reasoning_settings_do_not_change_other_routes() {
    let mut model = setup(Mode::Pure, "https://api.deepseek.com/v1".into()).two;
    model.model = "deepseek-v4-flash".into();
    for (effort, expected) in [
        (Effort::Default, json!({})),
        (Effort::Off, json!({"thinking":{"type":"disabled"}})),
        (
            Effort::Low,
            json!({"thinking":{"type":"enabled"},"reasoning_effort":"low"}),
        ),
        (
            Effort::High,
            json!({"thinking":{"type":"enabled"},"reasoning_effort":"high"}),
        ),
        (
            Effort::Max,
            json!({"thinking":{"type":"enabled"},"reasoning_effort":"max"}),
        ),
    ] {
        let mut payload = json!({});
        model.effort = effort;
        model.apply_effort(&mut payload);
        assert_eq!(payload, expected);
    }
    model.base = "https://api.deepseek.com.invalid/v1".into();
    let mut payload = json!({});
    model.apply_effort(&mut payload);
    assert_eq!(payload, json!({}));
}

#[test]
fn bad_replies_explain_the_failure_without_repeating_raw_private_input() {
    for (raw, category) in [
        ("", "为空"),
        ("private-hand", "JSON"),
        (r#"{"action_id":"private-hand"}"#, "字段"),
        (r#"{"action_id":8}"#, "首步"),
        (r#"{"action_id":1,"follow_up":[8]}"#, "第 2 步"),
    ] {
        let err = parse(json!({"choices":[{"message":{"content":raw}}]}), &[1, 2])
            .err()
            .unwrap();
        assert!(err.contains(category) && !err.contains("private-hand"));
        let row = Entry {
            turn: 2,
            viewer: PlayerId::Two,
            model: "test".into(),
            answer: json!({"error":err,"elapsed_ms":114}),
            messages: json!([{},{"content":"private-hand"}]),
        };
        let safe = row.visible(false, true);
        assert_eq!(safe["failure"], err);
        assert_eq!(safe["elapsed_ms"], 114);
        assert!(!safe.to_string().contains("private-hand"));
        assert!(safe.get("messages").is_none() && safe.get("answer").is_none());
    }
}

#[test]
fn only_supported_efforts_reach_each_endpoint() {
    for (base, id, effort, expected) in [
        (
            "https://api.openai.com/v1",
            "gpt-5.4",
            Effort::Off,
            json!({"reasoning_effort":"none"}),
        ),
        (
            "https://api.openai.com/v1",
            "gpt-4.1-mini",
            Effort::High,
            json!({}),
        ),
        (
            "chatgpt:test",
            "gpt-5.3-codex",
            Effort::High,
            json!({"reasoning_effort":"high"}),
        ),
        (
            "https://api.grok.com/v1",
            "grok-4.7",
            Effort::Off,
            json!({}),
        ),
        (
            "https://api.grok.com/v1",
            "grok-4.7",
            Effort::Xhigh,
            json!({"reasoning_effort":"xhigh"}),
        ),
        (
            "https://api.moonshot.cn/v1",
            "kimi-k3.1-pro",
            Effort::Max,
            json!({"reasoning_effort":"max"}),
        ),
        (
            "https://dashscope.aliyuncs.com/compatible-mode/v1",
            "qwen3-vl-plus",
            Effort::On,
            json!({"enable_thinking":true}),
        ),
    ] {
        let model = Model {
            base: base.into(),
            model: id.into(),
            effort,
            max_tokens: 0,
            auto_tokens: false,
            key: String::new(),
        };
        let mut payload = json!({});
        model.apply_effort(&mut payload);
        assert_eq!(payload, expected);
    }
}

#[test]
fn discount_combo_and_mana_cards_enable_future_actions() {
    let catalog = game_content::classic_classes_v48().unwrap();
    for id in ["EX1_145", "EX1_169", "CS2_073", "EX1_608"] {
        assert!(
            enables_follow_up(catalog.card(&game_model::CardId::from(id)).unwrap()),
            "{id}"
        );
    }
    assert!(!enables_follow_up(
        catalog.card(&game_model::CardId::from("CS2_029")).unwrap()
    ));
}

#[test]
fn opening_survives_replans_and_failed_responses() {
    let (catalog, session) = game();
    let mut ctrl = Controller::default();
    for turn in 1..=8 {
        ctrl.ai.history.push(Entry{viewer:PlayerId::One,turn,model:"mock".into(),messages:Value::Null,
            answer:if turn==8 {json!({"error":"timeout"})}else{json!({"reason":"控场","opening":format!("start{turn}"),"plan":format!("plan{turn}"),"opponent":format!("estimate{turn}")})}});
    }
    ctrl.ai.history.push(Entry {
        viewer: PlayerId::One,
        turn: 7,
        model: "mock".into(),
        messages: Value::Null,
        answer: json!({"reason":"留解牌"}),
    });
    let data = context(
        &ctrl,
        &session.snapshot(PlayerId::One).observation,
        &catalog,
    );
    assert_eq!(data["previous_plans"][0]["plan"], "留解牌");
    assert_eq!(data["previous_plans"][1]["turn"], 6);
    assert_eq!(
        data["strategy"],
        json!({"opening":"start1","plan":"plan7","opponent":"estimate7"})
    );
    assert_eq!(data["previous_plans"].as_array().unwrap().len(), 3);
    assert_eq!(
        context(
            &ctrl,
            &session.snapshot(PlayerId::Two).observation,
            &catalog
        )["strategy"],
        json!({})
    );
}

#[test]
fn preparation_unlocks_fan_and_draw_invalidates_the_planned_end() {
    let (catalog, game) = game();
    let mut cfg = game.full_replay().config.clone();
    cfg.classes[1] = Class::Rogue;
    cfg.decks[1] =
        game_content::fixed_deck_for(&catalog.identity().release_id, Class::Rogue).unwrap();
    for (i, id) in ["EX1_145", "EX1_129"].iter().enumerate() {
        let id = game_model::CardId::from(*id);
        if !cfg.decks[1].contains(&id) {
            cfg.decks[1][i] = id;
        }
    }
    for seed in 1..=300 {
        cfg.seed = seed;
        let mut session = Session::new("prep".into(), catalog.clone(), cfg.clone()).unwrap();
        let mut ai = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
        for _ in 0..3 {
            let t = ai.ticket(&session).unwrap();
            let a = t
                .observation
                .legal_actions
                .iter()
                .find(|a| {
                    matches!(&a.action,Action::Mulligan{cards} if cards.is_empty())
                        || matches!(a.action, Action::EndTurn)
                })
                .unwrap();
            commit(&mut session, &t, a.action_id).unwrap();
        }
        let t = ai.ticket(&session).unwrap();
        let v = &t.observation;
        let Some(prep) = v.hand.iter().find(|c| c.card_id.0 == "EX1_145") else {
            continue;
        };
        let Some(fan) = v.hand.iter().find(|c| c.card_id.0 == "EX1_129") else {
            continue;
        };
        let (model, ids) = ai.begin(v, &[]).unwrap();
        let payload = request(v, &catalog, &ids, &test_model(), &[], None, json!({}));
        let data: Value =
            serde_json::from_str(payload["messages"][1]["content"].as_str().unwrap()).unwrap();
        let mut without_coin = v.clone();
        without_coin.hand.retain(|c| c.card_id.0 != "GAME_005");
        let no_coin = request(&without_coin, &catalog, &ids, &model, &[], None, json!({}));
        let forecast: Value =
            serde_json::from_str(no_coin["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(forecast["discounts"], data["discounts"]);
        assert!(data["discounts"][0]["spell_handle_est_cost"]
            .as_array()
            .unwrap()
            .contains(&json!([fan.handle, 0])));
        assert!(data["discounts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["card"] == json!(prep.handle) && d["next_spell_discount"] == 3));
        let first = v
            .legal_actions
            .iter()
            .find(|a| matches!(a.action,Action::PlayCard{card,..} if card==prep.handle))
            .unwrap()
            .action_id;
        let end = v
            .legal_actions
            .iter()
            .find(|a| a.action == Action::EndTurn)
            .unwrap()
            .action_id;
        let plan = json!({"action_id":first,"follow_up":[{"type":"PlayCard","card":fan.handle,"target":null,"position":null},end]});
        let reply = parse(
            json!({"choices":[{"message":{"content":plan.to_string()}}]}),
            &ids,
        )
        .unwrap();
        let seat = v.viewer.index();
        ai.plans[seat] = reply
            .follow_up
            .iter()
            .map(|step| step.resolve(v).unwrap())
            .collect();
        assert!(!v
            .legal_actions
            .iter()
            .any(|a| a.action == ai.plans[seat][0]));
        commit(&mut session, &t, first).unwrap();
        let t = ai.ticket(&session).unwrap();
        let id = ai.continued(&t.observation, &[], None).unwrap();
        commit(&mut session, &t, id).unwrap();
        let t = ai.ticket(&session).unwrap();
        assert!(t
            .observation
            .hand
            .iter()
            .any(|c| !ai.known_hand[seat].contains(&c.handle)));
        assert!(ai.continued(&t.observation, &[], None).is_none());
        assert!(ai.plans[seat].is_empty());
        assert_eq!(ai.begin(&t.observation, &[]).unwrap().0.model, model.model);
        assert_eq!(ai.requests, 2);
        return;
    }
    panic!("no preparation opening");
}

#[test]
fn deepseek_budget_is_opt_in_and_route_scoped() {
    let mut m = setup(Mode::Duel, "https://api.deepseek.com/v1".into()).two;
    m.model = "deepseek-v4-flash".into();
    m.max_tokens = 6144;
    let mut payload = json!({});
    m.apply_effort(&mut payload);
    assert_eq!(payload, json!({"max_tokens":6144}));
    m.effort = Effort::Low;
    m.apply_effort(&mut payload);
    assert_eq!(payload["reasoning_effort"], "low");
    assert_eq!(payload["max_tokens"], 6144);
    for n in [1, 12345, 393216] {
        m.max_tokens = n;
        let mut custom = json!({});
        m.apply_effort(&mut custom);
        assert_eq!(custom["max_tokens"], n);
    }
    m.max_tokens = 393217;
    assert!(m.validate().is_err());
    m.max_tokens = 0;
    let mut default = json!({});
    m.apply_effort(&mut default);
    assert!(default.get("max_tokens").is_none());
    m.auto_tokens = true;
    for (level, expected) in [
        (Effort::Default, Value::Null),
        (Effort::Off, json!(2048)),
        (Effort::Low, json!(8192)),
        (Effort::High, json!(16384)),
        (Effort::Max, json!(32768)),
    ] {
        m.effort = level;
        let mut auto = json!({});
        m.apply_effort(&mut auto);
        assert_eq!(auto["max_tokens"], expected);
    }
    m.base = "https://api.deepseek.com.invalid/v1".into();
    m.max_tokens = 4096;
    let mut other = json!({});
    m.apply_effort(&mut other);
    assert_eq!(other, json!({}));
}

#[test]
fn private_retry_feedback_is_scoped_to_seat_and_turn() {
    let (catalog, session) = game();
    let mut c = Controller::default();
    let mut v = session.snapshot(PlayerId::One).observation;
    c.ai.history.push(Entry {
        turn: v.turn,
        viewer: v.viewer,
        model: "stub".into(),
        messages: Value::Null,
        answer: json!({"error":"sensitive"}),
    });
    let details = context(&c, &v, &catalog);
    assert!(details["strategy"]["replan"]
        .as_str()
        .unwrap()
        .contains("失败"));
    assert!(!details.to_string().contains("sensitive"));
    v.viewer = PlayerId::Two;
    assert!(context(&c, &v, &catalog)["strategy"]
        .get("replan")
        .is_none());
    v.viewer = PlayerId::One;
    v.turn += 1;
    assert!(context(&c, &v, &catalog)["strategy"]
        .get("replan")
        .is_none());
}

#[test]
fn mulligan_instructions_only_request_a_selection_and_strategy() {
    let (catalog, session) = game();
    let mut ai = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
    let v = ai.ticket(&session).unwrap().observation;
    let (_, ids) = ai.begin(&v, &[]).unwrap();
    let payload = request(&v, &catalog, &ids, &test_model(), &[], None, json!({}));
    let prompt = payload["messages"][0]["content"].as_str().unwrap();
    assert!(prompt.contains("action_id") && prompt.contains("opening"));
    assert!(!prompt.contains("follow_up") && !prompt.contains("finish_turn"));
    assert!(ids.iter().all(|id| v
        .legal_actions
        .iter()
        .any(|a| a.action_id == *id && matches!(a.action, Action::Mulligan { .. }))));
}

#[test]
fn recover_unambiguous_wire_variants_without_changing_move_ids() {
    let data = json!({"action_id":"1","follow_up":["2",{"action_id":3},{"action_id":"4"}],"reason":null,"focus":null,"plan":null,"finish_turn":true});
    let result = parse(
        json!({"choices":[{"message":{"content":data.to_string()}}]}),
        &[1, 2, 3, 4],
    )
    .unwrap();
    assert_eq!(result.action_id, 1);
    assert_eq!(json!(result.follow_up), json!([2, 3, 4]));
    assert!(result.finish_turn);
    for raw in [
        r#"{"action_id":"01"}"#,
        r#"{"action_id":"+1"}"#,
        r#"{"action_id":1.0}"#,
        r#"{"action_id":1,"action_id":2}"#,
        r#"{"action_id":"9"}"#,
        r#"{"action_id":1,"follow_up":[{"action_id":"2","target":7}]}"#,
        r#"{"action_id":1,"follow_up":[{"action_id":2,"type":"Concede"}]}"#,
        r#"{"action_id":1,"follow_up":[{"action_id":"9"}]}"#,
        r#"{"action_id":1,"follow_up":[{"card":2}]}"#,
        r#"{"action_id":1,"finish_turn":"false"}"#,
        r#"{"action_id":1,"private":1}"#,
        r#"{"action_id":9,"reason":{"private":"raw"}}"#,
    ] {
        let error = parse(json!({"choices":[{"message":{"content":raw}}]}), &[1, 2])
            .err()
            .expect(raw);
        assert!(!error.contains("private") && !error.contains("raw"));
    }
}

#[test]
fn retry_contract_only_applies_to_failed_model_seat_in_current_turn() {
    let (catalog, session) = game();
    let mut ctrl = Controller {
        ai: Match::new(Some(setup(Mode::Duel, "https://example.org".into()))),
        session: Some(session),
        ..Default::default()
    };
    let mut v = ctrl
        .ai
        .ticket(ctrl.session.as_ref().unwrap())
        .unwrap()
        .observation;
    let (_, ids) = ctrl.ai.begin(&v, &[]).unwrap();
    ctrl.ai.history.push(Entry {
        turn: v.turn,
        viewer: v.viewer,
        model: "mock".into(),
        messages: Value::Null,
        answer: json!({"error":"模型回复被截断，已达输出上限"}),
    });
    assert!(ctrl.ai.recent_truncation(v.viewer));
    assert!(!ctrl.ai.recent_truncation(v.viewer.other()));
    ctrl.ai.blocked = true;
    assert!(ctrl.ai.ticket(ctrl.session.as_ref().unwrap()).is_none());
    assert_eq!(ctrl.ai.requests, 1);
    unblock(&mut ctrl, false).unwrap();
    assert_eq!(ctrl.ai.requests, 1);
    let prompt = |ctrl: &Controller, v: &PlayerObservation| {
        let p = request(
            v,
            &catalog,
            &ids,
            &test_model(),
            &[],
            None,
            context(ctrl, v, &catalog),
        );
        p["messages"][0]["content"].as_str().unwrap().to_owned()
    };
    assert!(prompt(&ctrl, &v).contains("唯一字段 action_id"));
    v.phase = Phase::Playing;
    assert!(prompt(&ctrl, &v).contains("不写其他字段"));
    ctrl.ai.history[0].answer = json!({"error":"模型响应读取超时（60 秒）"});
    assert!(prompt(&ctrl, &v).contains("不写其他字段"));
    ctrl.ai.history[0].answer = json!({"error":"模型字段 follow_up 类型错误"});
    assert!(prompt(&ctrl, &v).contains("不写其他字段"));
    v.turn += 1;
    assert!(!prompt(&ctrl, &v).contains("不写其他字段"));
    v.turn -= 1;
    v.viewer = v.viewer.other();
    assert!(!prompt(&ctrl, &v).contains("不写其他字段"));
    v.viewer = v.viewer.other();
    ctrl.ai.history[0].answer = json!({"error":"模型认证失败"});
    assert!(!prompt(&ctrl, &v).contains("不写其他字段"));
}

fn test_model() -> Model {
    setup(Mode::Duel, "https://example.org".into()).two
}

#[test]
fn quick_turn_keeps_card_rules_counts_and_all_move_ids() {
    let (catalog, session) = game();
    let mut ai = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
    let view = ai.ticket(&session).unwrap().observation;
    let (_, ids) = ai.begin(&view, &[]).unwrap();
    let ctrl = Controller {
        ai,
        session: Some(session),
        ..Default::default()
    };
    let mut model = test_model();
    model.model = "deepseek-v4-flash".into();
    model.base = "https://api.deepseek.com/v1".into();
    let plays = vec![(PlayerId::Two, "公开牌".to_string()); 24];
    let render = |m: &Model| {
        let p = request(
            &view,
            &catalog,
            &ids,
            m,
            &plays,
            None,
            context(&ctrl, &view, &catalog),
        );
        let text = p["messages"][1]["content"].as_str().unwrap();
        (text.len(), serde_json::from_str::<Value>(text).unwrap())
    };
    let (base, full) = render(&test_model());
    let (normal, standard) = render(&model);
    assert!(normal < base);
    model.effort = Effort::High;
    assert_eq!(render(&model).1, standard);
    model.effort = Effort::Low;
    let (size, short) = render(&model);
    assert!(size < base);
    assert_eq!(short, standard);
    assert_eq!(short["choices"], full["choices"]);
    assert_eq!(short["remaining"], full["remaining"]);
    assert_eq!(short["recent_plays"].as_array().unwrap().len(), 8);
    for (id, c) in full["deck"].as_object().unwrap() {
        let row = &short["deck"][id];
        for (k, v) in c.as_object().unwrap() {
            if let Some(i) = short["deck_columns"]
                .as_array()
                .unwrap()
                .iter()
                .position(|name| name == k)
            {
                assert_eq!(&row[i], v);
            } else {
                assert_eq!(&row[5][k], v);
            }
        }
    }
    model.base = "https://example.org".into();
    assert_eq!(render(&model).1, full);
}

#[test]
fn minimal_retry_rejects_unlisted_tail_without_inventing_an_end_turn() {
    let raw = r#"{"action_id":1,"follow_up":[2,{"type":"EndTurn"},3],"finish_turn":true}"#;
    let mut c = parse(json!({"choices":[{"message":{"content":raw}}]}), &[1, 2, 3]).unwrap();
    c.restrict_retry();
    assert_eq!(json!(c.follow_up), json!([2]));
    assert!(!c.finish_turn && c.adjustment.is_some());
}

#[test]
fn dynamic_depth_respects_profiles_pressure_and_retry() {
    let (catalog, session) = game();
    let mut view = session.snapshot(PlayerId::One).observation;
    let mut model:Model=serde_json::from_value(json!({"model":"deepseek-v4-flash","base":"https://api.deepseek.com","key":"","effort":"dynamic","auto_tokens":true})).unwrap();
    let payload = |m: &Model, v: &PlayerObservation, retry| {
        let mut current = m.clone();
        current.resolve_effort(v, &catalog, &[1, 2, 3], retry);
        let mut data = json!({});
        current.apply_effort(&mut data);
        assert!(!data.to_string().contains("dynamic"));
        data
    };
    assert_eq!(payload(&model, &view, false)["reasoning_effort"], "low");
    view.phase = Phase::Playing;
    view.players[0].health = 5;
    assert_eq!(payload(&model, &view, false)["reasoning_effort"], "high");
    view.players[0].armor = 10;
    assert_eq!(payload(&model, &view, false)["reasoning_effort"], "low");
    view.players[0].armor = 0;
    view.legal_actions = view
        .hand
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, c)| game_model::LegalAction {
            action_id: i as u32 + 1,
            action: Action::PlayCard {
                card: c.handle,
                target: None,
                position: None,
                choice: None,
            },
        })
        .collect();
    assert_eq!(payload(&model, &view, false)["reasoning_effort"], "high");
    assert_eq!(payload(&model, &view, true)["reasoning_effort"], "low");
    assert_eq!(payload(&model, &view, false)["max_tokens"], 16384);
    assert_eq!(payload(&model, &view, true)["max_tokens"], 8192);
    assert!(model.effort == Effort::Dynamic);
    view.legal_actions.truncate(1);
    for (route, id, expected) in [
        ("chatgpt:test", "gpt-5.3-codex", "medium"),
        ("https://api.grok.com/v1", "grok-4.7", "medium"),
        ("https://api.moonshot.cn/v1", "kimi-k3", "high"),
        ("https://api.openai.com/v1", "gpt-5.4", "medium"),
    ] {
        model.base = route.into();
        model.model = id.into();
        assert_eq!(payload(&model, &view, false)["reasoning_effort"], expected);
    }
    model.base = "https://dashscope.aliyuncs.com/compatible-mode/v1".into();
    model.model = "qwen3-vl-plus".into();
    assert_eq!(
        payload(&model, &view, false),
        json!({"enable_thinking":true})
    );
    assert_eq!(
        payload(&model, &view, true),
        json!({"enable_thinking":false})
    );
    model.effort = Effort::On;
    assert_eq!(
        payload(&model, &view, true),
        json!({"enable_thinking":true})
    );
    model.effort = Effort::Dynamic;
    model.base = "https://example.org".into();
    assert_eq!(payload(&model, &view, false), json!({}));
}

#[test]
fn dynamic_level_does_not_reveal_opponent_hand_complexity() {
    let history = |level: &str, compact: bool| {
        let mut state = json!({"One":{"board":[{"attack":3,"can_attack":false,"frozen":false}]},"Two":{"board":[]},"recent_plays":[1,2,3,4,5,6,7,8,9]});
        if compact {
            compact_board(&mut state["One"]);
            compact_plays(&mut state);
        }
        Entry {
            turn: 3,
            viewer: PlayerId::Two,
            model: "test".into(),
            answer: json!({"dynamic_effort":level,"deepseek":true}),
            messages: json!([{"content":level},{"content":state.to_string()}]),
        }
    };
    let entry = history("high", false);
    assert_eq!(
        entry.visible(false, true),
        history("low", true).visible(false, true)
    );
    assert!(!entry
        .visible(false, true)
        .to_string()
        .contains("dynamic_effort"));
    assert_eq!(
        entry.visible(true, true)["answer"]["dynamic_effort"],
        "high"
    );
}

#[test]
fn extra_shuffled_cards_share_remaining_counts_without_changing_start() {
    for compact in [false, true] {
        let state = json!({"context":{"cards":{
            "a":{"name":"甲","start":2,"left":0,"text":"旧版"},
            "b":{"name":"乙","start":0,"left":3,"text":"洗入"},
            "c":{"name":"丙"}
        }}});
        let data: Value = serde_json::from_str(&turn_message(state, compact)).unwrap();
        assert_eq!(data["remaining"], json!({"a":0,"b":3}));
        assert_eq!(data["deck"].as_object().unwrap().len(), 1);
        assert_eq!(data["context"]["cards"]["b"]["text"], "洗入");
        assert!(!data.to_string().contains("left"));
    }
}

#[test]
fn invalid_tactical_metadata_does_not_change_the_move_or_enter_memory() {
    let raw = json!({"action_id":1,"follow_up":[2],"opening":"控场","plan":["private"],"reason":{"action_id":3},"opponent":false});
    let reply = parse(
        json!({"choices":[{"message":{"content":raw.to_string()}}]}),
        &[1, 2, 3],
    )
    .unwrap();
    assert!(reply.adjustment.is_some());
    assert_eq!(reply.action_id, 1);
    assert_eq!(json!(reply.follow_up), json!([2]));
    assert_eq!(reply.opening, "控场");
    for field in [reply.reason, reply.plan, reply.opponent] {
        assert_eq!(field, "");
    }
}

#[test]
fn calm_coin_opening_is_quick_but_same_hand_near_lethal_is_not() {
    let (catalog, session) = game();
    let mut view = session.snapshot(PlayerId::One).observation;
    view.phase = Phase::Playing;
    view.hand[0].card_id = "GAME_005".into();
    view.hand[1].card_id = "CS2_231".into();
    view.legal_actions = view
        .hand
        .iter()
        .take(2)
        .enumerate()
        .map(|(i, c)| game_model::LegalAction {
            action_id: i as u32,
            action: Action::PlayCard {
                card: c.handle,
                target: None,
                position: None,
                choice: None,
            },
        })
        .collect();
    view.players[0].max_mana = 1;
    assert!(matches!(
        difficulty(&view, &catalog, &[0, 1]),
        Difficulty::Routine
    ));
    view.players[1].health = 3;
    assert!(matches!(
        difficulty(&view, &catalog, &[0, 1]),
        Difficulty::Tactical
    ));
}

#[test]
fn strategic_hints_follow_starting_lists_not_names_or_remaining_cards() {
    let (catalog, session) = game();
    let mut view = session.snapshot(PlayerId::One).observation;
    let mut checked = 0;
    for release in [
        "classic",
        game_content::NAXX_RELEASE,
        game_content::GVG_RELEASE,
    ] {
        for deck in game_content::preset_decks_for(release).unwrap() {
            let Some(style) = ["冰法", "动物园", "奇迹贼"]
                .into_iter()
                .find(|s| deck.name.contains(s))
            else {
                continue;
            };
            let mut inventory = std::collections::BTreeMap::new();
            for id in deck.cards {
                inventory.entry(id).or_insert([0usize; 2])[0] += 1;
            }
            view.players[0].class = deck.class;
            let result = strategy::hints(&view, &catalog, &inventory, None, &[0; 8]);
            assert_eq!(result["deck_plan"][0], style, "{}", deck.name);
            assert!(result.get("possible_opponent").is_none());
            checked += 1;
        }
    }
    assert!(checked >= 7);
}

#[test]
fn public_threats_respect_mana_evidence_and_attack_limits() {
    let (catalog, session) = game();
    let mut view = session.snapshot(PlayerId::One).observation;
    view.phase = Phase::Playing;
    view.players[1].class = Class::Mage;
    view.players[1].max_mana = 6;
    view.players[1].armor = 4;
    view.players[0].hero_attack_bonus = 3;
    let swing = game_model::LegalAction {
        action_id: 1,
        action: Action::Attack {
            attacker: game_model::Target::Hero(PlayerId::One),
            defender: game_model::Target::Hero(PlayerId::Two),
        },
    };
    view.legal_actions = vec![swing.clone(), swing];
    let seen = std::collections::BTreeMap::from([
        ("CS2_026".into(), 1),
        ("EX1_295".into(), 1),
        ("CS2_029".into(), 1),
    ]);
    let signals = |v: &PlayerObservation| {
        strategy::hints(v, &catalog, &Default::default(), Some(&seen), &[0; 8])
    };
    let first = signals(&view);
    assert_eq!(first["possible_opponent"], "冰法");
    assert_eq!(first["face_attack_once"], 3);
    assert_eq!(first["enemy_hp_armor"], 34);
    assert!(first["possible_threats"].to_string().contains("烈焰风暴"));
    assert_eq!(first["possible_threats"][0][3], 1);
    view.players[1].overload_pending = 1;
    assert!(!signals(&view)["possible_threats"]
        .to_string()
        .contains("烈焰风暴"));
}

#[test]
fn resource_signals_distinguish_burn_removal_and_setup_pairs() {
    let (catalog, session) = game();
    let mut view = session.snapshot(PlayerId::One).observation;
    view.phase = Phase::Playing;
    view.hand = ["CS2_022", "CS2_024", "CS2_031", "CS2_029"]
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let mut c = view.hand[0].clone();
            c.handle = game_model::EntityHandle(i as u32 + 1);
            c.card_id = (*id).into();
            c.cost = catalog.card(&c.card_id).unwrap().cost;
            c
        })
        .collect();
    let signals = strategy::hints(&view, &catalog, &Default::default(), None, &[0; 8]);
    assert_eq!(signals["hard_removal_handles"], json!([1]));
    assert_eq!(signals["burn_handle_base_damage"], json!([[2, 3], [4, 6]]));
    assert_eq!(signals["combo_handles_current_cost"], json!([[2, 3, 3]]));
}

// Recreate the recorded opening through engine commands, not a hand-built board.
fn freeze_turn_six() -> (Arc<ContentCatalog>, Session) {
    use game_model::{EntityHandle as H, Target};
    let (catalog, seed) = game();
    let mut config = seed.full_replay().config.clone();
    let decks = game_content::preset_decks().unwrap();
    config.decks = [decks[2].cards.clone(), decks[1].cards.clone()];
    let mut session = Session::new("freeze".into(), catalog.clone(), config).unwrap();
    let ai = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
    let play = |card, position, target| Action::PlayCard {
        card: H(card),
        target,
        position,
        choice: None,
    };
    for a in [
        Action::Mulligan { cards: vec![H(4)] },
        Action::Mulligan { cards: vec![H(1)] },
        Action::EndTurn,
        play(6, None, None),
        play(3, Some(0), None),
        Action::EndTurn,
        play(2, None, Some(Target::Minion(H(5)))),
        Action::EndTurn,
        play(9, Some(0), None),
        Action::EndTurn,
        play(3, None, None),
        Action::EndTurn,
    ] {
        let t = ai.ticket(&session).unwrap();
        let id = t
            .observation
            .legal_actions
            .iter()
            .find(|l| l.action == a)
            .unwrap()
            .action_id;
        commit(&mut session, &t, id).unwrap();
    }
    (catalog, session)
}

#[test]
fn freeze_turn_six_effort() {
    let (catalog, session) = freeze_turn_six();
    let v = session.snapshot(PlayerId::One).observation;
    assert_eq!(v.turn, 6);
    let ids: Vec<_> = v.legal_actions.iter().map(|a| a.action_id).collect();
    assert!(matches!(
        difficulty(&v, &catalog, &ids),
        Difficulty::Routine
    ));
    let mut model = test_model();
    model.base = "https://api.deepseek.com".into();
    model.model = "deepseek-v4-flash".into();
    model.effort = Effort::Dynamic;
    model.resolve_effort(&v, &catalog, &ids, false);
    assert!(model.effort == Effort::Low);
    let render = |m: &Model, retry| {
        request(
            &v,
            &catalog,
            &ids,
            m,
            &[],
            None,
            json!({"strategy":{"minimal_retry":retry}}),
        )
    };
    let quick = render(&model, false);
    model.effort = Effort::High;
    let deep = render(&model, false);
    assert_eq!(quick["messages"], deep["messages"]);
    assert_ne!(quick["reasoning_effort"], deep["reasoning_effort"]);
    model.effort = Effort::Dynamic;
    model.resolve_effort(&v, &catalog, &ids, true);
    let retry = render(&model, true);
    assert_eq!(retry["thinking"]["type"], "enabled");
    assert_eq!(retry["reasoning_effort"], "low");
    assert_eq!(quick["messages"][0], retry["messages"][0]);
    let mut different = v.clone();
    let copy = different
        .hand
        .iter()
        .find(|c| c.card_id.0 == "NEW1_021")
        .unwrap()
        .handle;
    different.hand_attack_bonuses.push((copy, 1));
    assert!(matches!(
        difficulty(&different, &catalog, &ids),
        Difficulty::Tactical
    ));
    let mut pressure = v;
    pressure.players[0].health = 4;
    assert!(matches!(
        difficulty(&pressure, &catalog, &ids),
        Difficulty::Critical
    ));
}

#[test]
fn freeze_following_turn_is_quick_without_trades() {
    use game_model::{EntityHandle as H, Target};
    let (catalog, mut session) = freeze_turn_six();
    let ai = Match::new(Some(setup(Mode::Duel, "https://example.org".into())));
    for action in [
        Action::Attack {
            attacker: Target::Minion(H(9)),
            defender: Target::Hero(PlayerId::Two),
        },
        Action::UseHeroPower {
            target: Some(Target::Minion(H(9))),
        },
        Action::EndTurn,
        Action::PlayCard {
            card: H(9),
            position: Some(0),
            target: None,
            choice: None,
        },
        Action::UseHeroPower { target: None },
        Action::EndTurn,
    ] {
        let t = ai.ticket(&session).unwrap();
        let id = t
            .observation
            .legal_actions
            .iter()
            .find(|a| a.action == action)
            .unwrap()
            .action_id;
        commit(&mut session, &t, id).unwrap();
    }
    let v = session.snapshot(PlayerId::One).observation;
    let ids: Vec<_> = v.legal_actions.iter().map(|a| a.action_id).collect();
    assert_eq!(v.turn, 8);
    assert!(matches!(
        difficulty(&v, &catalog, &ids),
        Difficulty::Routine
    ));
}

#[test]
fn tactical_checks_depend_on_visible_targets_and_damage() {
    use game_model::{EntityHandle, LegalAction, Target};
    let (catalog, session) = game();
    let mut v = session.snapshot(PlayerId::One).observation;
    v.phase = Phase::Playing;
    let unit = |id: &str, handle: u32, attack: u32| {
        serde_json::from_value(json!({
        "handle":handle,"name":"fixture","card_id":id,"attack":attack,"health":8,"max_health":8,"taunt":false,"can_attack":true
    })).unwrap()
    };
    let held = v.hand[0].handle;
    let play = Action::PlayCard {
        card: held,
        target: Some(Target::Minion(EntityHandle(60))),
        position: None,
        choice: None,
    };
    v.players[1].board = vec![unit("TEST", 60, 3)];
    v.hand[0].card_id = "EX1_410".into();
    assert!(strategy::review(&v, &catalog, &play).is_some());
    v.players[0].spell_damage = 1;
    assert!(strategy::review(&v, &catalog, &play).is_none());
    v.hand[0].card_id = "CS2_026".into();
    let play = Action::PlayCard {
        card: held,
        target: None,
        position: None,
        choice: None,
    };
    assert!(strategy::review(&v, &catalog, &play).is_none());
    v.players[1].board[0].frozen = true;
    assert!(strategy::review(&v, &catalog, &play).is_some());

    v.players[1].board.clear();
    v.players[1].health = 13;
    v.players[1].deck_count = 0;
    v.players[1].fatigue = 2;
    v.players[0].board = vec![unit("EX1_298", 61, 8)];
    v.hand[0].card_id = "EX1_249".into();
    v.legal_actions = vec![
        LegalAction {
            action_id: 1,
            action: play,
        },
        LegalAction {
            action_id: 2,
            action: Action::EndTurn,
        },
    ];
    let facts = strategy::hints(&v, &catalog, &Default::default(), None, &[0; 8]);
    assert_eq!(facts["end_sources"], json!([[held, 2, 13]]));
    assert!(strategy::review(&v, &catalog, &Action::EndTurn)
        .unwrap()
        .contains("疲劳"));
    v.players[0].board[0].silenced = true;
    assert!(strategy::review(&v, &catalog, &Action::EndTurn).is_none());
    v.players[0].board = vec![unit("TEST", 61, 3), unit("TEST", 62, 10)];
    v.players[1].class = Class::Mage;
    let swing = |id| Action::Attack {
        attacker: Target::Minion(EntityHandle(id)),
        defender: Target::Hero(PlayerId::Two),
    };
    v.legal_actions = vec![
        LegalAction {
            action_id: 1,
            action: swing(61),
        },
        LegalAction {
            action_id: 2,
            action: swing(62),
        },
    ];
    assert!(strategy::review(&v, &catalog, &Action::EndTurn).is_some());
    assert!(strategy::review(&v, &catalog, &swing(61)).is_none());
    v.players[1].secrets.push(game_model::SecretView {
        play_order: 1,
        card_id: None,
    });
    assert!(strategy::review(&v, &catalog, &swing(61)).is_some());
    assert!(strategy::review(&v, &catalog, &swing(62)).is_none());
}

#[test]
fn extra_metadata_is_dropped_without_relaxing_action_validation() {
    let decode = |raw: &str| parse(json!({"choices":[{"message":{"content":raw}}]}), &[1, 2]);
    let c =
        decode(r#"{"action_id":1,"follow_up":[2],"confidence":0.8,"notes":{"text":"private"}}"#)
            .unwrap();
    assert_eq!(c.action_id, 1);
    assert_eq!(json!(c.follow_up), json!([2]));
    assert!(c.extras.is_empty() && c.adjustment.is_some());
    for bad in [
        r#"{"action_id":1,"action_id":2,"notes":true}"#,
        r#"{"action_id":1,"actionId":2}"#,
        r#"{"action_id":1,"follow_up":"2","notes":1}"#,
        r#"{"action_id":1,"finishTurn":true}"#,
    ] {
        assert!(decode(bad).is_err());
    }
}
#[test]
fn delayed_clear_and_fatigue_follow_visible_state() {
    let (catalog, session) = game();
    let mut v = session.snapshot(PlayerId::One).observation;
    v.phase = Phase::Playing;
    v.players[0].mana = 10;
    v.players[0].max_mana = 10;
    v.players[1].board=vec![serde_json::from_value(json!({
        "handle":60,"name":"fixture","card_id":"NEW1_021","attack":0,"health":7,"max_health":7,"taunt":false,"can_attack":false
    })).unwrap()];
    v.hand[0].card_id = "EX1_284".into();
    let play = Action::PlayCard {
        card: v.hand[0].handle,
        target: None,
        position: Some(0),
        choice: None,
    };
    v.legal_actions = vec![
        game_model::LegalAction {
            action_id: 1,
            action: play.clone(),
        },
        game_model::LegalAction {
            action_id: 2,
            action: Action::EndTurn,
        },
    ];
    let hints =
        |v: &PlayerObservation| strategy::hints(v, &catalog, &Default::default(), None, &[0; 8]);
    assert!(hints(&v)["enemy_start_clear"].is_string());
    assert!(strategy::review(&v, &catalog, &play)
        .unwrap()
        .contains("清场"));
    v.players[1].board[0].silenced = true;
    assert!(hints(&v)["enemy_start_clear"].is_null());
    assert!(strategy::review(&v, &catalog, &play).is_none());
    v.players[1].deck_count = 0;
    v.players[1].fatigue = 3;
    v.players[1].health = 4;
    assert!(strategy::review(&v, &catalog, &Action::EndTurn).is_none());
    v.players[1].armor = 1;
    assert!(strategy::review(&v, &catalog, &Action::EndTurn).is_some());
}

#[test]
fn compatible_follow_up_forms_preserve_validation_and_order() {
    let decode = |tail: Value| {
        parse(
            json!({"choices":[{"message":{"content":json!({"action_id":1,"follow_up":tail}).to_string()}}]}),
            &[1, 2, 3],
        )
    };
    for tail in [
        json!(2),
        json!({"action_id":"2"}),
        json!({"id":2}),
        json!("[2]"),
    ] {
        assert_eq!(json!(decode(tail).unwrap().follow_up), json!([2]));
    }
    assert_eq!(
        json!(decode(json!(r#"[{"id":"3"},2]"#)).unwrap().follow_up),
        json!([3, 2])
    );
    for tail in [
        json!("2,3"),
        json!("攻击 2"),
        json!("[2,4]"),
        json!(4),
        json!({"id":2,"target":3}),
        json!({"type":"Concede"}),
        json!({"id":2,"action_id":3}),
        json!(r#"[{"id":2,"id":3}]"#),
        json!(vec![2; 25]),
    ] {
        assert!(decode(tail).is_err());
    }
}

#[test]
fn burn_estimate_only_counts_affordable_visible_spells() {
    use game_model::{LegalAction, Target};
    let (catalog, session) = game();
    let mut v = session.snapshot(PlayerId::One).observation;
    v.phase = Phase::Playing;
    v.players[0].mana = 10;
    v.legal_actions = v
        .hand
        .iter_mut()
        .zip([("EX1_012", 2), ("CS2_029", 4), ("CS2_024", 2)])
        .enumerate()
        .map(|(i, (c, (id, cost)))| {
            c.card_id = id.into();
            c.cost = cost;
            LegalAction {
                action_id: i as u32 + 1,
                action: Action::PlayCard {
                    card: c.handle,
                    target: (i != 0).then_some(Target::Hero(PlayerId::Two)),
                    position: None,
                    choice: None,
                },
            }
        })
        .collect();
    let estimate = |v: &PlayerObservation| {
        strategy::hints(v, &catalog, &Default::default(), None, &[0; 8])["burn_estimate"].clone()
    };
    let facts = estimate(&v);
    assert_eq!(facts["damage"], 9);
    assert_eq!(facts["mana"], 6);
    assert_eq!(facts["with_one_source"][0]["damage"], 11);
    assert_eq!(facts["with_one_source"][0]["mana"], 8);
    v.players[0].mana = 6;
    assert_eq!(estimate(&v)["with_one_source"], json!([]));
    v.players[0].spell_damage = 1;
    assert_eq!(estimate(&v)["damage"], 11);
    assert!(strategy::review(&v, &catalog, &Action::EndTurn)
        .unwrap()
        .contains("法强"));
    v.players[1].immune = true;
    assert!(strategy::review(&v, &catalog, &Action::EndTurn).is_none());
    v.players[1].immune = false;
    v.players[0].mana = 5;
    assert!(estimate(&v).is_null());
    v.players[0].mana = 10;
    v.legal_actions.clear();
    assert!(estimate(&v).is_null());
}

#[test]
fn deepseek_read_timeout_tracks_resolved_effort_only() {
    let mut m = setup(Mode::Duel, "https://api.deepseek.com/v1".into()).two;
    m.model = "deepseek-v4-flash".into();
    for (level, ms) in [
        (Effort::Default, 180000),
        (Effort::Off, 60000),
        (Effort::Low, 120000),
        (Effort::High, 180000),
        (Effort::Max, 300000),
    ] {
        m.effort = level;
        assert_eq!(m.response_timeout_ms(), ms);
    }
    m.base = "https://example.org/v1".into();
    assert_eq!(m.response_timeout_ms(), 60000);
}

#[test]
fn switching_off_during_a_request_releases_only_the_model_clock_hold() {
    for paused in [true, false] {
        let (_, mut session) = game();
        session.set_model_wait(true);
        session.set_paused(paused);
        let mut c = Controller {
            session: Some(session),
            ai: Match::new(Some(setup(Mode::Duel, "https://example.org".into()))),
            cancel: None,
        };
        unblock(&mut c, true).unwrap();
        let s = c.session.unwrap();
        assert!(!s.model_waiting());
        assert_eq!(s.timer().paused, paused);
    }
}

#[test]
fn progress_exposes_only_current_request_metadata() {
    let mut pending = InFlight {
        revision: "current".into(),
        started: std::time::Instant::now() - std::time::Duration::from_secs(8),
        progress: Arc::new(model_api::Progress::default()),
        review: true,
        retry: false,
    };
    assert!(pending.visible("stale").is_none());
    let row = serde_json::to_value(pending.visible("current")).unwrap();
    assert_eq!(row["stage"], "preparing");
    assert!(row["elapsed_ms"].as_u64().unwrap() >= 8000);
    assert_eq!(row.as_object().unwrap().len(), 5);
    pending.retry = true;
    assert!(pending.visible("current").unwrap().retry);
}
