use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
use std::sync::Arc;

fn game_for(class: Class) -> Game {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v2", class).unwrap();
    Game::new(
        content,
        GameConfig {
            seed: 11,
            classes: [class, class],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap()
}

fn mage_game() -> Game {
    let mut g = game_for(Class::Mage);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

fn play(g: &mut Game, p: PlayerId, id: &str, target: Option<Target>) {
    play_at(g, p, id, target, None);
}

fn play_minion(g: &mut Game, p: PlayerId, id: &str) {
    play_at(g, p, id, None, Some(0));
}

fn play_at(g: &mut Game, p: PlayerId, id: &str, target: Option<Target>, position: Option<u8>) {
    set_active(g, p);
    let card = hand(g, p, id);
    apply(
        g,
        p,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    );
}

#[test]
fn nine_classes_have_legal_decks_and_working_hero_powers() {
    for class in Class::ALL {
        let content = Arc::new(game_content::classic_classes().unwrap());
        let deck = game_content::fixed_deck_for("classic-4944-classes-v2", class).unwrap();
        assert_eq!(
            inspect_deck(&content, class, &deck),
            Vec::new(),
            "{class:?} deck must be legal"
        );
        let mut g = Game::new(
            content,
            GameConfig {
                seed: 7,
                classes: [class, class],
                decks: [deck.clone(), deck],
            },
        )
        .unwrap();
        begin(&mut g);
        set_active(&mut g, PlayerId::One);
        assert_eq!(g.power(PlayerId::One).class, class);
        assert_eq!(g.power(PlayerId::One).cost, 2);
        assert!(!g.power(PlayerId::One).collectible);
    }
}

#[test]
fn basic_hero_powers_apply_their_printed_effects() {
    let cases: Vec<(Class, Option<Target>)> = vec![
        (Class::Druid, None),
        (Class::Hunter, None),
        (Class::Mage, Some(Target::Hero(PlayerId::Two))),
        (Class::Paladin, None),
        (Class::Priest, Some(Target::Hero(PlayerId::One))),
        (Class::Rogue, None),
        (Class::Shaman, None),
        (Class::Warlock, None),
        (Class::Warrior, None),
    ];
    for (class, target) in cases {
        let mut g = game_for(class);
        begin(&mut g);
        set_active(&mut g, PlayerId::One);
        let before_hand = g.p(PlayerId::One).hand.len();
        let before_health = g.p(PlayerId::One).health;
        apply(&mut g, PlayerId::One, Action::UseHeroPower { target });
        match class {
            Class::Druid => {
                assert_eq!(g.p(PlayerId::One).armor, 1);
                assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 1);
            }
            Class::Hunter => assert_eq!(g.p(PlayerId::Two).health, 28),
            Class::Mage => assert_eq!(g.p(PlayerId::Two).health, 29),
            Class::Paladin => {
                assert_eq!(g.p(PlayerId::One).board.len(), 1);
                assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "CS2_101t");
            }
            Class::Priest => {
                // Covered by priest_lesser_heal_targets_a_damaged_character.
            }
            Class::Rogue => {
                let weapon = g.p(PlayerId::One).weapon.as_ref().unwrap();
                assert_eq!(weapon.card.card.0, "CS2_082");
                assert_eq!(weapon.durability, 2);
            }
            Class::Shaman => {
                assert_eq!(g.p(PlayerId::One).board.len(), 1);
                assert!(matches!(
                    g.p(PlayerId::One).board[0].card.card.0.as_str(),
                    "CS2_050" | "CS2_051" | "CS2_052" | "NEW1_009"
                ));
            }
            Class::Warlock => {
                assert_eq!(g.p(PlayerId::One).health, before_health - 2);
                assert_eq!(g.p(PlayerId::One).hand.len(), before_hand + 1);
            }
            Class::Warrior => assert_eq!(g.p(PlayerId::One).armor, 2),
            Class::Neutral | Class::Dream => unreachable!(),
        }
        assert!(g.p(PlayerId::One).power_used);
    }
}

#[test]
fn priest_lesser_heal_targets_a_damaged_character() {
    let mut g = game_for(Class::Priest);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g.pm(PlayerId::One).health = 20;
    apply(
        &mut g,
        PlayerId::One,
        Action::UseHeroPower {
            target: Some(Target::Hero(PlayerId::One)),
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 22);
}

#[test]
fn mage_counterspell_stops_the_spell() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "EX1_287", None);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "CS2_029");
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::One)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert!(g.p(PlayerId::One).secrets.is_empty());
    assert!(g
        .p(PlayerId::Two)
        .graveyard
        .iter()
        .any(|c| c.card.0 == "CS2_029"));
}

