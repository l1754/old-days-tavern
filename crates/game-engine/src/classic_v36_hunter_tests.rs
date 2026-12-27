use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let classes = [Class::Hunter, Class::Warrior];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v36().unwrap()),
        GameConfig {
            seed: 36,
            classes,
            decks: classes.map(|class| {
                game_content::fixed_deck_for("classic-4944-classes-v36", class).unwrap()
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
fn play(g: &mut Game, id: &str, target: Option<Target>, position: Option<u8>) {
    g.pm(PlayerId::One).mana = 10; // Each injected card is an independent resolution fixture.
    inject(g, PlayerId::One, id);
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    );
}
fn target(g: &Game, id: EntityId) -> Target {
    Target::Minion(g.handle(PlayerId::One, id))
}

#[test]
fn kill_command_checks_only_current_friendly_living_beasts_and_all_characters() {
    let mut g = setup();
    let foe = body(&mut g, PlayerId::Two, "EX1_534t");
    play(&mut g, "EX1_539", Some(Target::Hero(PlayerId::Two)), None);
    assert_eq!(g.p(PlayerId::Two).health, 27); // enemy Beast alone is insufficient
    let own = body(&mut g, PlayerId::One, "EX1_534t");
    let foe_target = target(&g, foe);
    play(&mut g, "EX1_539", Some(foe_target), None);
    assert!(g.locate(foe).is_none());
    let index = g.locate(own).unwrap().1;
    g.pm(PlayerId::One).board[index].damage = 2;
    let mut events = Vec::new();
    g.checkpoint(&mut events);
    assert!(g.locate(own).is_none());
    let before = g.p(PlayerId::One).health;
    play(&mut g, "EX1_539", Some(Target::Hero(PlayerId::One)), None);
    assert_eq!(g.p(PlayerId::One).health, before - 3);
}

#[test]
fn houndmaster_requires_friendly_beast_if_available_and_buffs_after_placement() {
    let mut g = setup();
    let foe = body(&mut g, PlayerId::Two, "EX1_534t");
    inject(&mut g, PlayerId::One, "DS1_070");
    let card = hand(&mut g, PlayerId::One, "DS1_070");
    let no_target = Action::PlayCard {
        card,
        target: None,
        position: Some(0),
        choice: None,
    };
    assert!(g.validate_action(PlayerId::One, &no_target).is_ok());
    let enemy_target = Action::PlayCard {
        card,
        target: Some(target(&g, foe)),
        position: Some(0),
        choice: None,
    };
    assert_eq!(
        g.validate_action(PlayerId::One, &enemy_target),
        Err(RuleError::InvalidAction)
    );
    apply(&mut g, PlayerId::One, no_target);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "DS1_070");
    let own = body(&mut g, PlayerId::One, "EX1_534t");
    inject(&mut g, PlayerId::One, "DS1_070");
    let card = hand(&mut g, PlayerId::One, "DS1_070");
    assert_eq!(
        g.validate_action(
            PlayerId::One,
            &Action::PlayCard {
                card,
                target: None,
                position: Some(0),
                choice: None
            }
        ),
        Err(RuleError::InvalidAction)
    );
    let beast_target = target(&g, own);
    play(&mut g, "DS1_070", Some(beast_target), Some(0));
    let m = &g.p(PlayerId::One).board[g.locate(own).unwrap().1];
    assert_eq!(
        (
            g.minion_attack(m),
            g.minion_max_health(m),
            g.minion_taunt(m)
        ),
        (4, 4, true)
    );
}

#[test]
fn explosive_shot_snapshots_target_owner_board_and_shields() {
    let mut g = setup();
    let left = body(&mut g, PlayerId::Two, "CS2_182");
    let center = body(&mut g, PlayerId::Two, "CS2_182");
    let right = body(&mut g, PlayerId::Two, "CS2_182");
    let distant = body(&mut g, PlayerId::Two, "CS2_182");
    let friendly = body(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::Two).board[2].divine_shield = true;
    let center_target = target(&g, center);
    play(&mut g, "EX1_537", Some(center_target), None);
    assert!(g.locate(center).is_none());
    assert_eq!(g.locate(left).map(|(p, i)| g.p(p).board[i].damage), Some(2));
    assert!(!g.p(PlayerId::Two).board[g.locate(right).unwrap().1].divine_shield);
    assert_eq!(
        g.p(PlayerId::Two).board[g.locate(distant).unwrap().1].damage,
        0
    );
    assert_eq!(
        g.p(PlayerId::One).board[g.locate(friendly).unwrap().1].damage,
        0
    );
    let own = body(&mut g, PlayerId::One, "CS2_182");
    let own_target = target(&g, own);
    play(&mut g, "EX1_537", Some(own_target), None);
    assert!(g.locate(own).is_none());
    assert_eq!(
        g.p(PlayerId::Two).board[g.locate(distant).unwrap().1].damage,
        0
    );
}

#[test]
fn spellpower_and_shields_apply_to_both_hunter_damage_spells() {
    let mut g = setup();
    body(&mut g, PlayerId::One, "CS2_142"); // +1 spell damage
    play(&mut g, "EX1_539", Some(Target::Hero(PlayerId::Two)), None);
    assert_eq!(g.p(PlayerId::Two).health, 26);
    body(&mut g, PlayerId::One, "EX1_534t");
    play(&mut g, "EX1_539", Some(Target::Hero(PlayerId::Two)), None);
    assert_eq!(g.p(PlayerId::Two).health, 20);
    let shielded = body(&mut g, PlayerId::Two, "EX1_008");
    let shield_target = target(&g, shielded);
    play(&mut g, "EX1_539", Some(shield_target), None);
    assert_eq!(
        g.p(PlayerId::Two).board[g.locate(shielded).unwrap().1].damage,
        0
    );
    assert!(!g.p(PlayerId::Two).board[g.locate(shielded).unwrap().1].divine_shield);
    let left = body(&mut g, PlayerId::Two, "CS2_182");
    let center = body(&mut g, PlayerId::Two, "CS2_182");
    let right = body(&mut g, PlayerId::Two, "CS2_182");
    let center_target = target(&g, center);
    play(&mut g, "EX1_537", Some(center_target), None);
    assert!(g.locate(center).is_none());
    assert_eq!(
        g.p(PlayerId::Two).board[g.locate(left).unwrap().1].damage,
        3
    );
    assert_eq!(
        g.p(PlayerId::Two).board[g.locate(right).unwrap().1].damage,
        3
    );
}
