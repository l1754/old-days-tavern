//! Legal Game::new -> public Action -> serialized FullReplay evidence; no state injection.
use super::*;
fn replay_deck(class: Class) -> Vec<CardId> {
    let mut cards: Vec<CardId> = [
        "CS2_182", "CS2_120", "EX1_049", "EX1_564", "CS2_172", "CS2_171", "CS2_173", "CS2_200",
        "CS2_179", "CS2_189", "EX1_015", "EX1_096", "EX1_008", "CS2_121",
    ]
    .into_iter()
    .flat_map(|id| [CardId::from(id), CardId::from(id)])
    .collect();
    let spell = CardId::from(if class == Class::Shaman {
        "CS2_053"
    } else {
        "EX1_294"
    });
    cards.extend([spell.clone(), spell]);
    cards
}
fn record(g: &mut Game, log: &mut FullReplay, p: PlayerId, a: Action) {
    assert!(g.legal_actions(p).iter().any(|l| l.action == a));
    log.apply_and_record(g, p, a).unwrap();
}
fn in_hand(g: &Game, p: PlayerId, card: &str) -> Option<EntityId> {
    g.p(p).hand.iter().find(|c| c.card.0 == card).map(|c| c.id)
}
fn record_card(
    g: &mut Game,
    log: &mut FullReplay,
    p: PlayerId,
    id: EntityId,
    target: Option<EntityId>,
) -> bool {
    let handle = g.handle(p, id);
    let t = target.map(|id| Target::Minion(g.handle(p, id)));
    let a = g.legal_actions(p).into_iter().find_map(|l| match l.action {
        Action::PlayCard { card, target, .. } if card == handle && target == t => Some(l.action),
        _ => None,
    });
    if let Some(a) = a {
        record(g, log, p, a);
        true
    } else {
        false
    }
}
fn replay_check(g: &Game, log: &FullReplay, label: &str) {
    let text = serde_json::to_string(log).unwrap();
    let wire: FullReplay = serde_json::from_str(&text).unwrap();
    assert_eq!(&wire, log);
    let restored = wire
        .replay(g.content.clone())
        .expect("public legal prefix replay");
    assert_eq!(
        g.full_information_digest(),
        restored.full_information_digest()
    );
    for p in PlayerId::ALL {
        assert_eq!(g.observe(p), restored.observe(p));
        assert_eq!(g.legal_actions(p), restored.legal_actions(p));
    }
    both_roundtrip(g);
    println!(
        "SHAMAN_INSTANCE_PUBLIC_REPLAY label={label} seed={} actions={} digest={} wire_bytes={}",
        log.config.seed,
        log.steps.len(),
        g.full_information_digest(),
        text.len()
    );
}
fn public_copy_prefix(faceless: bool) {
    let content = Arc::new(game_content::classic_classes_v47().unwrap());
    for seed in 0..128 {
        let classes = [Class::Shaman, Class::Mage];
        let config = GameConfig {
            seed,
            classes,
            decks: classes.map(replay_deck),
        };
        let mut g = Game::new(content.clone(), config.clone()).unwrap();
        let mut log = FullReplay::new(&g, config).unwrap();
        for p in PlayerId::ALL {
            record(&mut g, &mut log, p, Action::Mulligan { cards: vec![] });
        }
        let mut target = None;
        let mut source = None;
        let mut mirror = None;
        for _ in 0..128 {
            if g.outcome().is_some() {
                break;
            }
            let p = g.active_player();
            if faceless {
                if p == ONE {
                    if target.is_none() {
                        if let Some(id) = in_hand(&g, ONE, "CS2_182") {
                            if record_card(&mut g, &mut log, ONE, id, None) {
                                target = Some(id);
                                continue;
                            }
                        }
                    }
                    if let Some(t) = target {
                        if source.is_none()
                            && g.p(ONE).mana >= 5
                            && in_hand(&g, ONE, "EX1_049").is_some()
                            && g.p(ONE).deck.last().is_some_and(|c| c.card.0 == "EX1_564")
                        {
                            if let Some(far) = in_hand(&g, ONE, "CS2_053") {
                                if record_card(&mut g, &mut log, ONE, far, None) {
                                    let id = g.p(ONE).hand.last().unwrap().id;
                                    assert_eq!(g.p(ONE).hand.last().unwrap().cost_reduction, 3);
                                    assert!(record_card(&mut g, &mut log, ONE, id, Some(t)));
                                    let m =
                                        g.p(ONE).board.iter().find(|m| m.card.id == id).unwrap();
                                    assert_eq!(m.card.cost_reduction, 3);
                                    source = Some(id);
                                    continue;
                                }
                            }
                        }
                    }
                    if let Some(s) = source {
                        if let Some(brew) = in_hand(&g, ONE, "EX1_049") {
                            if record_card(&mut g, &mut log, ONE, brew, Some(s)) {
                                let card = g.p(ONE).hand.iter().find(|c| c.id == s).unwrap();
                                assert_eq!(card.cost_reduction, 3);
                                assert_eq!(g.instance_cost(ONE, card), 1);
                                replay_check(&g, &log, "faceless-own-discount");
                                return;
                            }
                        }
                    }
                }
            } else {
                if p == TWO && source.is_none() && g.p(TWO).secrets.is_empty() {
                    if let Some(secret) = in_hand(&g, TWO, "EX1_294") {
                        if record_card(&mut g, &mut log, TWO, secret, None) {
                            continue;
                        }
                    }
                }
                if p == ONE
                    && source.is_none()
                    && !g.p(TWO).secrets.is_empty()
                    && in_hand(&g, TWO, "EX1_049").is_some()
                    && g.p(ONE).mana >= 4
                    && g.p(ONE).deck.last().is_some_and(|c| c.card.0 == "CS2_182")
                {
                    if let Some(far) = in_hand(&g, ONE, "CS2_053") {
                        if record_card(&mut g, &mut log, ONE, far, None) {
                            let id = g.p(ONE).hand.last().unwrap().id;
                            assert_eq!(g.p(ONE).hand.last().unwrap().cost_reduction, 3);
                            assert!(record_card(&mut g, &mut log, ONE, id, None));
                            source = Some(id);
                            let m = &g.p(TWO).board[0];
                            assert_ne!(m.card.id, id);
                            assert_eq!(m.card.cost_reduction, 0);
                            mirror = Some(m.card.id);
                            continue;
                        }
                    }
                }
                if p == TWO {
                    if let Some(copy) = mirror {
                        if let Some(brew) = in_hand(&g, TWO, "EX1_049") {
                            if record_card(&mut g, &mut log, TWO, brew, Some(copy)) {
                                let card = g.p(TWO).hand.iter().find(|c| c.id == copy).unwrap();
                                assert_eq!(card.cost_reduction, 0);
                                assert_eq!(g.instance_cost(TWO, card), 4);
                                replay_check(&g, &log, "mirror-new-instance");
                                return;
                            }
                        }
                    }
                }
            }
            record(&mut g, &mut log, p, Action::EndTurn);
        }
    }
    panic!("no legal copy prefix found within seeds0..128 and128 public actions each");
}
#[test]
fn shaman_instance_public_mirror_prefix_wire_replay_digest_and_both_observations() {
    public_copy_prefix(false);
}
#[test]
fn shaman_instance_public_faceless_prefix_wire_replay_digest_and_both_observations() {
    public_copy_prefix(true);
}
