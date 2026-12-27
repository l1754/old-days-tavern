use super::*;

fn setup(seed: u64) -> (Game, GameConfig) {
    let config = GameConfig {
        seed,
        classes: [Class::Mage, Class::Warrior],
        decks: [
            game_content::fixed_deck(Class::Mage).unwrap(),
            game_content::fixed_deck(Class::Warrior).unwrap(),
        ],
    };
    (
        Game::new(
            Arc::new(game_content::classic_slice().unwrap()),
            config.clone(),
        )
        .unwrap(),
        config,
    )
}
#[test]
fn expanded_cards_play_draw_battlecry_fatigue_and_zero_attack_taunt() {
    for catalog in game_content::available_catalogs().unwrap() {
        let content = Arc::new(catalog);
        // Every registered collectible definition can be constructed and played under its class.
        for def in content.cards().values().filter(|c| c.collectible) {
            let class = if def.class == Class::Neutral {
                Class::Mage
            } else {
                def.class
            };
            let mut deck =
                game_content::fixed_deck_for(&content.identity().release_id, class).unwrap();
            if !deck.contains(&def.id) {
                deck[0] = def.id.clone();
            }
            // v108 adds friendly-only and Demon-only spell targets. Keep a
            // legal existing instance available without replacing the tested card.
            let friendly_target = def.effects.iter().find_map(|effect| match effect {
                EffectOp::SacrificialPact { .. } => Some("CS2_065"),
                EffectOp::PowerOverwhelming { .. }
                | EffectOp::Shadowflame
                | EffectOp::GrantStealth
                | EffectOp::ReturnFriendlyDiscount { .. } => Some("CS2_120"),
                _ => None,
            });
            if let Some(target) = friendly_target {
                if !deck.iter().any(|id| id.0 == target) {
                    let slot = deck.iter().position(|id| id != &def.id).unwrap();
                    deck[slot] = target.into();
                }
            }
            let mut opponent_deck = game_content::fixed_deck(Class::Warrior).unwrap();
            let high_attack_target = if rules_profile(&content.identity().ruleset_id)
                .is_some_and(|(level, _)| level >= 116)
                && def.kind == CardKind::Spell
            {
                def.effects
                    .iter()
                    .find_map(|effect| {
                        if let EffectOp::DestroyMinionWithAttackAtLeast { attack } = effect {
                            Some(*attack)
                        } else {
                            None
                        }
                    })
                    .map(|minimum| {
                        let target = content
                            .cards()
                            .values()
                            .find(|c| {
                                c.collectible
                                    && c.kind == CardKind::Minion
                                    && (c.class == Class::Neutral || c.class == Class::Warrior)
                                    && c.attack >= minimum
                                    && !c.keywords.contains(&Keyword::Elusive)
                                    && !c.keywords.contains(&Keyword::Stealth)
                            })
                            .unwrap()
                            .id
                            .clone();
                        if !opponent_deck.contains(&target) {
                            let slot = opponent_deck
                                .iter()
                                .position(|id| id.0 != "CS2_120")
                                .unwrap();
                            opponent_deck[slot] = target.clone();
                        }
                        target
                    })
            } else {
                None
            };
            let mut g = Game::new(
                content.clone(),
                GameConfig {
                    seed: 9,
                    classes: [class, Class::Warrior],
                    decks: [deck, opponent_deck],
                },
            )
            .unwrap();
            begin(&mut g);
            set_active(&mut g, PlayerId::One);
            let needs_dagger = def.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::WeaponBurst | EffectOp::BuffWeapon { durability: 0, .. }
                )
            });
            if needs_dagger {
                apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
                assert_eq!(
                    g.p(PlayerId::One).weapon.as_ref().unwrap().card.card.0,
                    "CS2_082"
                );
            }
            if def.cost_reduction == Some(CostReduction::HeroDamage) {
                g.pm(PlayerId::One).health = 10;
            }
            if def
                .effects
                .iter()
                .any(|e| matches!(e, EffectOp::GainAttackAndCharge { .. }))
            {
                let id = g
                    .p(PlayerId::One)
                    .deck
                    .iter()
                    .chain(g.p(PlayerId::One).hand.iter())
                    .find(|c| {
                        g.def(&c.card).kind == CardKind::Minion
                            && !g.def(&c.card).keywords.contains(&Keyword::Elusive)
                            // A spell-cast summoner would add an entity the
                            // charge helper never accounts for.
                            && g.def(&c.card).spell_cast_summon_card.is_none()
                    })
                    .unwrap()
                    .card
                    .0
                    .clone();
                minion(&mut g, PlayerId::One, &id);
            }
            if let Some(target) = friendly_target {
                minion(&mut g, PlayerId::One, target);
            }
            // A minion-only target (Polymorph) needs a body on the board first;
            // heroes alone do not satisfy it.
            if def.needs_target() && Game::target_choices(def, &g.targets(PlayerId::One)).is_empty()
            {
                minion(&mut g, PlayerId::Two, "CS2_120");
            }
            if def.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::DestroyRandomEnemyMinionAny
                        | EffectOp::Workshop {
                            ability: Workshop::Sabotage | Workshop::BouncingBlade
                        }
                        | EffectOp::DamageRandomEnemyMinions { .. }
                        | EffectOp::DestroyAllMinionsExceptRandomOne
                )
            }) {
                minion(&mut g, PlayerId::Two, "CS2_231");
                minion(&mut g, PlayerId::Two, "CS2_231");
            }
            if let Some(target) = &high_attack_target {
                minion(&mut g, PlayerId::Two, &target.0);
            }
            let card = hand(&mut g, PlayerId::One, &def.id.0);
            if def.effects.contains(&EffectOp::DestroyDamagedEnemyMinion)
                || def
                    .effects
                    .iter()
                    .any(|e| matches!(e, EffectOp::BuffDamagedMinion { .. }))
            {
                g.pm(PlayerId::Two).board[0].damage = 1;
            }
            // A Choose One parent has no effects of its own, so the generic
            // path below cannot build an action for it: the branch supplies
            // both the effects and the targeting.
            let choice = def.choices.first().cloned();
            if choice.is_some() {
                minion(&mut g, PlayerId::Two, "CS2_120");
            }
            let target = match &choice {
                Some(branch) => g.effect_target_choices_for_branch(branch, PlayerId::One)[0],
                None => g.effect_target_choices(def, PlayerId::One)[0],
            };
            let position = (def.kind == CardKind::Minion).then_some(0);
            let before = g.p(PlayerId::One).hand.len();
            let deck_count = g.p(PlayerId::One).deck.len();
            let priest_copy = g.priest_rules()
                && def.effects.iter().any(|e| {
                    matches!(
                        e,
                        EffectOp::CopyRandomEnemyHandCard
                            | EffectOp::CopyEnemyDeckCards { .. }
                            | EffectOp::SummonCopyEnemyDeckMinion { .. }
                    )
                });
            let copy_enemy_hand = if priest_copy {
                g.p(PlayerId::Two).hand.clone()
            } else {
                Vec::new()
            };
            let copy_enemy_deck = if priest_copy {
                g.p(PlayerId::Two).deck.clone()
            } else {
                Vec::new()
            };
            let was_capped = g.p(PlayerId::One).max_mana == 10;
            let copy_hand_room = 10usize.saturating_sub(before.saturating_sub(1));
            let copy_board_room = 7usize.saturating_sub(g.p(PlayerId::One).board.len());
            let result = apply(
                &mut g,
                PlayerId::One,
                Action::PlayCard {
                    card,
                    target,
                    position,
                    choice: choice.as_ref().map(|branch| branch.id.clone()),
                },
            );
            if ["EX1_015", "CS2_147"].contains(&def.id.0.as_str()) {
                assert_eq!(g.p(PlayerId::One).hand.len(), before);
                assert_eq!(g.p(PlayerId::One).deck.len(), deck_count - 1);
                let played = result
                    .events
                    .iter()
                    .position(|e| matches!(e, PlayerEvent::Played { .. }))
                    .unwrap();
                let drawn = result
                    .events
                    .iter()
                    .position(|e| matches!(e, PlayerEvent::Drawn { card: Some(_), .. }))
                    .unwrap();
                assert!(played < drawn);
            }
            if def.id.0 == "EX1_405" {
                g.state.turn += 1;
                let view = g.observe(PlayerId::One);
                let shield = view.players[0].board.last().unwrap();
                assert_eq!(shield.attack, 0);
                assert!(shield.taunt);
                assert!(!shield.can_attack);
                let shield_handle = shield.handle;
                minion(&mut g, PlayerId::Two, "CS2_124");
                set_active(&mut g, PlayerId::Two);
                let attacks: Vec<_> = g
                    .legal_actions(PlayerId::Two)
                    .into_iter()
                    .filter_map(|a| {
                        if let Action::Attack { defender, .. } = a.action {
                            Some(defender)
                        } else {
                            None
                        }
                    })
                    .collect();
                let own_handle = g.handle(PlayerId::Two, g.p(PlayerId::One).board[0].card.id);
                assert!(!attacks.is_empty());
                assert!(attacks.iter().all(|t| *t == Target::Minion(own_handle)));
                assert!(!view.legal_actions.iter().any(|a|matches!(a.action,Action::Attack{attacker:Target::Minion(h),..}if h==shield_handle)));
            }
            // Count explicit generation, rather than weakening conservation checks.
            let generated: usize = choice
                .as_ref()
                .map_or(def.effects.as_slice(), |branch| branch.effects.as_slice())
                .iter()
                .map(|effect| match effect {
                    EffectOp::GainManaCrystal => usize::from(
                        was_capped
                            && copy_hand_room > 0
                            && content.card(&"CS2_013t".into()).is_some(),
                    ),
                    EffectOp::Workshop {
                        ability: Workshop::Portal | Workshop::SparePart | Workshop::Mine,
                    } => 1,
                    EffectOp::Workshop {
                        ability: Workshop::Neptulon,
                    } => 4,
                    EffectOp::Workshop {
                        ability: Workshop::Blingtron,
                    } => 2,
                    EffectOp::Workshop {
                        ability: Workshop::Implosion,
                    } => {
                        let imps = g
                            .p(PlayerId::One)
                            .board
                            .iter()
                            .filter(|m| m.card.card.0 == "GVG_045t")
                            .count();
                        assert!((2..=4).contains(&imps));
                        imps
                    }
                    EffectOp::EquipWeapon { .. } | EffectOp::Reincarnate => 1,
                    EffectOp::UpgradeWeapon { .. } => usize::from(
                        g.p(PlayerId::One)
                            .weapon
                            .as_ref()
                            .is_some_and(|w| w.card.card.0 == "EX1_409t"),
                    ),
                    EffectOp::SummonToken { count, .. }
                    | EffectOp::SummonExpiringToken { count, .. }
                    | EffectOp::SummonTokenForOpponent { count, .. } => usize::from(*count),
                    EffectOp::FillBoardWithToken { .. } => 6,
                    EffectOp::SummonRandomInvention { cards } => usize::from(
                        g.p(PlayerId::One)
                            .board
                            .iter()
                            .any(|m| cards.contains(&m.card.card)),
                    ),
                    EffectOp::SummonRandomCompanion { cards } => g
                        .p(PlayerId::One)
                        .board
                        .iter()
                        .filter(|minion| cards.contains(&minion.card.card))
                        .count(),
                    EffectOp::SummonHoundsForEnemyMinions { card: token } => g
                        .p(PlayerId::One)
                        .board
                        .iter()
                        .filter(|minion| minion.card.card == *token)
                        .count(),
                    EffectOp::GiveOpponentCards { count, .. } => usize::from(*count),
                    EffectOp::GiveBothPlayersRandomPowerChord { .. } => 2,
                    EffectOp::CopyRandomEnemyHandCard => {
                        usize::from(!copy_enemy_hand.is_empty()).min(copy_hand_room)
                    }
                    EffectOp::CopyEnemyDeckCards { count } => usize::from(*count)
                        .min(copy_enemy_deck.len())
                        .min(copy_hand_room),
                    EffectOp::SummonCopyEnemyDeckMinion { .. } => usize::from(copy_board_room > 0),
                    _ => 0,
                })
                .sum();
            if priest_copy {
                assert_eq!(
                    g.p(PlayerId::Two).hand,
                    copy_enemy_hand,
                    "copy must not remove source hand"
                );
                assert_eq!(
                    g.p(PlayerId::Two).deck,
                    copy_enemy_deck,
                    "copy must not remove source deck"
                );
                let creations = result
                    .events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            PlayerEvent::Created {
                                player: PlayerId::One,
                                ..
                            } | PlayerEvent::Summoned {
                                owner: PlayerId::One,
                                ..
                            }
                        )
                    })
                    .count();
                assert_eq!(
                    creations,
                    generated,
                    "creation credit uses pre-play source/space: {} {:?}",
                    content.identity().release_id,
                    def.id
                );
            }
            if g.priest_rules() {
                eprintln!(
                    "expanded release={} card={:?} effects={:?} generated={} events={:?}",
                    content.identity().release_id,
                    def.id,
                    def.effects,
                    generated,
                    result.events
                );
            }
            // Count the hero-power dagger even when Blade Flurry consumed it.
            assert_invariants_with_generated(&g, generated + usize::from(needs_dagger));
        }
    }
    let content = Arc::new(game_content::classic_expanded().unwrap());
    let config = GameConfig {
        seed: 7,
        classes: [Class::Mage, Class::Warrior],
        decks: [
            game_content::fixed_deck_for(&content.identity().release_id, Class::Mage).unwrap(),
            game_content::fixed_deck(Class::Warrior).unwrap(),
        ],
    };
    let mut g = Game::new(content, config).unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    let card = hand(&mut g, PlayerId::One, "EX1_015");
    let remaining = std::mem::take(&mut g.pm(PlayerId::One).deck);
    g.pm(PlayerId::One).graveyard.extend(remaining);
    g.pm(PlayerId::One).health = 1;
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.outcome(), Some(Outcome::Winner(PlayerId::Two)));
    assert_eq!(g.p(PlayerId::One).fatigue, 1);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_015");
    assert_invariants(&g);
}
#[test]
fn second_expansion_battlecries_apply_armor_healing_caps_and_deaths() {
    let content = Arc::new(game_content::classic_expanded_v2().unwrap());
    let release = &content.identity().release_id;
    let mut deck = game_content::fixed_deck_for(release, Class::Mage).unwrap();
    deck[0] = "CS2_141".into();
    let config = GameConfig {
        seed: 101,
        classes: [Class::Mage, Class::Warrior],
        decks: [
            deck,
            game_content::fixed_deck_for(release, Class::Warrior).unwrap(),
        ],
    };
    let mut g = Game::new(content, config).unwrap();
    begin(&mut g);
    let me = PlayerId::One;
    let enemy = PlayerId::Two;
    set_active(&mut g, me);
    g.pm(enemy).armor = 1;
    let stormpike = hand(&mut g, me, "CS2_150");
    apply(
        &mut g,
        me,
        Action::PlayCard {
            card: stormpike,
            target: Some(Target::Hero(enemy)),
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!((g.p(enemy).health, g.p(enemy).armor), (29, 0));

    set_active(&mut g, me);
    g.pm(me).health = 28;
    g.pm(me).armor = 7;
    let priestess = hand(&mut g, me, "EX1_583");
    let actions: Vec<_> = g
        .legal_actions(me)
        .into_iter()
        .filter(|a| matches!(a.action,Action::PlayCard { card, .. } if card == priestess))
        .collect();
    assert!(actions
        .iter()
        .all(|a| matches!(a.action, Action::PlayCard { target: None, .. })));
    let transition = apply(
        &mut g,
        me,
        Action::PlayCard {
            card: priestess,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!((g.p(me).health, g.p(me).armor), (30, 7));
    assert!(transition.events.contains(&PlayerEvent::Healed {
        target: Target::Hero(me),
        amount: 2,
        target_card: None,
        target_owner: Some(me),
        source: Some(LogSource::Card {
            owner: me,
            card: "EX1_583".into()
        }),
        life_before: Some(28),
        life_after: Some(30)
    }));

    set_active(&mut g, me);
    let yeti = minion(&mut g, me, "CS2_182");
    g.pm(me).board.last_mut().unwrap().damage = 4;
    let target = Target::Minion(g.handle(me, yeti));
    let healer = hand(&mut g, me, "CS2_117");
    apply(
        &mut g,
        me,
        Action::PlayCard {
            card: healer,
            target: Some(target),
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(
        g.p(me)
            .board
            .iter()
            .find(|m| m.card.id == yeti)
            .unwrap()
            .damage,
        1
    );

    set_active(&mut g, me);
    let bluegill = minion(&mut g, enemy, "CS2_173");
    let target = Target::Minion(g.handle(me, bluegill));
    let rifleman = hand(&mut g, me, "CS2_141");
    let transition = apply(
        &mut g,
        me,
        Action::PlayCard {
            card: rifleman,
            target: Some(target),
            position: Some(0),
            choice: None,
        },
    );
    assert!(g.p(enemy).board.is_empty());
    let damage = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    let death = transition
        .events
        .iter()
        .position(|e| matches!(e,PlayerEvent::Died { card, .. } if card.0 == "CS2_173"))
        .unwrap();
    assert!(damage < death);
    assert_invariants(&g);
}
#[test]
fn batch_damage_hits_whole_scope_before_deaths_and_never_heroes() {
    let content = Arc::new(game_content::classic_batch().unwrap());
    for actor in PlayerId::ALL {
        let config = GameConfig {
            seed: 4944,
            classes: [Class::Warrior; 2],
            decks: std::array::from_fn(|_| {
                game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior)
                    .unwrap()
            }),
        };
        let mut g = Game::new(content.clone(), config).unwrap();
        begin(&mut g);
        set_active(&mut g, actor);
        minion(&mut g, actor, "CS2_173");
        minion(&mut g, actor, "CS2_182");
        minion(&mut g, actor.other(), "CS2_173");
        minion(&mut g, actor.other(), "CS2_179");
        let card = hand(&mut g, actor, "EX1_400");
        let before = g.state.clone();
        let bad = Action::PlayCard {
            card,
            target: Some(Target::Hero(actor)),
            position: None,
            choice: None,
        };
        assert_eq!(
            g.apply(
                actor,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: bad
                }
            ),
            Err(RuleError::InvalidAction)
        );
        assert_eq!(g.state, before);
        let result = apply(
            &mut g,
            actor,
            Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        );
        let damage: Vec<_> = result
            .events
            .iter()
            .enumerate()
            .filter_map(|(i, e)| matches!(e, PlayerEvent::Damaged { .. }).then_some(i))
            .collect();
        let deaths: Vec<_> = result
            .events
            .iter()
            .enumerate()
            .filter_map(|(i, e)| matches!(e, PlayerEvent::Died { .. }).then_some(i))
            .collect();
        assert_eq!(damage.len(), 4);
        assert_eq!(deaths.len(), 2);
        assert!(damage.last().unwrap() < deaths.first().unwrap());
        let owners: Vec<_> = result
            .events
            .iter()
            .filter_map(|e| match e {
                PlayerEvent::Died { owner, .. } => Some(*owner),
                _ => None,
            })
            .collect();
        assert_eq!(owners, vec![actor, actor.other()]);
        assert_eq!(g.p(actor).board.len(), 1);
        assert_eq!(g.p(actor.other()).board.len(), 1);
        assert_eq!(g.p(actor).board[0].damage, 1);
        assert_eq!(g.p(actor.other()).board[0].damage, 1);
        assert_eq!((g.p(actor).health, g.p(actor.other()).health), (30, 30));
        assert_eq!(g.p(actor).mana, 9);
        assert_invariants(&g);
    }
    // Enemy-only damage ignores taunt, preserves the friendly board and can be played empty.
    let config = GameConfig {
        seed: 22,
        classes: [Class::Mage, Class::Warrior],
        decks: [
            game_content::fixed_deck_for(&content.identity().release_id, Class::Mage).unwrap(),
            game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior).unwrap(),
        ],
    };
    let mut g = Game::new(content, config).unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    let card = hand(&mut g, PlayerId::One, "CS2_025");
    let result = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    assert_eq!(g.p(PlayerId::One).mana, 8);
    set_active(&mut g, PlayerId::One);
    minion(&mut g, PlayerId::One, "CS2_182");
    minion(&mut g, PlayerId::Two, "CS2_179");
    minion(&mut g, PlayerId::Two, "CS2_173");
    let card = hand(&mut g, PlayerId::One, "CS2_032");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 4);
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert_eq!(g.p(PlayerId::Two).health, 30);
    assert_invariants(&g);
}

#[test]
fn ruleset_bound_semantics_preserve_old_replays_and_reject_mislabeled_batches() {
    for catalog in game_content::available_catalogs().unwrap() {
        let content = Arc::new(catalog);
        let config = GameConfig {
            seed: 1,
            classes: [Class::Mage, Class::Warrior],
            decks: [
                game_content::fixed_deck_for(&content.identity().release_id, Class::Mage).unwrap(),
                game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior)
                    .unwrap(),
            ],
        };
        let mut g = Game::new(content.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&g, config.clone()).unwrap();
        let expected = match content.identity().ruleset_id.as_str() {
            FREEZE_RULESET => FREEZE_SEMANTICS_VERSION,
            SILENCE_RULESET => SILENCE_SEMANTICS_VERSION,
            WINDFURY_RULESET => WINDFURY_SEMANTICS_VERSION,
            STEALTH_RULESET => STEALTH_SEMANTICS_VERSION,
            SPELL_DAMAGE_RULESET => SPELL_DAMAGE_SEMANTICS_VERSION,
            RANDOM_DESTROY_RULESET => RANDOM_DESTROY_SEMANTICS_VERSION,
            TGT_RULESET => TGT_SEMANTICS_VERSION,
            GVG_RULESET => GVG_SEMANTICS_VERSION,
            GVG_SHREDDER_RULESET => GVG_SHREDDER_SEMANTICS_VERSION,
            "classic-slice-rules-v68" => "engine-slice-v68",
            "classic-slice-rules-v69" => "engine-slice-v69",
            "classic-slice-rules-v70" => "engine-slice-v70",
            "classic-slice-rules-v71" => "engine-slice-v71",
            "classic-slice-rules-v72" => "engine-slice-v72",
            "classic-slice-rules-v73" => "engine-slice-v73",
            "classic-slice-rules-v74" => "engine-slice-v74",
            "classic-slice-rules-v75" => "engine-slice-v75",
            "classic-slice-rules-v76" => "engine-slice-v76",
            "classic-slice-rules-v77" => "engine-slice-v77",
            "classic-slice-rules-v78" => "engine-slice-v78",
            "classic-slice-rules-v79" => "engine-slice-v79",
            "classic-slice-rules-v80" => "engine-slice-v80",
            "classic-slice-rules-v81" => "engine-slice-v81",
            "classic-slice-rules-v82" => "engine-slice-v82",
            "classic-slice-rules-v83" => "engine-slice-v83",
            "classic-slice-rules-v84" => "engine-slice-v84",
            "classic-slice-rules-v85" => "engine-slice-v85",
            "classic-slice-rules-v86" => "engine-slice-v86",
            "classic-slice-rules-v88" => "engine-slice-v88",
            "classic-slice-rules-v89" => "engine-slice-v89",
            "classic-slice-rules-v90" => "engine-slice-v90",
            "classic-slice-rules-v91" => "engine-slice-v91",
            "classic-slice-rules-v92" => "engine-slice-v92",
            "classic-slice-rules-v93" => "engine-slice-v93",
            "classic-slice-rules-v94" => "engine-slice-v94",
            "classic-slice-rules-v95" => "engine-slice-v95",
            "classic-slice-rules-v96" => "engine-slice-v96",
            "classic-slice-rules-v97" => "engine-slice-v97",
            "classic-slice-rules-v98" => "engine-slice-v98",
            "classic-slice-rules-v99" => "engine-slice-v99",
            "classic-slice-rules-v100" => "engine-slice-v100",
            "classic-slice-rules-v101" => "engine-slice-v101",
            "classic-slice-rules-v102" => "engine-slice-v102",
            "classic-slice-rules-v105" => "engine-slice-v105",
            "classic-slice-rules-v107" => "engine-slice-v107",
            "classic-slice-rules-v108" => "engine-slice-v108",
            "classic-slice-rules-v109" => "engine-slice-v109",
            "classic-slice-rules-v110" => "engine-slice-v110",
            "classic-slice-rules-v111" => "engine-slice-v111",
            "classic-slice-rules-v106" => "engine-slice-v106",
            "classic-slice-rules-v104" => "engine-slice-v104",
            "classic-slice-rules-v103" => "engine-slice-v103",
            "classic-slice-rules-v87" => "engine-slice-v87",
            NAXX_RULESET => NAXX_SEMANTICS_VERSION,
            "naxx-6284-rules-v1" => "engine-naxx-6284-v1",
            "naxx-6284-rules-v2" => "engine-naxx-6284-v2",
            "naxx-6284-rules-v3" => "engine-naxx-6284-v3",
            "gvg-7234-rules-v1" => "engine-gvg-7234-v1",
            "gvg-7234-rules-v2" => "engine-gvg-7234-v2",
            "gvg-7234-rules-v3" => "engine-gvg-7234-v3",
            BRM_RULESET => BRM_SEMANTICS_VERSION,
            TGT_EXPANDED_RULESET => TGT_EXPANDED_SEMANTICS_VERSION,
            BATTLECRY_RULESET => BATTLECRY_SEMANTICS_VERSION,
            TGT_BATTLECRY_RULESET => TGT_BATTLECRY_SEMANTICS_VERSION,
            POISONOUS_RULESET => POISONOUS_SEMANTICS_VERSION,
            TGT_POISONOUS_RULESET => TGT_POISONOUS_SEMANTICS_VERSION,
            LEGENDARY_RULESET => LEGENDARY_SEMANTICS_VERSION,
            TGT_LEGENDARY_RULESET => TGT_LEGENDARY_SEMANTICS_VERSION,
            WEAPON_BREAK_RULESET => WEAPON_BREAK_SEMANTICS_VERSION,
            TGT_WEAPON_BREAK_RULESET => TGT_WEAPON_BREAK_SEMANTICS_VERSION,
            WEAPON_DRAW_RULESET => WEAPON_DRAW_SEMANTICS_VERSION,
            TGT_WEAPON_DRAW_RULESET => TGT_WEAPON_DRAW_SEMANTICS_VERSION,
            DEATHRATTLE_RULESET => DEATHRATTLE_SEMANTICS_VERSION,
            TGT_DEATHRATTLE_RULESET => TGT_DEATHRATTLE_SEMANTICS_VERSION,
            SUMMON_RULESET => SUMMON_SEMANTICS_VERSION,
            TGT_SUMMON_RULESET => TGT_SUMMON_SEMANTICS_VERSION,
            TGT_AOE_RULESET => TGT_AOE_SEMANTICS_VERSION,
            TGT_WEAPON_DEATHRATTLE_RULESET => TGT_WEAPON_DEATHRATTLE_SEMANTICS_VERSION,
            POLYMORPH_RULESET => POLYMORPH_SEMANTICS_VERSION,
            TGT_POLYMORPH_RULESET => TGT_POLYMORPH_SEMANTICS_VERSION,
            TGT_RANDOM_SUMMON_RULESET => TGT_RANDOM_SUMMON_SEMANTICS_VERSION,
            TGT_RANDOM_SUMMON2_RULESET => TGT_RANDOM_SUMMON2_SEMANTICS_VERSION,
            TGT_DRAWBACK_RULESET => TGT_DRAWBACK_SEMANTICS_VERSION,
            CONTROL_RULESET => CONTROL_SEMANTICS_VERSION,
            TGT_CONTROL_RULESET => TGT_CONTROL_SEMANTICS_VERSION,
            TGT_PAIR_RULESET => TGT_PAIR_SEMANTICS_VERSION,
            TGT_RESURRECT_RULESET => TGT_RESURRECT_SEMANTICS_VERSION,
            EQUIP_RULESET => EQUIP_SEMANTICS_VERSION,
            TGT_EQUIP_RULESET => TGT_EQUIP_SEMANTICS_VERSION,
            "classic-slice-rules-v20" => "engine-slice-v20",
            "tgt-slice-rules-v20" => "engine-tgt-slice-v20",
            "classic-slice-rules-v21" => "engine-slice-v21",
            "tgt-slice-rules-v21" => "engine-tgt-slice-v21",
            "classic-slice-rules-v60" => "engine-slice-v60",
            "tgt-slice-rules-v60" => "engine-tgt-slice-v60",
            "classic-slice-rules-v61" => "engine-slice-v61",
            "tgt-slice-rules-v61" => "engine-tgt-slice-v61",
            "classic-slice-rules-v62" => "engine-slice-v62",
            "tgt-slice-rules-v62" => "engine-tgt-slice-v62",
            "classic-slice-rules-v63" => "engine-slice-v63",
            "tgt-slice-rules-v63" => "engine-tgt-slice-v63",
            "classic-slice-rules-v65" => "engine-slice-v65",
            "tgt-slice-rules-v65" => "engine-tgt-slice-v65",
            "classic-slice-rules-v66" => "engine-slice-v66",
            "tgt-slice-rules-v66" => "engine-tgt-slice-v66",
            "classic-slice-rules-v67" => "engine-slice-v67",
            "tgt-slice-rules-v67" => "engine-tgt-slice-v67",
            "classic-slice-rules-v64" => "engine-slice-v64",
            "tgt-slice-rules-v64" => "engine-tgt-slice-v64",
            "classic-slice-rules-v59" => "engine-slice-v59",
            "tgt-slice-rules-v59" => "engine-tgt-slice-v59",
            "classic-slice-rules-v58" => "engine-slice-v58",
            "tgt-slice-rules-v58" => "engine-tgt-slice-v58",
            "classic-slice-rules-v57" => "engine-slice-v57",
            "tgt-slice-rules-v57" => "engine-tgt-slice-v57",
            "classic-slice-rules-v56" => "engine-slice-v56",
            "tgt-slice-rules-v56" => "engine-tgt-slice-v56",
            "classic-slice-rules-v55" => "engine-slice-v55",
            "tgt-slice-rules-v55" => "engine-tgt-slice-v55",
            "classic-slice-rules-v54" => "engine-slice-v54",
            "tgt-slice-rules-v54" => "engine-tgt-slice-v54",
            "classic-slice-rules-v53" => "engine-slice-v53",
            "tgt-slice-rules-v53" => "engine-tgt-slice-v53",
            "classic-slice-rules-v52" => "engine-slice-v52",
            "tgt-slice-rules-v52" => "engine-tgt-slice-v52",
            "classic-slice-rules-v51" => "engine-slice-v51",
            "tgt-slice-rules-v51" => "engine-tgt-slice-v51",
            "classic-slice-rules-v50" => "engine-slice-v50",
            "tgt-slice-rules-v50" => "engine-tgt-slice-v50",
            "classic-slice-rules-v49" => "engine-slice-v49",
            "tgt-slice-rules-v49" => "engine-tgt-slice-v49",
            "classic-slice-rules-v48" => "engine-slice-v48",
            "tgt-slice-rules-v48" => "engine-tgt-slice-v48",
            "classic-slice-rules-v47" => "engine-slice-v47",
            "tgt-slice-rules-v47" => "engine-tgt-slice-v47",
            "classic-slice-rules-v46" => "engine-slice-v46",
            "tgt-slice-rules-v46" => "engine-tgt-slice-v46",
            "classic-slice-rules-v45" => "engine-slice-v45",
            "tgt-slice-rules-v45" => "engine-tgt-slice-v45",
            "classic-slice-rules-v44" => "engine-slice-v44",
            "tgt-slice-rules-v44" => "engine-tgt-slice-v44",
            "classic-slice-rules-v43" => "engine-slice-v43",
            "tgt-slice-rules-v43" => "engine-tgt-slice-v43",
            "classic-slice-rules-v42" => "engine-slice-v42",
            "tgt-slice-rules-v42" => "engine-tgt-slice-v42",
            "classic-slice-rules-v41" => "engine-slice-v41",
            "tgt-slice-rules-v41" => "engine-tgt-slice-v41",
            "classic-slice-rules-v40" => "engine-slice-v40",
            "tgt-slice-rules-v40" => "engine-tgt-slice-v40",
            "classic-slice-rules-v39" => "engine-slice-v39",
            "tgt-slice-rules-v39" => "engine-tgt-slice-v39",
            "classic-slice-rules-v38" => "engine-slice-v38",
            "tgt-slice-rules-v38" => "engine-tgt-slice-v38",
            "classic-slice-rules-v37" => "engine-slice-v37",
            "tgt-slice-rules-v37" => "engine-tgt-slice-v37",
            "classic-slice-rules-v36" => "engine-slice-v36",
            "tgt-slice-rules-v36" => "engine-tgt-slice-v36",
            "classic-slice-rules-v35" => "engine-slice-v35",
            "tgt-slice-rules-v35" => "engine-tgt-slice-v35",
            "classic-slice-rules-v34" => "engine-slice-v34",
            "tgt-slice-rules-v34" => "engine-tgt-slice-v34",
            "classic-slice-rules-v33" => "engine-slice-v33",
            "tgt-slice-rules-v33" => "engine-tgt-slice-v33",
            "classic-slice-rules-v32" => "engine-slice-v32",
            "tgt-slice-rules-v32" => "engine-tgt-slice-v32",
            "classic-slice-rules-v31" => "engine-slice-v31",
            "tgt-slice-rules-v31" => "engine-tgt-slice-v31",
            "classic-slice-rules-v30" => "engine-slice-v30",
            "tgt-slice-rules-v30" => "engine-tgt-slice-v30",
            "classic-slice-rules-v29" => "engine-slice-v29",
            "tgt-slice-rules-v29" => "engine-tgt-slice-v29",
            "classic-slice-rules-v28" => "engine-slice-v28",
            "tgt-slice-rules-v28" => "engine-tgt-slice-v28",
            "classic-slice-rules-v27" => "engine-slice-v27",
            "tgt-slice-rules-v27" => "engine-tgt-slice-v27",
            "classic-slice-rules-v26" => "engine-slice-v26",
            "tgt-slice-rules-v26" => "engine-tgt-slice-v26",
            "classic-slice-rules-v25" => "engine-slice-v25",
            "tgt-slice-rules-v25" => "engine-tgt-slice-v25",
            "classic-slice-rules-v24" => "engine-slice-v24",
            "tgt-slice-rules-v24" => "engine-tgt-slice-v24",
            "classic-slice-rules-v23" => "engine-slice-v23",
            "tgt-slice-rules-v23" => "engine-tgt-slice-v23",
            "classic-slice-rules-v22" => "engine-slice-v22",
            "tgt-slice-rules-v22" => "engine-tgt-slice-v22",
            SHIELD_RULESET => SHIELD_SEMANTICS_VERSION,
            BATCH_RULESET => BATCH_SEMANTICS_VERSION,
            _ => SEMANTICS_VERSION,
        };
        assert_eq!(replay.semantics_version, expected);
        let is_batch = expected != SEMANTICS_VERSION;
        for actor in PlayerId::ALL {
            replay
                .apply_and_record(&mut g, actor, Action::Mulligan { cards: vec![] })
                .unwrap();
        }
        let actor = g.active_player();
        replay
            .apply_and_record(&mut g, actor, Action::EndTurn)
            .unwrap();
        assert_eq!(
            replay
                .replay(content.clone())
                .unwrap()
                .full_information_digest(),
            g.full_information_digest()
        );
        replay.semantics_version = if is_batch {
            SEMANTICS_VERSION
        } else {
            BATCH_SEMANTICS_VERSION
        }
        .into();
        assert!(replay.replay(content.clone()).is_err());
        if is_batch {
            let mut manifest = content.manifest().clone();
            manifest.ruleset_id = RULESET.into();
            match ContentCatalog::checked_parts(
                manifest,
                content.cards().clone(),
                "sha256:mislabeled".into(),
            ) {
                Ok(mislabeled) => assert!(matches!(
                    Game::new(Arc::new(mislabeled), config),
                    Err(RuleError::UnsupportedRules)
                )),
                // A card set that only newer semantics can resolve is refused by
                // the model the moment it is mislabeled with an older ruleset,
                // which is a stricter gate than the engine check below it.
                Err(error)
                    if rules_profile(&content.identity().ruleset_id)
                        .is_some_and(|(level, _)| level >= 116) =>
                {
                    let expected_error = if content.card(&"CS2_013t".into()).is_some() {
                        "invalid excess mana definition"
                    } else if content.manifest().battlecry_ids.is_empty() {
                        "Priest metadata requires its exact v107 card"
                    } else {
                        "unexpected battlecry archive"
                    };
                    assert_eq!(error, expected_error);
                    eprintln!(
                        "exact new-profile legacy rejection: {}: {error}",
                        content.identity().release_id
                    );
                }
                Err(error) => assert!(
                    matches!(
                        error.as_str(),
                        "invalid Choose One branch metadata"
                            | "v98 Hunter operation requires its archived card"
                            | "invalid v99 Beast trigger or aura"
                    ),
                    "unexpected legacy ruleset rejection: {error}"
                ),
            }
        }
    }
}

fn shield_setup() -> Game {
    let content = Arc::new(game_content::classic_shield().unwrap());
    let config = GameConfig {
        seed: 3,
        classes: [Class::Mage, Class::Warrior],
        decks: [
            game_content::fixed_deck_for(&content.identity().release_id, Class::Mage).unwrap(),
            game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior).unwrap(),
        ],
    };
    let mut g = Game::new(content, config).unwrap();
    begin(&mut g);
    g
}
#[test]
fn divine_shield_absorbs_one_positive_damage_but_not_following_hits() {
    let mut g = shield_setup();
    let me = PlayerId::One;
    let enemy = PlayerId::Two;
    set_active(&mut g, me);
    let target = minion(&mut g, enemy, "EX1_008");
    let handle = g.handle(me, target);
    let before = g.state.clone();
    let mut events = vec![];
    g.damage(InternalTarget::Minion(target), 0, None, &mut events);
    assert!(events.is_empty());
    assert_eq!(g.state, before);
    let transition = apply(
        &mut g,
        me,
        Action::UseHeroPower {
            target: Some(Target::Minion(handle)),
        },
    );
    assert!(transition.events.contains(&PlayerEvent::ShieldLost {
        target: Target::Minion(handle),
        target_card: Some("EX1_008".into()),
        amount: Some(1)
    }));
    assert!(!transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    assert!(!g.p(enemy).board[0].divine_shield);
    assert_eq!(g.p(enemy).board[0].damage, 0);
    let card = hand(&mut g, me, "CS2_025");
    apply(
        &mut g,
        me,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(g.locate(target).is_none());
    set_active(&mut g, me);
    let target = minion(&mut g, enemy, "EX1_032");
    let handle = g.handle(me, target);
    let card = hand(&mut g, me, "CS2_029");
    apply(
        &mut g,
        me,
        Action::PlayCard {
            card,
            target: Some(Target::Minion(handle)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(enemy).board[0].damage, 0);
    assert!(!g.p(enemy).board[0].divine_shield);
    assert!(g.observe(me).players[1].board[0].taunt);
    assert_invariants(&g);
}
#[test]
fn divine_shield_combat_and_mixed_batch_keep_damage_and_death_order() {
    let mut g = shield_setup();
    let me = PlayerId::One;
    let enemy = PlayerId::Two;
    set_active(&mut g, me);
    let a = minion(&mut g, me, "EX1_008");
    let d = minion(&mut g, enemy, "EX1_008");
    let attacker = Target::Minion(g.handle(me, a));
    let defender = Target::Minion(g.handle(me, d));
    let transition = apply(&mut g, me, Action::Attack { attacker, defender });
    assert_eq!(
        transition
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::ShieldLost { .. }))
            .count(),
        2
    );
    for p in PlayerId::ALL {
        assert!(!g.p(p).board[0].divine_shield);
        assert_eq!(g.p(p).board[0].damage, 0);
    }
    g.pm(me).board[0].attacks = 0;
    apply(&mut g, me, Action::Attack { attacker, defender });
    assert!(g.p(me).board.is_empty() && g.p(enemy).board.is_empty());
    assert_invariants(&g);

    let mut g = shield_setup();
    set_active(&mut g, enemy);
    minion(&mut g, me, "EX1_008");
    minion(&mut g, enemy, "EX1_008");
    minion(&mut g, enemy, "CS2_173");
    let card = hand(&mut g, enemy, "EX1_400");
    let transition = apply(
        &mut g,
        enemy,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(enemy).board.len(), 1);
    assert_eq!(g.p(me).board.len(), 1);
    let shield_events: Vec<_> = transition
        .events
        .iter()
        .enumerate()
        .filter_map(|(i, e)| matches!(e, PlayerEvent::ShieldLost { .. }).then_some(i))
        .collect();
    let death = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert_eq!(shield_events.len(), 2);
    assert!(shield_events.into_iter().all(|i| i < death));
    assert_invariants(&g);
}
#[test]
fn weapon_attack_breaks_shield_but_still_takes_retaliation_and_durability() {
    let mut g = shield_setup();
    let actor = PlayerId::Two;
    set_active(&mut g, actor);
    let target = minion(&mut g, PlayerId::One, "EX1_008");
    let card = hand(&mut g, actor, "CS2_106");
    apply(
        &mut g,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    let defender = Target::Minion(g.handle(actor, target));
    apply(
        &mut g,
        actor,
        Action::Attack {
            attacker: Target::Hero(actor),
            defender,
        },
    );
    assert_eq!(g.p(actor).health, 29);
    assert_eq!(g.p(actor).weapon.as_ref().unwrap().durability, 1);
    assert!(!g.p(PlayerId::One).board[0].divine_shield);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert_invariants(&g);
}
pub(super) fn apply(g: &mut Game, p: PlayerId, action: Action) -> Transition {
    g.apply(
        p,
        ActionRequest {
            expected_revision: g.revision(),
            action,
        },
    )
    .unwrap()
}
pub(super) fn begin(g: &mut Game) {
    for p in PlayerId::ALL {
        apply(g, p, Action::Mulligan { cards: vec![] });
    }
}
pub(super) fn set_active(g: &mut Game, p: PlayerId) {
    g.state.phase = Phase::Playing;
    g.state.active = p;
    g.state.turn = 10;
    g.pm(p).mana = 10;
    g.pm(p).max_mana = 10;
}
// Internal fixture helpers move existing instances, preserving one-zone-per-instance.
fn take_card(g: &mut Game, p: PlayerId, id: &str) -> CardInstance {
    if let Some(i) = g.p(p).deck.iter().position(|c| c.card.0 == id) {
        g.pm(p).deck.remove(i)
    } else {
        let i = g.p(p).hand.iter().position(|c| c.card.0 == id).unwrap();
        g.pm(p).hand.remove(i)
    }
}
pub(super) fn hand(g: &mut Game, p: PlayerId, id: &str) -> EntityHandle {
    let c = take_card(g, p, id);
    let entity = c.id;
    g.pm(p).hand.push(c);
    g.refresh_handles();
    g.handle(p, entity)
}
pub(super) fn minion(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    let c = take_card(g, p, id);
    let entity = c.id;
    let shield = g.def(&c.card).keywords.contains(&Keyword::DivineShield);
    let stealth = g.def(&c.card).keywords.contains(&Keyword::Stealth);
    g.pm(p).board.push(Minion {
        temporary_control: Vec::new(),
        granted_divine_shield: false,
        wisdom_casters: Vec::new(),
        original_owner: None,
        corruption_casters: Vec::new(),
        nightmare_casters: Vec::new(),
        granted_windfury: false,
        copy_at_end: false,
        ancestral_spirits: 0,
        forest_deathrattles: 0,
        expires_this_turn: false,
        card: c,
        damage: 0,
        attack_bonus: 0,
        attack_reduction: 0,
        health_reduction: 0,
        temporary_attack_bonus: 0,
        immune_this_turn: false,
        set_max_health: None,
        aura_attack_bonus: 0,
        spell_damage_bonus: 0,
        aura_health_bonus: 0,
        health_bonus: 0,
        minimum_health_one: false,
        granted_charge: false,
        granted_taunt: false,
        control_changed_this_turn: false,
        attacks: 0,
        summoned_turn: 0,
        play_order: 0,
        divine_shield: shield,
        frozen: false,
        silenced: false,
        stealth,
        concealed_until: None,
    });
    g.refresh_handles();
    entity
}
pub(super) fn assert_invariants(g: &Game) {
    assert_invariants_with_generated(g, 0);
}

fn assert_invariants_with_generated(g: &Game, generated: usize) {
    let mut ids = std::collections::BTreeSet::new();
    for p in &g.state.players {
        assert!(p.board.len() <= 7 && p.hand.len() <= 10 && p.mana <= 10 && p.max_mana <= 10);
        for c in p
            .deck
            .iter()
            .chain(&p.hand)
            .chain(&p.graveyard)
            .chain(p.board.iter().map(|m| &m.card))
            .chain(p.weapon.iter().map(|w| &w.card))
            .chain(p.secrets.iter().map(|s| &s.card))
        {
            assert!(ids.insert(c.id), "entity in two zones");
        }
        assert!(p.board.iter().all(|m| m.damage < g.minion_max_health(m)));
    }
    if let Some((_, pending)) = &g.state.pending_tracking {
        for card in pending {
            assert!(
                ids.insert(card.id),
                "Tracking candidate duplicated in another zone"
            );
        }
    }
    // Initial decks + Coin + explicitly expected generated entities. Keep an
    // exact count so generation cannot hide lost or duplicate entities.
    assert_eq!(
        ids.len(),
        if g.state.players.iter().all(|p| p.mulligan_done) {
            61 + generated
        } else {
            60 + generated
        }
    );
}

#[test]
fn opening_mulligan_coin_and_first_turn() {
    let (mut g, _) = setup(1);
    let first = g.state.first;
    let second = first.other();
    assert_eq!(g.p(first).hand.len(), 3);
    assert_eq!(g.p(second).hand.len(), 4);
    let rejected = g.p(first).hand[0].clone();
    let h = g.handle(first, rejected.id);
    apply(&mut g, first, Action::Mulligan { cards: vec![h] });
    assert!(!g.p(first).hand.iter().any(|c| c.id == rejected.id));
    assert!(g.p(first).deck.iter().any(|c| c.id == rejected.id));
    assert_eq!(g.state.phase, Phase::Mulligan);
    apply(&mut g, second, Action::Mulligan { cards: vec![] });
    assert_eq!(g.p(first).hand.len(), 4);
    assert_eq!(g.p(second).hand.len(), 5);
    assert!(g.p(second).hand.iter().any(|c| c.card.0 == "GAME_005"));
    assert_eq!((g.p(first).mana, g.state.turn), (1, 1));
    assert_invariants(&g);
}

#[test]
fn coin_mana_is_available_only_during_its_owners_turn_in_public_views() {
    let (mut g, _) = setup(1);
    begin(&mut g);
    let first = g.state.first;
    let second = first.other();
    apply(&mut g, first, Action::EndTurn);
    let coin = g
        .observe(second)
        .hand
        .iter()
        .find(|c| c.card_id.0 == "GAME_005")
        .unwrap()
        .handle;
    apply(
        &mut g,
        second,
        Action::PlayCard {
            card: coin,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(
        (
            g.observe(first).players[second.index()].mana,
            g.p(second).max_mana
        ),
        (2, 1)
    );
    apply(&mut g, second, Action::EndTurn);
    let digest = g.full_information_digest();
    for viewer in PlayerId::ALL {
        let view = g.observe(viewer);
        assert_eq!(
            (
                view.players[second.index()].mana,
                view.players[second.index()].max_mana
            ),
            (0, 1)
        );
        assert_eq!(
            (
                view.players[first.index()].mana,
                view.players[first.index()].max_mana
            ),
            (2, 2)
        );
    }
    assert_eq!(g.p(second).mana, 2); // Legacy replay state is not rewritten.
    assert_eq!(g.full_information_digest(), digest);
    apply(&mut g, first, Action::EndTurn);
    assert_eq!(
        (
            g.observe(second).players[second.index()].mana,
            g.p(second).max_mana
        ),
        (2, 2)
    );
}

#[test]
fn illegal_stale_duplicate_mulligan_leave_state_and_rng_untouched() {
    let (mut g, _) = setup(2);
    let p = PlayerId::One;
    let h = g.observe(p).hand[0].handle;
    let before = g.state.clone();
    assert_eq!(
        g.apply(
            p,
            ActionRequest {
                expected_revision: "0".into(),
                action: Action::Mulligan { cards: vec![h, h] }
            }
        ),
        Err(RuleError::InvalidAction)
    );
    assert_eq!(g.state, before);
    assert_eq!(
        g.apply(
            p,
            ActionRequest {
                expected_revision: "18446744073709551615".into(),
                action: Action::Concede
            }
        ),
        Err(RuleError::StaleRevision)
    );
    assert_eq!(g.state, before);
    begin(&mut g);
    let before = g.state.clone();
    assert!(g
        .apply(
            g.state.active.other(),
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::EndTurn
            }
        )
        .is_err());
    assert_eq!(g.state, before);
}

#[test]
fn wrong_class_unknown_and_three_copies_are_not_valid_decks() {
    let (g, mut c) = setup(0);
    c.decks[0][0] = "CS2_106".into();
    assert!(matches!(
        Game::new(g.content.clone(), c.clone()),
        Err(RuleError::InvalidDeck)
    ));
    c.decks[0][0] = "missing".into();
    assert!(matches!(
        Game::new(g.content.clone(), c.clone()),
        Err(RuleError::InvalidDeck)
    ));
    c.decks[0][0] = "CS2_029".into();
    assert!(matches!(
        Game::new(g.content.clone(), c),
        Err(RuleError::InvalidDeck)
    ));
}

#[test]
fn taunt_charge_summoning_sickness_positions_and_attack_limit() {
    let (mut g, _) = setup(0);
    begin(&mut g);
    let p = PlayerId::One;
    set_active(&mut g, p);
    let taunt = minion(&mut g, p.other(), "CS1_042");
    let target = Target::Minion(g.handle(p, taunt));
    let boar = hand(&mut g, p, "CS2_171");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: boar,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    let attacker = Target::Minion(boar);
    assert!(g
        .validate_action(
            p,
            &Action::Attack {
                attacker,
                defender: Target::Hero(p.other())
            }
        )
        .is_err());
    assert!(g
        .validate_action(
            p,
            &Action::Attack {
                attacker,
                defender: target
            }
        )
        .is_ok());
    apply(
        &mut g,
        p,
        Action::Attack {
            attacker,
            defender: target,
        },
    );
    assert!(g.locate(taunt).is_some());
    assert!(g.p(p).board.is_empty());
    let yeti = hand(&mut g, p, "CS2_182");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: yeti,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert!(g
        .validate_action(
            p,
            &Action::Attack {
                attacker: Target::Minion(yeti),
                defender: target
            }
        )
        .is_err());
    apply(&mut g, p, Action::EndTurn);
    apply(&mut g, p.other(), Action::EndTurn);
    apply(
        &mut g,
        p,
        Action::Attack {
            attacker: Target::Minion(yeti),
            defender: target,
        },
    );
    assert!(g
        .validate_action(
            p,
            &Action::Attack {
                attacker: Target::Minion(yeti),
                defender: Target::Hero(p.other())
            }
        )
        .is_err());
    assert_invariants(&g);
}

#[test]
fn simultaneous_combat_deaths_and_damage_before_death_events() {
    let (mut g, _) = setup(0);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    let a = minion(&mut g, PlayerId::One, "CS2_172");
    let b = minion(&mut g, PlayerId::Two, "CS2_172");
    let ah = g.handle(PlayerId::One, a);
    let bh = g.handle(PlayerId::One, b);
    let t = apply(
        &mut g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Minion(ah),
            defender: Target::Minion(bh),
        },
    );
    assert!(g.locate(a).is_none() && g.locate(b).is_none());
    let damage: Vec<_> = t
        .events
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e, PlayerEvent::Damaged { .. }))
        .map(|(i, _)| i)
        .collect();
    let death = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert_eq!(damage.len(), 2);
    assert!(damage.into_iter().all(|i| i < death));
    assert_invariants(&g);
}

#[test]
fn heal_battlecry_armor_and_hero_powers() {
    let (mut g, _) = setup(0);
    begin(&mut g);
    let p = PlayerId::One;
    set_active(&mut g, p);
    g.pm(p).health = 29;
    let doctor = hand(&mut g, p, "EX1_011");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: doctor,
            target: Some(Target::Hero(p)),
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(p).health, 30);
    apply(
        &mut g,
        p,
        Action::UseHeroPower {
            target: Some(Target::Hero(p.other())),
        },
    );
    assert_eq!(g.p(p.other()).health, 29);
    assert!(g
        .validate_action(
            p,
            &Action::UseHeroPower {
                target: Some(Target::Hero(p.other()))
            }
        )
        .is_err());
    set_active(&mut g, p.other());
    apply(&mut g, p.other(), Action::UseHeroPower { target: None });
    assert_eq!(g.p(p.other()).armor, 2);
    set_active(&mut g, p);
    let fireball = hand(&mut g, p, "CS2_029");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: fireball,
            target: Some(Target::Hero(p.other())),
            position: None,
            choice: None,
        },
    );
    assert_eq!((g.p(p.other()).armor, g.p(p.other()).health), (0, 25));
    assert_invariants(&g);
}

