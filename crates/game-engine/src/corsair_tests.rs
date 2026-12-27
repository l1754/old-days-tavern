use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_corsair().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = ["NEW1_025", "NEW1_025", "CS2_106", "FP1_021", "EX1_411"]
            .into_iter()
            .map(Into::into)
            .collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                deck.push(c.card_id.clone());
            }
        }
        deck
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 7,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn equip(g: &mut Game, owner: PlayerId, id: &str) {
    let old = g.state.active;
    set_active(g, owner);
    let card = hand(g, owner, id);
    apply(
        g,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    set_active(g, old);
}
fn play(g: &mut Game) {
    let card = hand(g, PlayerId::One, "NEW1_025");
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
}
#[test]
fn corsair_removes_only_one_opposing_durability_preserving_attack_order_and_own_weapon() {
    let mut g = setup();
    equip(&mut g, PlayerId::One, "EX1_411");
    equip(&mut g, PlayerId::Two, "CS2_106");
    let own = g.p(PlayerId::One).weapon.clone();
    let before = g.p(PlayerId::Two).weapon.clone().unwrap();
    let rng = g.state.rng.clone();
    play(&mut g);
    let after = g.p(PlayerId::Two).weapon.as_ref().unwrap();
    assert_eq!(after.durability, 1);
    assert_eq!(after.card, before.card);
    assert_eq!(after.play_order, before.play_order);
    assert_eq!(after.attack_loss, before.attack_loss);
    assert_eq!(g.p(PlayerId::One).weapon, own);
    assert_eq!(g.state.rng, rng);
    assert_eq!(g.state.minions_died_this_turn, 0);
}
#[test]
fn corsair_breaks_zero_attack_gorehowl_and_immediately_removes_enemy_deckhand_charge() {
    let mut g = setup();
    equip(&mut g, PlayerId::Two, "EX1_411");
    g.pm(PlayerId::Two).weapon.as_mut().unwrap().attack_loss = 7;
    let mut e = vec![];
    g.summon_token(PlayerId::Two, &"CS2_146".into(), 0, &mut e);
    assert!(g.minion_charge(PlayerId::Two, &g.p(PlayerId::Two).board[0]));
    play(&mut g);
    assert!(g.p(PlayerId::Two).weapon.is_none());
    assert!(!g.minion_charge(PlayerId::Two, &g.p(PlayerId::Two).board[0]));
    assert!(g.observe(PlayerId::One).players[1].board[0].summoning_sick);
    assert_eq!(g.state.minions_died_this_turn, 0);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
}
#[test]
fn corsair_last_deathsbite_durability_runs_existing_damage_trigger_and_death_queue() {
    let mut g = setup();
    equip(&mut g, PlayerId::Two, "FP1_021");
    g.pm(PlayerId::Two).weapon.as_mut().unwrap().durability = 1;
    let mut e = vec![];
    for id in ["EX1_402", "CS2_231"] {
        g.summon_token(PlayerId::One, &id.into(), 0, &mut e);
    }
    g.summon_token(PlayerId::Two, &"CS2_231".into(), 0, &mut e);
    play(&mut g);
    assert!(g.p(PlayerId::Two).weapon.is_none());
    assert_eq!(g.state.minions_died_this_turn, 2);
    assert_eq!(g.p(PlayerId::One).armor, 3);
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "NEW1_025" && m.damage == 1));
    assert!(g.state.pending_rattles.is_empty());
}
#[test]
fn corsair_no_weapon_summon_and_invalid_target_are_safe_and_old_profile_rejects_it() {
    let mut g = setup();
    play(&mut g);
    assert_eq!(g.state.minions_died_this_turn, 0);
    equip(&mut g, PlayerId::Two, "CS2_106");
    g.summon_token(PlayerId::One, &"NEW1_025".into(), 0, &mut vec![]);
    assert_eq!(g.p(PlayerId::Two).weapon.as_ref().unwrap().durability, 2);
    let card = hand(&mut g, PlayerId::One, "NEW1_025");
    let before = g.full_information_digest();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::Two)),
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v51".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}