#[test]
fn ice_block_prevents_fatal_and_grants_immunity() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "EX1_295", None);
    g.pm(PlayerId::One).health = 1;
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "CS2_029");
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::One)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 1);
    assert!(g.p(PlayerId::One).immune);
    assert!(g.p(PlayerId::One).secrets.is_empty());
    // A second hit in the same turn is ignored by immunity.
    let card = hand(&mut g, PlayerId::Two, "CS2_029");
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::One)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 1);
}

#[test]
fn vaporize_destroys_the_attacking_minion() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "EX1_594", None);
    set_active(&mut g, PlayerId::Two);
    let attacker = minion(&mut g, PlayerId::Two, "CS2_033");
    let attacker = Target::Minion(g.handle(PlayerId::Two, attacker));
    apply(
        &mut g,
        PlayerId::Two,
        Action::Attack {
            attacker,
            defender: Target::Hero(PlayerId::One),
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert!(g.p(PlayerId::One).secrets.is_empty());
}

#[test]
fn mirror_entity_copies_the_played_minion() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "EX1_294", None);
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "CS2_033");
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).board.len(), 1);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "CS2_033");
    assert!(g.p(PlayerId::One).secrets.is_empty());
}

#[test]
fn spellbender_redirects_a_targeted_spell() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "tt_010", None);
    let original = minion(&mut g, PlayerId::One, "CS2_033");
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "CS2_029");
    let target = Target::Minion(g.handle(PlayerId::Two, original));
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    );
    assert!(g.locate(original).is_some());
    assert!(g
        .p(PlayerId::One)
        .graveyard
        .iter()
        .any(|c| c.card.0 == "tt_010a"));
}

#[test]
fn kirin_tor_makes_the_next_secret_free() {
    let mut g = mage_game();
    play_minion(&mut g, PlayerId::One, "EX1_612");
    g.pm(PlayerId::One).mana = 0;
    let card = hand(&mut g, PlayerId::One, "EX1_287");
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
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    assert!(!g.p(PlayerId::One).next_secret_free);
}

#[test]
fn ethereal_arcanist_grows_at_end_of_turn_with_a_secret() {
    let mut g = mage_game();
    play_minion(&mut g, PlayerId::One, "EX1_274");
    play(&mut g, PlayerId::One, "EX1_287", None);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_274")
        .cloned()
        .unwrap();
    assert_eq!(body.attack, 5);
    assert_eq!(body.health, 5);
}

#[test]
fn shaman_totemic_call_refuses_when_all_four_totems_are_present() {
    let mut g = game_for(Class::Shaman);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    for id in ["CS2_050", "CS2_051", "CS2_052", "NEW1_009"] {
        let mut events = vec![];
        let _ = g.summon_token(
            PlayerId::One,
            &id.into(),
            g.p(PlayerId::One).board.len(),
            &mut events,
        );
    }
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    assert_eq!(g.p(PlayerId::One).board.len(), 4);
    assert!(g.p(PlayerId::One).power_used);
}

#[test]
fn paladin_reinforce_refuses_on_a_full_board() {
    let mut g = game_for(Class::Paladin);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    for _ in 0..7 {
        let mut events = vec![];
        let _ = g.summon_token(
            PlayerId::One,
            &"CS2_101t".into(),
            g.p(PlayerId::One).board.len(),
            &mut events,
        );
    }
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    assert_eq!(g.p(PlayerId::One).board.len(), 7);
}