#[test]
fn weapon_durability_replacement_and_no_defending_hero_retaliation() {
    let (mut g, _) = setup(0);
    begin(&mut g);
    let p = PlayerId::Two;
    set_active(&mut g, p);
    let axe = hand(&mut g, p, "CS2_106");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: axe,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(p).mana, 8);
    let enemy = minion(&mut g, p.other(), "CS2_182");
    let h = g.handle(p, enemy);
    apply(
        &mut g,
        p,
        Action::Attack {
            attacker: Target::Hero(p),
            defender: Target::Minion(h),
        },
    );
    assert_eq!(g.p(p).health, 26);
    assert_eq!(g.p(p).weapon.as_ref().unwrap().durability, 1);
    let axe2 = hand(&mut g, p, "CS2_106");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: axe2,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(g
        .validate_action(
            p,
            &Action::Attack {
                attacker: Target::Hero(p),
                defender: Target::Hero(p.other())
            }
        )
        .is_err());
    apply(&mut g, p, Action::EndTurn);
    let before = g.p(p.other()).board[0].damage;
    let a = g.handle(p.other(), enemy);
    apply(
        &mut g,
        p.other(),
        Action::Attack {
            attacker: Target::Minion(a),
            defender: Target::Hero(p),
        },
    );
    assert_eq!(g.p(p.other()).board[0].damage, before);
    apply(&mut g, p.other(), Action::EndTurn);
    apply(
        &mut g,
        p,
        Action::Attack {
            attacker: Target::Hero(p),
            defender: Target::Hero(p.other()),
        },
    );
    apply(&mut g, p, Action::EndTurn);
    apply(&mut g, p.other(), Action::EndTurn);
    apply(
        &mut g,
        p,
        Action::Attack {
            attacker: Target::Hero(p),
            defender: Target::Hero(p.other()),
        },
    );
    assert!(g.p(p).weapon.is_none());
    assert_invariants(&g);
}

