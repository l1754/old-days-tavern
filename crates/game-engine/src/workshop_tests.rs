use super::shaman_tests::{attack, body, end, give, play, prepared_with, roundtrip, stats};
use super::*;
const A: PlayerId = PlayerId::One;
const B: PlayerId = PlayerId::Two;

fn setup() -> Game {
    prepared_with(
        Arc::new(game_content::gvg_classes_v1().unwrap()),
        [Class::Hunter; 2],
        7234,
    )
}

#[test]
fn workshop_boom_bots_flank_the_played_body_and_respect_board_limit() {
    for (before, position, legacy) in [
        (0, 0, false),
        (2, 0, false),
        (2, 1, false),
        (2, 2, false),
        (5, 2, false),
        (6, 2, false),
        (2, 1, true),
    ] {
        let mut g = if legacy {
            let catalog = game_content::legacy_gvg_catalog().unwrap();
            assert_eq!(
                catalog.identity().content_digest,
                "sha256:3366af8408bed3ace9a7efe02bbff2f72b8bffe16fb778eb80e9636cd1d8539c"
            );
            prepared_with(Arc::new(catalog), [Class::Hunter; 2], 7234)
        } else {
            setup()
        };
        for _ in 0..before {
            body(&mut g, A, "CS2_231");
        }
        let id = give(&mut g, A, "GVG_110");
        g.refresh_handles();
        let card = g.handle(A, id);
        super::tests::apply(
            &mut g,
            A,
            Action::PlayCard {
                card,
                target: None,
                position: Some(position as u8),
                choice: None,
            },
        );
        let mut expected = vec!["CS2_231"; before];
        expected.insert(position, "GVG_110");
        if before < 6 {
            expected.insert(position + usize::from(legacy), "GVG_110t");
        }
        if before < 5 {
            expected.insert(position + 2, "GVG_110t");
        }
        assert_eq!(
            g.p(A)
                .board
                .iter()
                .map(|m| m.card.card.0.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert!(g.p(B).board.is_empty());
    }
}

#[test]
fn workshop_druid_branches_resolve_independently() {
    for branch in [
        "GVG_030a", "GVG_030b", "GVG_032a", "GVG_032b", "GVG_041a", "GVG_041b",
    ] {
        let mut g = setup();
        let tank = body(&mut g, A, "GVG_044");
        for owner in [A, B] {
            g.pm(owner).max_mana = 7;
            g.pm(owner).mana = 7;
        }
        let id = give(&mut g, A, &branch[..7]);
        let action = g
            .legal_actions(A)
            .into_iter()
            .map(|l| l.action)
            .find(|action| matches!(action,Action::PlayCard{choice:Some(c),..} if c.0==branch))
            .unwrap_or_else(|| panic!("missing choice {branch}"));
        g.apply_for_both(
            A,
            ActionRequest {
                expected_revision: g.revision(),
                action,
            },
        )
        .unwrap();
        match branch {
            "GVG_030a" => assert_eq!(stats(&g, id), (3, 2)),
            "GVG_030b" => assert_eq!(stats(&g, id), (2, 3)),
            "GVG_032a" => assert_eq!((g.p(A).max_mana, g.p(B).max_mana), (8, 8)),
            "GVG_032b" => assert_eq!((g.p(A).hand.len(), g.p(B).hand.len()), (1, 1)),
            "GVG_041a" => {
                assert_eq!(stats(&g, tank), (8, 9));
                assert!(g.p(A).board[0].granted_taunt);
            }
            "GVG_041b" => assert_eq!(
                g.p(A)
                    .board
                    .iter()
                    .filter(|m| m.card.card.0 == "CS2_231")
                    .count(),
                5
            ),
            _ => unreachable!(),
        }
    }
}
#[test]
fn workshop_inventory_and_actions() {
    let mut base = setup();
    body(&mut base, A, "GVG_006");
    body(&mut base, B, "CS2_171");
    body(&mut base, B, "GVG_006");
    give(&mut base, B, "CS2_182");
    let mut count = 0;
    for d in base
        .content
        .cards()
        .values()
        .filter(|d| d.collectible && d.id.0.starts_with("GVG_") || d.id.0.starts_with("PART_"))
    {
        let mut g = base.clone();
        let id = give(&mut g, A, &d.id.0);
        g.pm(A).hand.last_mut().unwrap().cost_reduction = d.cost;
        let handle = g.handle(A, id);
        let action = g
            .legal_actions(A)
            .into_iter()
            .map(|a| a.action)
            .find(|a| matches!(a,Action::PlayCard{card,..} if *card==handle))
            .unwrap_or_else(|| panic!("no play for {:?}", d.id));
        let req = ActionRequest {
            action,
            expected_revision: g.revision(),
        };
        let mut copy = g.clone();
        g.apply_for_both(A, req.clone()).unwrap();
        copy.apply_for_both(A, req).unwrap();
        for p in PlayerId::ALL {
            assert_eq!(g.observe(p), copy.observe(p), "{:?}", d.id);
        }
        count += 1;
    }
    assert_eq!(count, 130);
}
#[test]
fn workshop_mine_draw_and_mech_discount() {
    let mut g = setup();
    let c = g.manufactured("GVG_056t".into());
    g.pm(A).deck.push(c);
    g.draw(A, &mut vec![]);
    assert_eq!(g.p(A).health, 20);
    assert_eq!(g.p(A).hand.len(), 1);
    let mech = body(&mut g, A, "GVG_006");
    give(&mut g, A, "GVG_006");
    assert_eq!(g.instance_cost(A, &g.p(A).hand[1]), 1);
    play(&mut g, "EX1_332", Some(InternalTarget::Minion(mech)));
    assert_eq!(g.instance_cost(A, &g.p(A).hand[1]), 2);
    assert_eq!(stats(&g, mech), (2, 3));
}

#[test]
fn workshop_spares_private_and_bolvar_tracks_only_friendly_deaths() {
    let mut g = setup();
    give(&mut g, A, "GVG_063");
    let junk = body(&mut g, A, "GVG_106");
    let before = stats(&g, junk);
    let gnome = body(&mut g, A, "GVG_082");
    let enemy = body(&mut g, B, "GVG_044");
    g.checkpoint_with_destroyed(&mut vec![], &[gnome, enemy]);
    g.refresh_handles();
    assert_eq!(stats(&g, junk), (before.0 + 2, before.1 + 2));
    assert_eq!(g.observe(A).hand_attack_bonuses[0].1, 1);
    assert!(g.observe(B).hand_attack_bonuses.is_empty());
    assert!(g.p(A).hand[1].card.0.starts_with("PART_"));
    assert!(!serde_json::to_string(&g.observe(B))
        .unwrap()
        .contains("PART_"));
    roundtrip(&g);
}
#[test]
fn workshop_shrink_expires_and_silence_clears_it() {
    for silence in [true, false] {
        let mut g = setup();
        let target = body(&mut g, B, "GVG_044");
        play(&mut g, "GVG_011", Some(InternalTarget::Minion(target)));
        assert_eq!(stats(&g, target), (1, 4));
        roundtrip(&g);
        if silence {
            play(&mut g, "EX1_332", Some(InternalTarget::Minion(target)));
        } else {
            end(&mut g);
        }
        assert_eq!(stats(&g, target), (3, 4));
        assert!(g.observe(A).temporary_reductions.is_empty());
    }
}
#[test]
fn workshop_assemble_four_attacks() {
    let mut g = setup();
    for card in ["GVG_111", "GVG_044", "GVG_044"] {
        body(&mut g, A, card);
    }
    end(&mut g);
    end(&mut g);
    assert_eq!(g.p(A).board.len(), 1);
    let bot = &g.p(A).board[0].card;
    assert_eq!(bot.card.0, "GVG_111t");
    let id = bot.id;
    for _ in 0..4 {
        attack(&mut g, Some(id), InternalTarget::Hero(B));
    }
    assert_eq!(g.p(B).health, 14);
    assert!(!g.ready(A, &g.p(A).board[0]));
    roundtrip(&g);
}
#[test]
fn workshop_sniper_and_spellstopper() {
    let mut g = setup();
    body(&mut g, A, "GVG_087");
    let protected = body(&mut g, B, "GVG_044");
    let blocker = body(&mut g, B, "GVG_122");
    let choices = g.effect_target_choices(g.power(A), A);
    assert!(choices.contains(&Some(Target::Hero(B))));
    assert!(!choices.contains(&Some(Target::Minion(g.handle(A, protected)))));
    assert!(!choices.contains(&Some(Target::Hero(A))));
    let action = Action::UseHeroPower {
        target: Some(Target::Minion(g.handle(A, blocker))),
    };
    let before = stats(&g, blocker);
    g.apply_for_both(
        A,
        ActionRequest {
            expected_revision: g.revision(),
            action,
        },
    )
    .unwrap();
    assert_eq!(stats(&g, blocker).1, before.1 - 2);
}
#[test]
fn workshop_reaper_and_malganis() {
    let mut g = setup();
    let attacker = body(&mut g, A, "GVG_113");
    let shield = body(&mut g, B, "GVG_021");
    let demon = body(&mut g, B, "GVG_045t");
    assert_eq!(stats(&g, demon), (3, 3));
    assert!(!g.damage(InternalTarget::Hero(B), 4, None, &mut vec![]));
    play(&mut g, "EX1_332", Some(InternalTarget::Minion(shield)));
    assert_eq!(stats(&g, demon), (1, 1));
    assert!(g.damage(InternalTarget::Hero(B), 4, None, &mut vec![]));
    let last = body(&mut g, B, "GVG_044");
    attack(&mut g, Some(attacker), InternalTarget::Minion(demon));
    assert!(g.locate(last).is_none());
    assert_eq!(stats(&g, shield).1, 1);
}

#[test]
fn workshop_public_weapon_keeps_attack_count_after_breaking() {
    let mut g = setup();
    let mut w = g.manufactured("EX1_567".into());
    g.equip_weapon(A, w, &mut vec![]);
    g.pm(A).weapon.as_mut().unwrap().durability = 2;
    attack(&mut g, None, InternalTarget::Hero(B));
    attack(&mut g, None, InternalTarget::Hero(B));
    assert!(g.p(A).weapon.is_none());
    assert_eq!(g.p(A).hero_attacks, 2);
    roundtrip(&g);
    w = g.manufactured("GVG_024".into());
    g.equip_weapon(A, w, &mut vec![]);
    body(&mut g, A, "GVG_044");
    roundtrip(&g);
}

#[test]
fn workshop_empty_targets_restrict_spells_but_allow_battlecries() {
    let mut g = setup();
    for card in ["GVG_001", "GVG_050", "GVG_047"] {
        let d = g.def(&card.into());
        assert!(g.effect_target_choices(d, A).is_empty(), "{card}");
    }
    play(&mut g, "GVG_099", None);
    assert_eq!(g.p(A).board.len(), 1);
}

#[test]
fn workshop_feign_death_and_mech_summons() {
    let mut g = setup();
    let shield = body(&mut g, A, "GVG_062");
    let gnome = play(&mut g, "GVG_082", None);
    assert!(g.p(A).board[g.locate(shield).unwrap().1].divine_shield);
    play(&mut g, "GVG_026", None);
    assert!(g.locate(gnome).is_some());
    assert_eq!(g.p(A).hand.len(), 1);
    assert!(g.p(A).hand[0].card.0.starts_with("PART_"));
    g.checkpoint_with_destroyed(&mut vec![], &[gnome]);
    assert_eq!(g.p(A).hand.len(), 2);
    g.refresh_handles();
    roundtrip(&g);
}

#[test]
fn workshop_armor_and_damage_triggers_are_independent() {
    let mut g = setup();
    let siege = body(&mut g, A, "GVG_086");
    let watcher = body(&mut g, A, "GVG_100");
    let hydra = body(&mut g, A, "GVG_049");
    play(&mut g, "GVG_053", None);
    assert_eq!(stats(&g, siege), (6, 5));
    assert_eq!(g.p(A).armor, 5);
    g.damage(InternalTarget::Hero(A), 6, None, &mut vec![]);
    assert_eq!(stats(&g, watcher), (6, 6));
    for n in [12, 24] {
        g.damage(InternalTarget::Minion(hydra), 1, None, &mut vec![]);
        assert_eq!(stats(&g, hydra).0, n);
    }
    assert_eq!(g.card_cost_with_increase(A, g.def(&"GVG_052".into()), 0), 3);
    end(&mut g);
    g.damage(InternalTarget::Hero(A), 1, None, &mut vec![]);
    assert_eq!(stats(&g, watcher), (6, 6));
}

#[test]
fn workshop_paladin_recruits_and_weapon() {
    let mut g = setup();
    let other = body(&mut g, A, "GVG_044");
    play(&mut g, "GVG_061", None);
    assert_eq!(g.p(A).weapon.as_ref().unwrap().card.card.0, "CS2_091");
    play(&mut g, "GVG_060", None);
    let recruits: Vec<_> = g
        .p(A)
        .board
        .iter()
        .filter(|m| m.card.card.0 == "CS2_101t")
        .collect();
    assert_eq!(recruits.len(), 3);
    for m in recruits {
        assert_eq!(stats(&g, m.card.id), (3, 3));
    }
    assert_eq!(stats(&g, other), (3, 4));
}

#[test]
fn workshop_turn_boundaries() {
    let mut g = setup();
    let micro = body(&mut g, A, "GVG_103");
    body(&mut g, A, "GVG_039");
    body(&mut g, A, "GVG_027");
    let anima = body(&mut g, B, "GVG_077");
    g.pm(A).health = 22;
    end(&mut g);
    assert_eq!(g.p(A).health, 26);
    assert!(g.locate(anima).is_none());
    assert_eq!(stats(&g, micro), (4, 4));
    end(&mut g);
    assert_eq!(stats(&g, micro), (5, 4));
}

#[test]
fn workshop_trade_troggs_and_milling() {
    let mut g = setup();
    body(&mut g, B, "GVG_028");
    body(&mut g, B, "GVG_016");
    let trogg = body(&mut g, B, "GVG_067");
    body(&mut g, B, "GVG_118");
    play(&mut g, "GVG_015", Some(InternalTarget::Hero(B)));
    assert_eq!(g.p(B).health, 27);
    assert_eq!(stats(&g, trogg), (3, 3));
    assert_eq!(g.p(B).board.last().unwrap().card.card.0, "GVG_068");
    assert_eq!(g.p(A).hand[0].card.0, "GVG_028t");
    assert_eq!(g.p(B).hand[0].card.0, "GVG_015");
    assert!(g.p(B).deck.is_empty());
    assert_eq!(g.p(B).fatigue, 0);
}

#[test]
fn workshop_draw_explosion_and_full_hand() {
    for full in [false, true] {
        let mut g = setup();
        let c = g.manufactured("GVG_007".into());
        g.pm(A).deck.push(c);
        if full {
            for _ in 0..10 {
                give(&mut g, A, "CS2_182");
            }
        }
        g.draw(A, &mut vec![]);
        let expected = if full { 30 } else { 28 };
        assert_eq!((g.p(A).health, g.p(B).health), (expected, expected));
        assert_eq!(g.p(A).hand.len(), if full { 10 } else { 1 });
    }
}

#[test]
fn workshop_public_weapons_reconstruct_after_blingtron_and_greenskin() {
    let mut g = prepared_with(
        Arc::new(game_content::gvg_classes_v1().unwrap()),
        [Class::Mage; 2],
        7234,
    );
    play(&mut g, "GVG_119", None);
    assert!([A, B]
        .iter()
        .any(|&p| g.def(&g.p(p).weapon.as_ref().unwrap().card.card).class != Class::Mage));
    roundtrip(&g);
    play(&mut g, "NEW1_024", None);
    assert_eq!(g.p(A).weapon.as_ref().unwrap().upgrades, 1);
    roundtrip(&g);
}

#[test]
fn workshop_portal_weapons_and_bounced_treants_reconstruct() {
    let mut g = prepared_with(
        Arc::new(game_content::gvg_classes_v1().unwrap()),
        [Class::Mage; 2],
        7234,
    );
    let tree = body(&mut g, A, "FP1_019t");
    play(&mut g, "EX1_049", Some(InternalTarget::Minion(tree)));
    assert!(g.p(A).hand.iter().any(|c| c.card.0 == "FP1_019t"));
    roundtrip(&g);
    play(&mut g, "EX1_398", None);
    assert_eq!(g.p(A).weapon.as_ref().unwrap().card.card.0, "EX1_398t");
    roundtrip(&g);
}