#[test]
fn rogue_dagger_mastery_replaces_the_old_weapon() {
    let mut g = game_for(Class::Rogue);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().durability, 2);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    set_active(&mut g, PlayerId::One);
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    let weapon = g.p(PlayerId::One).weapon.as_ref().unwrap();
    assert_eq!(weapon.card.card.0, "CS2_082");
    assert_eq!(weapon.durability, 2);
}

#[test]
fn warlock_life_tap_can_kill_its_user_at_two_health() {
    let mut g = game_for(Class::Warlock);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g.pm(PlayerId::One).health = 2;
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    assert_eq!(g.p(PlayerId::One).health, 0);
    assert_eq!(g.outcome(), Some(Outcome::Winner(PlayerId::Two)));
}

#[test]
fn hunter_steady_shot_is_absorbed_by_armor_first() {
    let mut g = game_for(Class::Hunter);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g.pm(PlayerId::Two).armor = 2;
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    assert_eq!(g.p(PlayerId::Two).armor, 0);
    assert_eq!(g.p(PlayerId::Two).health, 30);
}

#[test]
fn ice_block_triggers_on_exact_lethal_and_then_blocks_same_turn_damage() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "EX1_295", None);
    g.pm(PlayerId::One).health = 5;
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "CS2_029");
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::One)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 5);
    assert!(g.p(PlayerId::One).immune);
}

#[test]
fn vaporize_does_not_trigger_for_a_hero_weapon_attack() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "EX1_594", None);
    set_active(&mut g, PlayerId::Two);
    g.pm(PlayerId::Two).weapon = Some(Weapon {
        upgrades: 0,
        card: CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: EntityId(999),
            card: "CS2_106".into(),
        },
        durability: 2,
        attack_loss: 0,
        play_order: 0,
    });
    apply(
        &mut g,
        PlayerId::Two,
        Action::Attack {
            attacker: Target::Hero(PlayerId::Two),
            defender: Target::Hero(PlayerId::One),
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 27);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
}

#[test]
fn mirror_entity_does_not_trigger_on_a_full_board() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "EX1_294", None);
    for _ in 0..7 {
        let mut events = vec![];
        let _ = g.summon_token(
            PlayerId::One,
            &"CS2_101t".into(),
            g.p(PlayerId::One).board.len(),
            &mut events,
        );
    }
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "CS2_033");
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).board.len(), 7);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
}

#[test]
fn spellbender_does_not_trigger_on_a_full_board() {
    let mut g = mage_game();
    play(&mut g, PlayerId::One, "tt_010", None);
    let original = minion(&mut g, PlayerId::One, "CS2_033");
    for _ in 0..6 {
        let mut events = vec![];
        let _ = g.summon_token(
            PlayerId::One,
            &"CS2_101t".into(),
            g.p(PlayerId::One).board.len(),
            &mut events,
        );
    }
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "CS2_029");
    let target = Target::Minion(g.handle(PlayerId::Two, original));
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    );
    // The spell resolves on the original target (which dies); no token was
    // summoned and the secret was not consumed.
    assert_eq!(g.p(PlayerId::One).board.len(), 6);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
}

#[test]
fn kirin_tor_discount_is_consumed_by_the_first_secret_only() {
    let mut g = mage_game();
    play_minion(&mut g, PlayerId::One, "EX1_612");
    g.pm(PlayerId::One).mana = 0;
    play(&mut g, PlayerId::One, "EX1_287", None);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    g.pm(PlayerId::One).mana = 0;
    let card = hand(&mut g, PlayerId::One, "EX1_294");
    let result = g.apply(
        PlayerId::One,
        ActionRequest {
            expected_revision: g.revision(),
            action: Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        },
    );
    assert!(result.is_err());
}