#[test]
fn full_board_hand_burn_temporary_mana_and_fatigue() {
    let (mut g, _) = setup(0);
    begin(&mut g);
    let p = g.state.first.other();
    set_active(&mut g, p);
    let coin = g
        .observe(p)
        .hand
        .iter()
        .find(|c| c.card_id.0 == "GAME_005")
        .unwrap()
        .handle;
    g.pm(p).mana = 9;
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: coin,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(p).mana, 10);
    for id in [
        "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120", "CS2_125",
    ] {
        minion(&mut g, p, id);
    }
    let boar = hand(&mut g, p, "CS2_171");
    assert!(g
        .validate_action(
            p,
            &Action::PlayCard {
                card: boar,
                target: None,
                position: Some(0),
                choice: None,
            }
        )
        .is_err());
    while g.p(p).hand.len() < 10 {
        let c = g.pm(p).deck.pop().unwrap();
        g.pm(p).hand.push(c);
    }
    let mut events = vec![];
    let n = g.p(p).deck.len();
    g.draw(p, &mut events);
    assert_eq!(g.p(p).hand.len(), 10);
    assert_eq!(g.p(p).deck.len(), n - 1);
    assert!(matches!(events[0], Event::Burned(..)));
    let remaining = std::mem::take(&mut g.pm(p).deck);
    g.pm(p).graveyard.extend(remaining);
    g.pm(p).armor = 1;
    g.draw(p, &mut events);
    g.draw(p, &mut events);
    assert_eq!((g.p(p).fatigue, g.p(p).armor, g.p(p).health), (2, 0, 28));
    g.refresh_handles();
    assert_invariants(&g);
}

