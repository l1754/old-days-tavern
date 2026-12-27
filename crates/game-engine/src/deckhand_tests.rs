use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::classic_deckhand().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "CS2_146", "CS2_146", "CS2_106", "CS2_106", "CS2_112", "EX1_411",
        ]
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
            seed: 6,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, owner: PlayerId, id: &str, position: Option<u8>) {
    let card = hand(g, owner, id);
    apply(
        g,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    );
}
#[test]
fn deckhand_charge_tracks_weapon_presence_without_resetting_spent_attacks() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "CS2_146", Some(0));
    let id = g.p(PlayerId::One).board[0].card.id;
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    play(&mut g, PlayerId::One, "CS2_106", None);
    assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    let mut e = vec![];
    g.destroy_weapon(PlayerId::One, &mut e);
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    play(&mut g, PlayerId::One, "CS2_106", None);
    assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    let handle = g.handle(PlayerId::One, id);
    apply(
        &mut g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Minion(handle),
            defender: Target::Hero(PlayerId::Two),
        },
    );
    g.destroy_weapon(PlayerId::One, &mut e);
    play(&mut g, PlayerId::One, "CS2_112", None);
    assert_eq!(g.p(PlayerId::One).board[0].attacks, 1);
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    assert!(!g.p(PlayerId::One).board[0].granted_charge);
}
#[test]
fn deckhand_zero_attack_weapon_still_grants_charge_and_silence_respects_separate_granted_charge() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_411", None);
    g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = 7;
    play(&mut g, PlayerId::One, "CS2_146", Some(0));
    let id = g.p(PlayerId::One).board[0].card.id;
    assert_eq!(
        g.weapon_attack(PlayerId::One, g.p(PlayerId::One).weapon.as_ref().unwrap()),
        0
    );
    assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    let mut e = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    g.effects(
        PlayerId::One,
        &[EffectOp::GainAttackAndCharge { attack: 2 }],
        Some(InternalTarget::Minion(id)),
        true,
        None,
        &mut e,
    );
    g.destroy_weapon(PlayerId::One, &mut e);
    assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    assert!(g.p(PlayerId::One).board[0].granted_charge);
}
#[test]
fn deckhand_control_uses_new_controller_weapon_and_ordinary_readiness_returns_next_turn() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "CS2_146", Some(0));
    play(&mut g, PlayerId::One, "CS2_106", None);
    let mut e = vec![];
    g.take_control(PlayerId::Two, &mut e);
    set_active(&mut g, PlayerId::Two);
    assert!(!g.ready(PlayerId::Two, &g.p(PlayerId::Two).board[0]));
    play(&mut g, PlayerId::Two, "CS2_106", None);
    assert!(g.ready(PlayerId::Two, &g.p(PlayerId::Two).board[0]));
    g.destroy_weapon(PlayerId::Two, &mut e);
    g.state.turn += 1;
    assert!(g.ready(PlayerId::Two, &g.p(PlayerId::Two).board[0]));
    g.pm(PlayerId::Two).board[0].frozen = true;
    assert!(!g.ready(PlayerId::Two, &g.p(PlayerId::Two).board[0]));
}
#[test]
fn deckhand_no_weapon_attack_is_atomic_and_old_profile_rejects_conditional_keyword() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "CS2_146", Some(0));
    let before = g.full_information_digest();
    let attacker = Target::Minion(g.handle(PlayerId::One, g.p(PlayerId::One).board[0].card.id));
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::Attack {
                    attacker,
                    defender: Target::Hero(PlayerId::Two)
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "classic-slice-rules-v50".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}