#[test]
fn kirin_tor_discount_expires_at_end_of_turn() {
    let mut g = mage_game();
    play_minion(&mut g, PlayerId::One, "EX1_612");
    apply(&mut g, PlayerId::One, Action::EndTurn);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    set_active(&mut g, PlayerId::One);
    assert!(!g.p(PlayerId::One).next_secret_free);
    g.pm(PlayerId::One).mana = 0;
    let card = hand(&mut g, PlayerId::One, "EX1_287");
    let result = g.apply(
        PlayerId::One,
        ActionRequest {
            expected_revision: g.revision(),
            action: Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        },
    );
    assert!(result.is_err());
}

#[test]
fn baron_geddon_hits_every_other_character() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"EX1_249".into(), 0, &mut events);
    let _ = g.summon_token(PlayerId::One, &"CS2_101t".into(), 1, &mut events);
    let _ = g.summon_token(PlayerId::Two, &"CS2_101t".into(), 0, &mut events);
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).health, 28);
    assert_eq!(g.p(PlayerId::Two).health, 28);
    assert_eq!(g.p(PlayerId::One).board.len(), 1);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert_eq!(g.p(PlayerId::Two).board.len(), 0);
}

#[test]
fn healing_totem_heals_friendly_minions_only_at_owners_turn_end() {
    let mut g = mage_game();
    let mut events = vec![];
    let totem = g
        .summon_token(PlayerId::One, &"NEW1_009".into(), 0, &mut events)
        .unwrap();
    let ally = g
        .summon_token(PlayerId::One, &"CS2_222".into(), 1, &mut events)
        .unwrap();
    let enemy = g
        .summon_token(PlayerId::Two, &"CS2_222".into(), 0, &mut events)
        .unwrap();
    g.damage(InternalTarget::Minion(totem), 1, None, &mut events);
    g.damage(InternalTarget::Minion(ally), 1, None, &mut events);
    g.damage(InternalTarget::Minion(enemy), 1, None, &mut events);
    g.pm(PlayerId::One).health = 25;
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert_eq!(g.p(PlayerId::One).board[1].damage, 0);
    assert_eq!(g.p(PlayerId::One).health, 25);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 1);
}

#[test]
fn healing_totem_does_not_trigger_on_opponents_turn_or_when_silenced() {
    let mut g = mage_game();
    let mut events = vec![];
    g.summon_token(PlayerId::One, &"NEW1_009".into(), 0, &mut events);
    let ally = g
        .summon_token(PlayerId::One, &"CS2_222".into(), 1, &mut events)
        .unwrap();
    g.damage(InternalTarget::Minion(ally), 1, None, &mut events);
    g.refresh_handles();
    set_active(&mut g, PlayerId::Two);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).board[1].damage, 1);
    g.pm(PlayerId::One).board[0].silenced = true;
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).board[1].damage, 1);
}

#[test]
fn knife_juggler_triggers_on_another_summon_but_not_itself() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"NEW1_019".into(), 0, &mut events);
    g.refresh_handles();
    assert_eq!(g.p(PlayerId::Two).health, 30);
    let _ = g.summon_token(PlayerId::One, &"CS2_101t".into(), 1, &mut events);
    g.refresh_handles();
    assert_eq!(g.p(PlayerId::Two).health, 29);
}

#[test]
fn warsong_checks_aura_buffed_attack_during_summon() {
    let mut g = mage_game();
    let mut events = vec![];
    g.summon_token(PlayerId::One, &"EX1_084".into(), 0, &mut events);
    g.summon_token(PlayerId::One, &"CS2_122".into(), 1, &mut events);
    g.summon_token(PlayerId::One, &"NEW1_019".into(), 2, &mut events);
    g.refresh_handles();
    let summoned = &g.observe(PlayerId::One).players[0].board[2];
    assert_eq!(summoned.attack, 4);
    assert!(!summoned.granted_charge);

    let raid = g.p(PlayerId::One).board[1].card.id;
    let (_, index) = g.locate(raid).unwrap();
    g.pm(PlayerId::One).board[index].silenced = true;
    g.summon_token(PlayerId::One, &"NEW1_019".into(), 3, &mut events);
    g.refresh_handles();
    let next = &g.observe(PlayerId::One).players[0].board[3];
    assert_eq!(next.attack, 3);
    assert!(next.granted_charge);
}