#[test]
fn visibility_includes_neither_opponent_cards_nor_hidden_identity_order() {
    let (mut g, _) = setup(3);
    begin(&mut g);
    let p = PlayerId::One;
    let before = g.observe(p);
    let other = p.other();
    let swap = g.p(other).deck[0].clone();
    let hand = g.p(other).hand[0].clone();
    g.pm(other).deck[0] = hand;
    g.pm(other).hand[0] = swap;
    // Also relabel every opponent hidden instance, then refresh: public handles cannot change.
    let hidden = g.pm(other);
    for card in hidden.deck.iter_mut().chain(hidden.hand.iter_mut()) {
        card.id.0 += 1000;
    }
    g.refresh_handles();
    assert_eq!(before, g.observe(p));
    let encoded = serde_json::to_string(&before).unwrap();
    // Fatigue is now an explicit public fact; hidden identities and RNG remain private.
    assert_eq!(before.players[other.index()].fatigue, g.p(other).fatigue);
    for secret in ["seed", "next_entity", "rng", "graveyard"] {
        assert!(!encoded.contains(&format!("\"{secret}\":")));
    }
    set_active(&mut g, p);
    let transition = apply(&mut g, p, Action::EndTurn);
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e,PlayerEvent::Drawn{player,card:None, ..} if *player==other)));
}

