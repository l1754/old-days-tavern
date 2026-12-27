use super::shaman_tests::{attack, body, end, give, play, prepared_with, roundtrip, stats};
use super::*;
const A: PlayerId = PlayerId::One;
const B: PlayerId = PlayerId::Two;
fn game() -> Game {
    prepared_with(
        Arc::new(game_content::classic_classes_v48().unwrap()),
        [Class::Rogue; 2],
        48,
    )
}
fn min(id: EntityId) -> Option<InternalTarget> {
    Some(InternalTarget::Minion(id))
}
fn face() -> Option<InternalTarget> {
    Some(InternalTarget::Hero(B))
}
fn opener(g: &mut Game) {
    play(g, "CS2_075", None);
}
fn options(g: &mut Game, c: &str) -> Vec<Option<Target>> {
    let id = give(g, A, c);
    g.legal_actions(A)
        .into_iter()
        .filter_map(|x| match x.action {
            Action::PlayCard { card, target, .. } if card == g.handle(A, id) => Some(target),
            _ => None,
        })
        .collect()
}
#[test]
fn rogue_cs2_072() {
    let mut g = game();
    let m = body(&mut g, B, "CS2_182");
    play(&mut g, "CS2_072", min(m));
    assert_eq!(stats(&g, m).1, 3);
    assert!(options(&mut g, "CS2_072").is_empty());
}
#[test]
fn rogue_cs2_073() {
    let mut g = game();
    let m = body(&mut g, A, "CS2_182");
    play(&mut g, "CS2_073", min(m));
    assert_eq!(stats(&g, m).0, 6);
    play(&mut g, "CS2_073", min(m));
    assert_eq!(stats(&g, m).0, 10);
}
#[test]
fn rogue_cs2_074() {
    let mut g = game();
    assert!(options(&mut g, "CS2_074").is_empty());
    play(&mut g, "CS2_080", None);
    play(&mut g, "CS2_074", None);
    let w = g.p(A).weapon.as_ref().unwrap();
    assert_eq!((g.weapon_attack(A, w), w.durability), (5, 4));
    roundtrip(&g);
}
#[test]
fn rogue_cs2_075() {
    let mut g = game();
    opener(&mut g);
    assert_eq!(g.p(B).health, 27);
    assert_eq!(g.p(A).cards_played_this_turn, 1);
    end(&mut g);
    assert_eq!(g.p(A).cards_played_this_turn, 0);
}
#[test]
fn rogue_cs2_076() {
    let mut g = game();
    body(&mut g, A, "CS2_182");
    assert!(options(&mut g, "CS2_076").is_empty());
    let m = body(&mut g, B, "CS2_182");
    play(&mut g, "CS2_076", min(m));
    assert!(g.locate(m).is_none());
}
#[test]
fn rogue_cs2_077() {
    let mut g = game();
    play(&mut g, "CS2_077", None);
    assert_eq!(
        (g.p(A).hand.len(), g.p(A).fatigue, g.p(A).health),
        (2, 2, 27)
    );
}
#[test]
fn rogue_cs2_080() {
    let mut g = game();
    play(&mut g, "CS2_080", None);
    attack(&mut g, None, face().unwrap());
    assert_eq!(g.p(B).health, 27);
    assert_eq!(g.p(A).weapon.as_ref().unwrap().durability, 3);
}
#[test]
fn rogue_cs2_233() {
    let mut g = game();
    assert!(options(&mut g, "CS2_233").is_empty());
    let a = body(&mut g, A, "CS2_182");
    let b = body(&mut g, B, "CS2_182");
    play(&mut g, "CS2_080", None);
    play(&mut g, "CS2_233", None);
    assert!(g.p(A).weapon.is_none());
    assert_eq!((g.p(B).health, stats(&g, b).1, stats(&g, a).1), (27, 2, 5));
}
#[test]
fn rogue_ex1_124() {
    let mut g = game();
    play(&mut g, "EX1_124", face());
    assert_eq!(g.p(B).health, 28);
    play(&mut g, "EX1_124", face());
    assert_eq!(g.p(B).health, 24);
}
#[test]
fn rogue_ex1_126() {
    let mut g = game();
    let ids = [0, 1, 2].map(|_| body(&mut g, B, "CS2_182"));
    play(&mut g, "EX1_126", min(ids[1]));
    assert_eq!(ids.map(|m| stats(&g, m).1), [1, 5, 1]);
}
#[test]
fn rogue_ex1_128() {
    let mut g = game();
    let m = body(&mut g, A, "CS2_182");
    body(&mut g, A, "EX1_522");
    play(&mut g, "EX1_128", None);
    assert!(g.p(A).board.iter().all(|m| m.stealth));
    roundtrip(&g);
    end(&mut g);
    assert!(g.p(A).board[0].stealth);
    end(&mut g);
    assert!(!g.p(A).board[0].stealth && g.p(A).board[1].stealth);
    assert!(g.locate(m).is_some());
}
#[test]
fn silence_removes_timed_concealment_and_its_expiration() {
    let mut g = game();
    let id = body(&mut g, A, "EX1_134");
    play(&mut g, "EX1_128", None);
    assert_eq!(g.p(A).board[0].concealed_until, Some(A));
    g.priest_silence(id, &mut vec![]);
    let view = g.observe(B);
    let body = &view.players[0].board[0];
    assert!(body.silenced && !body.stealth && body.concealed_until.is_none());
    roundtrip(&g);
}
#[test]
fn generated_bandit_can_return_to_hand_but_never_start_in_a_deck() {
    let mut g = game();
    opener(&mut g);
    play(&mut g, "EX1_131", None);
    let id = g.p(A).board[1].card.id;
    play(&mut g, "EX1_144", min(id));
    let view = g.observe(A);
    let token = CardId::from("EX1_131t");
    assert!(view
        .hand
        .iter()
        .any(|c| c.card_id == token && c.cost_reduction == 2));
    assert!(
        generated_hand_choices_for_view(&g.content, Class::Rogue, &view)
            .unwrap()
            .contains(&token)
    );
    assert!(!deck_rules(&g.content, Class::Rogue)
        .unwrap()
        .choices
        .iter()
        .any(|c| c.card_id == token));
    roundtrip(&g);
}
#[test]
fn rogue_ex1_129() {
    let mut g = game();
    let b = body(&mut g, B, "CS2_182");
    play(&mut g, "EX1_129", None);
    assert_eq!(
        (stats(&g, b).1, g.p(A).hand.len(), g.p(B).health),
        (4, 1, 30)
    );
}
#[test]
fn rogue_ex1_131() {
    let mut g = game();
    play(&mut g, "EX1_131", None);
    assert_eq!(g.p(A).board.len(), 1);
    play(&mut g, "EX1_131", None);
    assert_eq!(g.p(A).board[2].card.card.0, "EX1_131t");
}
#[test]
fn rogue_ex1_131t() {
    let mut g = game();
    assert!(!g.def(&"EX1_131t".into()).collectible);
    opener(&mut g);
    play(&mut g, "EX1_131", None);
    assert_eq!(stats(&g, g.p(A).board[1].card.id), (2, 1));
    roundtrip(&g);
}
#[test]
fn rogue_ex1_133() {
    let mut g = game();
    play(&mut g, "EX1_133", face());
    assert_eq!(g.p(B).health, 29);
    play(&mut g, "EX1_133", face());
    assert_eq!(g.p(B).health, 27);
}
#[test]
fn rogue_ex1_134() {
    let mut g = game();
    play(&mut g, "EX1_134", None);
    assert_eq!(g.p(B).health, 30);
    play(&mut g, "EX1_134", face());
    assert_eq!(g.p(B).health, 28);
}
#[test]
fn rogue_ex1_137() {
    let mut g = game();
    play(&mut g, "EX1_137", None);
    assert_eq!(g.p(A).pending_head_cracks, 0);
    play(&mut g, "EX1_137", None);
    assert_eq!(g.p(B).health, 26);
    roundtrip(&g);
    end(&mut g);
    assert!(g.p(A).hand.is_empty());
    end(&mut g);
    assert_eq!(
        g.p(A).hand.iter().filter(|c| c.card.0 == "EX1_137").count(),
        1
    );
}
#[test]
fn rogue_ex1_144() {
    let mut g = game();
    let m = body(&mut g, A, "CS2_182");
    play(&mut g, "EX1_144", min(m));
    assert!(g.locate(m).is_none());
    assert_eq!(g.observe(A).hand[0].cost, 2);
    assert!(g.observe(B).hand.is_empty());
    roundtrip(&g);
}
#[test]
fn rogue_ex1_145() {
    let mut g = game();
    play(&mut g, "EX1_145", None);
    play(&mut g, "EX1_131", None);
    give(&mut g, A, "CS2_077");
    assert_eq!(g.observe(A).hand[0].cost, 4);
    roundtrip(&g);
    opener(&mut g);
    assert_eq!(g.observe(A).hand[0].cost, 7);
    assert_eq!(g.p(A).mana, 8);
}
#[test]
fn rogue_ex1_278() {
    let mut g = game();
    play(&mut g, "EX1_278", face());
    assert_eq!((g.p(B).health, g.p(A).hand.len()), (29, 1));
}
#[test]
fn rogue_ex1_522() {
    let mut g = game();
    let m = body(&mut g, A, "EX1_522");
    let b = body(&mut g, B, "CS2_182");
    assert!(g.p(A).board[0].stealth);
    attack(&mut g, Some(m), InternalTarget::Minion(b));
    assert!(g.locate(b).is_none());
}
#[test]
fn rogue_ex1_581() {
    let mut g = game();
    let b = body(&mut g, B, "CS2_182");
    play(&mut g, "EX1_581", min(b));
    assert_eq!(g.p(B).hand[0].id, b);
    assert!(g.observe(A).hand.is_empty());
}
#[test]
fn rogue_ex1_613() {
    let mut g = game();
    opener(&mut g);
    opener(&mut g);
    let m = play(&mut g, "EX1_613", None);
    assert_eq!(stats(&g, m), (6, 6));
    roundtrip(&g);
}
#[test]
fn rogue_new1_004() {
    let mut g = game();
    let x = body(&mut g, A, "CS2_182");
    let y = body(&mut g, B, "CS2_120");
    play(&mut g, "NEW1_004", None);
    assert_eq!(g.p(A).hand[0].id, x);
    assert_eq!(g.p(B).hand[0].id, y);
    assert!(g.p(A).board.is_empty() && g.p(B).board.is_empty());
}
#[test]
fn rogue_new1_005() {
    let mut g = game();
    let m = body(&mut g, B, "CS2_182");
    play(&mut g, "NEW1_005", None);
    assert!(g.locate(m).is_some());
    g.pm(A).mana = 10;
    play(&mut g, "NEW1_005", min(m));
    assert_eq!(g.p(B).hand[0].id, m);
}
#[test]
fn rogue_new1_006() {
    let mut g = game();
    play(&mut g, "NEW1_006", None);
    assert_eq!(g.p(A).hand.len(), 1);
    play(&mut g, "NEW1_006", None);
    assert_eq!((g.p(A).hand.len(), g.p(A).fatigue), (2, 1));
}
#[test]
fn rogue_new1_014() {
    let mut g = game();
    body(&mut g, A, "CS2_182");
    let m = g.p(A).board[0].card.id;
    play(&mut g, "NEW1_014", min(m));
    end(&mut g);
    end(&mut g);
    assert!(g.p(A).board[0].stealth);
    roundtrip(&g);
}