#[test]
fn static_attack_and_health_auras_apply_and_disappear_on_silence() {
    let mut g = mage_game();
    let mut events = vec![];
    let raid = g
        .summon_token(PlayerId::One, &"CS2_122".into(), 0, &mut events)
        .unwrap();
    let _ = g.summon_token(PlayerId::One, &"CS2_101t".into(), 1, &mut events);
    g.refresh_handles();
    g.checkpoint(&mut events);
    let ally = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_101t")
        .cloned()
        .unwrap();
    assert_eq!(ally.attack, 2);
    let raid_body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_122")
        .cloned()
        .unwrap();
    assert_eq!(raid_body.attack, 2);
    if let Some((owner, index)) = g.locate(raid) {
        g.pm(owner).board[index].silenced = true;
    }
    g.checkpoint(&mut events);
    let ally = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_101t")
        .cloned()
        .unwrap();
    assert_eq!(ally.attack, 1);
}

#[test]
fn dire_wolf_buffs_only_adjacent_minions() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"EX1_162".into(), 0, &mut events);
    let _ = g.summon_token(PlayerId::One, &"CS2_101t".into(), 1, &mut events);
    let _ = g.summon_token(PlayerId::One, &"CS2_101t".into(), 2, &mut events);
    g.refresh_handles();
    g.checkpoint(&mut events);
    let view = g.observe(PlayerId::One);
    assert_eq!(view.players[0].board[1].attack, 2);
    assert_eq!(view.players[0].board[2].attack, 1);
}

#[test]
fn stormwind_champion_buffs_other_minions_attack_and_health() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"CS2_222".into(), 0, &mut events);
    let _ = g.summon_token(PlayerId::One, &"CS2_101t".into(), 1, &mut events);
    g.refresh_handles();
    g.checkpoint(&mut events);
    let ally = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_101t")
        .cloned()
        .unwrap();
    assert_eq!((ally.attack, ally.max_health), (2, 2));
}

#[test]
fn dark_iron_dwarf_attack_buff_expires_at_end_of_turn() {
    let mut g = mage_game();
    let mut events = vec![];
    let ally = g
        .summon_token(PlayerId::One, &"CS2_101t".into(), 0, &mut events)
        .unwrap();
    g.create_hand_card(PlayerId::One, "EX1_046".into(), &mut events);
    g.refresh_handles();
    set_active(&mut g, PlayerId::One);
    let card = hand(&mut g, PlayerId::One, "EX1_046");
    let target = Target::Minion(g.handle(PlayerId::One, ally));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: Some(1),
            choice: None,
        },
    );
    let body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_101t")
        .cloned()
        .unwrap();
    assert_eq!(body.attack, 3);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_101t")
        .cloned()
        .unwrap();
    assert_eq!(body.attack, 1);
}

#[test]
fn onyxia_fills_the_remaining_board_with_whelps() {
    let mut g = mage_game();
    let mut events = vec![];
    g.create_hand_card(PlayerId::One, "EX1_562".into(), &mut events);
    g.refresh_handles();
    play_minion(&mut g, PlayerId::One, "EX1_562");
    assert_eq!(g.p(PlayerId::One).board.len(), 7);
    assert_eq!(
        g.p(PlayerId::One)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "ds1_whelptoken")
            .count(),
        6
    );
}

#[test]
fn leeroy_gives_the_opponent_two_whelps() {
    let mut g = mage_game();
    let mut events = vec![];
    g.create_hand_card(PlayerId::One, "EX1_116".into(), &mut events);
    g.refresh_handles();
    play_minion(&mut g, PlayerId::One, "EX1_116");
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_116"));
    assert_eq!(
        g.p(PlayerId::Two)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "EX1_116t")
            .count(),
        2
    );
}