#[test]
fn concede_lethal_draw_and_finished_game() {
    let (mut g, _) = setup(0);
    begin(&mut g);
    let p = PlayerId::One;
    set_active(&mut g, p);
    g.pm(p.other()).health = 6;
    let h = hand(&mut g, p, "CS2_029");
    apply(
        &mut g,
        p,
        Action::PlayCard {
            card: h,
            target: Some(Target::Hero(p.other())),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.outcome(), Some(Outcome::Winner(p)));
    assert!(g.legal_actions(p).is_empty());
    assert_eq!(
        g.validate_action(p, &Action::EndTurn),
        Err(RuleError::Finished)
    );
    let (mut g, _) = setup(0);
    apply(&mut g, p, Action::Concede);
    assert_eq!(g.outcome(), Some(Outcome::Winner(p.other())));
    let (mut g, _) = setup(0);
    g.pm(p).health = 0;
    g.pm(p.other()).health = 0;
    g.checkpoint(&mut vec![]);
    assert_eq!(g.outcome(), Some(Outcome::Draw));
}

#[test]
fn every_enumerated_action_executes_and_preserves_invariants() {
    let (mut g, _) = setup(11);
    // Representative reachable states; exhaustive branching only one step per sampled state.
    for step in 0..120 {
        if g.outcome().is_some() {
            break;
        }
        let p = if g.phase() == Phase::Mulligan {
            PlayerId::ALL
                .into_iter()
                .find(|p| !g.p(*p).mulligan_done)
                .unwrap()
        } else {
            g.active_player()
        };
        let actions = g.legal_actions(p);
        for a in &actions {
            let mut fork = g.clone();
            apply(&mut fork, p, a.action.clone());
            assert_invariants(&fork);
        }
        let choices: Vec<_> = actions
            .into_iter()
            .filter(|a| !matches!(a.action, Action::Concede))
            .collect();
        let choice = if g.phase() == Phase::Mulligan {
            &choices[0]
        } else {
            &choices[step % choices.len()]
        };
        apply(&mut g, p, choice.action.clone());
        assert_invariants(&g);
    }
}

#[test]
fn hundred_games_deterministic_transcripts_and_compatibility_rejection() {
    for seed in 0..100 {
        let (mut g, c) = setup(seed);
        let mut log = FullReplay::new(&g, c).unwrap();
        for _ in 0..3000 {
            if g.outcome().is_some() {
                break;
            }
            let p = if g.phase() == Phase::Mulligan {
                PlayerId::ALL
                    .into_iter()
                    .find(|p| !g.p(*p).mulligan_done)
                    .unwrap()
            } else {
                g.active_player()
            };
            let a = if g.phase() == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else {
                // Deterministic observation-only baseline. Never consumes match RNG.
                let view = g.observe(p);
                view.legal_actions
                    .iter()
                    .find(|a| {
                        matches!(
                            a.action,
                            Action::Attack {
                                defender: Target::Hero(_),
                                ..
                            }
                        )
                    })
                    .or_else(|| {
                        view.legal_actions
                            .iter()
                            .find(|a| matches!(a.action, Action::Attack { .. }))
                    })
                    .or_else(|| {
                        view.legal_actions.iter().find(|a| match a.action {
                            Action::PlayCard { target, .. } => {
                                target.is_none() || target == Some(Target::Hero(p.other()))
                            }
                            _ => false,
                        })
                    })
                    .map_or(Action::EndTurn, |a| a.action.clone())
            };
            log.apply_and_record(&mut g, p, a).unwrap();
            assert_invariants(&g);
        }
        assert!(g.outcome().is_some(), "seed {seed} did not terminate");
        let restored = log.replay(g.content.clone()).unwrap();
        assert_eq!(restored.state, g.state);
        let mut corrupt = log.clone();
        corrupt.release.ruleset_id = "future".into();
        assert!(corrupt.replay(g.content.clone()).is_err());
        let mut corrupt = log.clone();
        corrupt.steps[0].digest = "bad".into();
        assert!(corrupt.replay(g.content.clone()).is_err());
    }
}

#[test]
fn golden_initial_and_opening_digests() {
    let (mut g, _) = setup(4944);
    assert_eq!(
        g.full_information_digest(),
        "sha256:3470ea99d9ce81a463d3bfdb58289ca3d4275484de7fa995d202affc73912de5"
    );
    begin(&mut g);
    assert_eq!(
        g.full_information_digest(),
        "sha256:97ce290149e87fbc99a7e4eee64385fb731ff28000c4fbd40edcf7ec5ca1a9a7"
    );
}

#[test]
fn full_replay_json_preserves_u64_seed_and_rejects_mismatched_configuration() {
    let (mut game, config) = setup(u64::MAX);
    let mut log = FullReplay::new(&game, config.clone()).unwrap();
    let json = serde_json::to_string(&log).unwrap();
    assert!(json.contains("\"seed\":\"18446744073709551615\""));
    let roundtrip: FullReplay = serde_json::from_str(&json).unwrap();
    assert_eq!(roundtrip, log);
    let mut bad = config;
    bad.seed = 0;
    assert!(FullReplay::new(&game, bad).is_err());
    log.apply_and_record(&mut game, PlayerId::One, Action::Mulligan { cards: vec![] })
        .unwrap();
    let (mut unrelated, _) = setup(1);
    assert_eq!(
        log.apply_and_record(&mut unrelated, PlayerId::Two, Action::Concede),
        Err(RuleError::InvalidReplay)
    );
}

#[test]
fn unaffordable_invalid_target_and_position_are_atomic() {
    let (mut g, _) = setup(0);
    begin(&mut g);
    let p = PlayerId::One;
    set_active(&mut g, p);
    let fire = hand(&mut g, p, "CS2_029");
    g.pm(p).mana = 3;
    let before = g.state.clone();
    for action in [
        Action::PlayCard {
            card: fire,
            target: Some(Target::Hero(p.other())),
            position: None,
            choice: None,
        },
        Action::PlayCard {
            card: fire,
            target: None,
            position: None,
            choice: None,
        },
        Action::PlayCard {
            card: fire,
            target: Some(Target::Minion(EntityHandle(u32::MAX))),
            position: None,
            choice: None,
        },
    ] {
        assert!(g
            .apply(
                p,
                ActionRequest {
                    expected_revision: g.revision(),
                    action
                }
            )
            .is_err());
        assert_eq!(g.state, before);
    }
    g.pm(p).mana = 10;
    let yeti = hand(&mut g, p, "CS2_182");
    let before = g.state.clone();
    assert!(g
        .apply(
            p,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card: yeti,
                    target: None,
                    position: Some(7),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.state, before);
}

#[test]
fn lethal_fatigue_and_turn_reset() {
    let (mut g, _) = setup(0);
    begin(&mut g);
    let p = g.active_player();
    let other = p.other();
    g.pm(p).mana = 0;
    g.pm(p).power_used = true;
    let empty = std::mem::take(&mut g.pm(other).deck);
    g.pm(other).graveyard.extend(empty);
    g.pm(other).health = 1;
    let transition = apply(&mut g, p, Action::EndTurn);
    assert_eq!(g.outcome(), Some(Outcome::Winner(p)));
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Finished { .. })));
    let (mut g, _) = setup(0);
    begin(&mut g);
    let p = g.active_player();
    g.pm(p).mana = 0;
    g.pm(p).power_used = true;
    g.pm(p).hero_attacks = 1;
    apply(&mut g, p, Action::EndTurn);
    apply(&mut g, p.other(), Action::EndTurn);
    assert_eq!(g.p(p).mana, 2);
    assert!(!g.p(p).power_used);
    assert_eq!(g.p(p).hero_attacks, 0);
}