#[test]
fn the_beast_gives_the_opponent_a_finkle() {
    let mut g = mage_game();
    let mut events = vec![];
    let beast = g
        .summon_token(PlayerId::One, &"EX1_577".into(), 0, &mut events)
        .unwrap();
    g.refresh_handles();
    let mut events = vec![];
    g.checkpoint_with_destroyed(&mut events, &[beast]);
    let finkle = g
        .p(PlayerId::Two)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_finkle")
        .expect("Finkle");
    assert_eq!(
        (finkle.card.card.0.as_str(), finkle.damage),
        ("EX1_finkle", 0)
    );
}

#[test]
fn young_priestess_buffs_another_friendly_minion() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"EX1_004".into(), 0, &mut events);
    let _ = g.summon_token(PlayerId::One, &"CS2_101t".into(), 1, &mut events);
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_101t")
        .cloned()
        .expect("ally");
    assert_eq!(body.max_health, 2);
}

#[test]
fn master_swordsmith_buffs_another_friendly_minion() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"NEW1_037".into(), 0, &mut events);
    let _ = g.summon_token(PlayerId::One, &"CS2_101t".into(), 1, &mut events);
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_101t")
        .cloned()
        .expect("ally");
    assert_eq!(body.attack, 2);
}

#[test]
fn hogger_summons_a_taunting_gnoll_at_end_of_turn() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"NEW1_040".into(), 0, &mut events);
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let gnoll = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "NEW1_040t")
        .cloned()
        .expect("Hogger's gnoll");
    assert!(gnoll.taunt);
    assert_eq!((gnoll.attack, gnoll.max_health), (2, 2));
}

#[test]
fn imp_master_hurts_itself_and_summons_an_imp() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"EX1_597".into(), 0, &mut events);
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let view = g.observe(PlayerId::One);
    let master = view.players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_597")
        .cloned()
        .expect("Imp Master");
    assert_eq!(master.health, 4);
    assert!(view.players[0]
        .board
        .iter()
        .any(|m| m.card_id.0 == "EX1_598"));
}

#[test]
fn gruul_grows_at_each_end_of_turn() {
    let mut g = mage_game();
    let mut events = vec![];
    let _ = g.summon_token(PlayerId::One, &"NEW1_038".into(), 0, &mut events);
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "NEW1_038")
        .cloned()
        .expect("Gruul");
    assert_eq!((body.attack, body.max_health), (8, 8));
}

#[test]
fn twilight_drake_health_equals_cards_left_in_hand() {
    let mut g = mage_game();
    let mut events = vec![];
    g.create_hand_card(PlayerId::One, "EX1_043".into(), &mut events);
    g.refresh_handles();
    let hand_before = g.p(PlayerId::One).hand.len();
    play_minion(&mut g, PlayerId::One, "EX1_043");
    let body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_043")
        .cloned()
        .unwrap();
    assert_eq!(body.max_health, hand_before as u32);
    assert_eq!(body.health, hand_before as i32);
}

#[test]
fn greenskin_buffs_the_current_weapon() {
    let mut g = game_for(Class::Rogue);
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    let mut events = vec![];
    g.create_hand_card(PlayerId::One, "NEW1_024".into(), &mut events);
    g.refresh_handles();
    play_minion(&mut g, PlayerId::One, "NEW1_024");
    let weapon = g.p(PlayerId::One).weapon.as_ref().unwrap();
    assert_eq!(weapon.upgrades, 1);
    assert_eq!(weapon.durability, 3);
}

#[test]
fn faerie_dragon_cannot_be_targeted_by_a_spell() {
    let mut g = mage_game();
    let mut events = vec![];
    let dragon = g
        .summon_token(PlayerId::One, &"NEW1_023".into(), 0, &mut events)
        .unwrap();
    g.refresh_handles();
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "CS2_029");
    let target = Target::Minion(g.handle(PlayerId::Two, dragon));
    let result = g.apply(
        PlayerId::Two,
        ActionRequest {
            expected_revision: g.revision(),
            action: Action::PlayCard {
                card,
                target: Some(target),
                position: None,
                choice: None,
            },
        },
    );
    assert!(result.is_err());
}

#[test]
fn abomination_deathrattle_hits_all_characters() {
    let mut g = mage_game();
    let mut events = vec![];
    let abomination = g
        .summon_token(PlayerId::One, &"EX1_097".into(), 0, &mut events)
        .unwrap();
    let _ = g.summon_token(PlayerId::Two, &"CS2_101t".into(), 0, &mut events);
    g.refresh_handles();
    let mut events = vec![];
    g.checkpoint_with_destroyed(&mut events, &[abomination]);
    assert_eq!(g.p(PlayerId::One).board.len(), 0);
    assert_eq!(g.p(PlayerId::Two).board.len(), 0);
    assert_eq!(g.p(PlayerId::One).health, 28);
    assert_eq!(g.p(PlayerId::Two).health, 28);
}

#[test]
fn ethereal_arcanist_does_not_grow_without_a_secret() {
    let mut g = mage_game();
    play_minion(&mut g, PlayerId::One, "EX1_274");
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let body = g.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_274")
        .cloned()
        .unwrap();
    assert_eq!(body.attack, 3);
    assert_eq!(body.health, 3);
}

#[test]
fn archived_owner_turn_end_triggers_wait_for_their_controller() {
    for source in [
        "EX1_274", "NEW1_040", "EX1_597", "EX1_004", "NEW1_037", "EX1_249",
    ] {
        let mut g = mage_game();
        let mut events = vec![];
        g.summon_token(PlayerId::One, &source.into(), 0, &mut events)
            .unwrap();
        g.summon_token(PlayerId::One, &"CS2_222".into(), 1, &mut events)
            .unwrap();
        if source == "EX1_274" {
            play(&mut g, PlayerId::One, "EX1_287", None);
        }
        g.refresh_handles();
        let before = g.observe(PlayerId::One);
        set_active(&mut g, PlayerId::Two);
        apply(&mut g, PlayerId::Two, Action::EndTurn);
        let after = g.observe(PlayerId::One);
        let stable_board = |view: &PlayerObservation| {
            view.players[0]
                .board
                .iter()
                .map(|m| (m.card_id.clone(), m.attack, m.health, m.max_health))
                .collect::<Vec<_>>()
        };
        assert_eq!(stable_board(&after), stable_board(&before), "{source}");
        assert_eq!(
            after.players[0].health, before.players[0].health,
            "{source}"
        );
        assert_eq!(
            after.players[1].health, before.players[1].health,
            "{source}"
        );
    }
}

#[test]
fn archived_each_turn_gruul_still_grows_after_opponents_turn() {
    let mut g = mage_game();
    let mut events = vec![];
    g.summon_token(PlayerId::One, &"NEW1_038".into(), 0, &mut events)
        .unwrap();
    g.refresh_handles();
    set_active(&mut g, PlayerId::Two);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    let gruul = &g.observe(PlayerId::One).players[0].board[0];
    assert_eq!((gruul.attack, gruul.max_health), (8, 8));
}

#[test]
fn frozen_v66_hogger_replay_keeps_its_old_timing() {
    let content = Arc::new(game_content::classic_classes_v1().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v1", Class::Mage).unwrap();
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 11,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut g);
    let mut events = vec![];
    g.summon_token(PlayerId::One, &"NEW1_040".into(), 0, &mut events)
        .unwrap();
    g.refresh_handles();
    set_active(&mut g, PlayerId::Two);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "NEW1_040t"));

    let mut modern = mage_game();
    let mut events = vec![];
    modern
        .summon_token(PlayerId::One, &"NEW1_040".into(), 0, &mut events)
        .unwrap();
    modern.refresh_handles();
    set_active(&mut modern, PlayerId::Two);
    apply(&mut modern, PlayerId::Two, Action::EndTurn);
    assert_eq!(modern.p(PlayerId::One).board.len(), 1);
}
