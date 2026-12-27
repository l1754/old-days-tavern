//! Prepared source guard regression fixtures, not replay/opening-prefix claims.
use super::*;
fn forged(release: &str) -> Game {
    let mut g = fresh(release, [Class::Warrior; 2]);
    body(&mut g, ONE, "CS2_182");
    g.pm(ONE).board[0].temporary_attack_bonus = 31;
    g.refresh_handles();
    g
}
#[test]
fn shaman_temp_guard_v47_warriors_do_not_gain_sources_from_entire_catalog() {
    let g = forged("classic-4944-classes-v47");
    let v = g.observe(ONE);
    assert_eq!(v.players[0].board[0].temporary_attack_bonus, 31);
    assert!(
        reconstruct(&g, &v).is_err(),
        "catalog presence alone must not admit bonus31 without Shaman source"
    );
}
#[test]
fn shaman_temp_guard_reachable_sources_remain_revision_bounded() {
    let mut g = fresh("classic-4944-classes-v47", [Class::Shaman; 2]);
    body(&mut g, ONE, "CS2_182");
    g.pm(ONE).board[0].temporary_attack_bonus = 100_000;
    g.refresh_handles();
    assert!(reconstruct(&g, &g.observe(ONE)).is_err());
}
#[test]
fn shaman_temp_guard_v46_legacy_bound_stays_rejected() {
    let g = forged("classic-4944-classes-v46");
    assert!(reconstruct(&g, &g.observe(ONE)).is_err());
}
#[test]
fn shaman_temp_guard_reachable_rockbiter_bloodlust_and_mana_addict_stacks_roundtrip() {
    for (card, minion, n, bonus) in [
        ("CS2_045", "CS2_182", 11, 33),
        ("CS2_046", "CS2_182", 11, 33),
        ("CS2_045", "EX1_055", 11, 55),
    ] {
        let mut g = fresh("classic-4944-classes-v47", [Class::Shaman; 2]);
        let id = body(&mut g, ONE, minion);
        for _ in 0..n {
            refresh_mana(&mut g);
            play(
                &mut g,
                card,
                (card == "CS2_045").then_some(InternalTarget::Minion(id)),
            );
        }
        assert_eq!(g.p(ONE).board[0].temporary_attack_bonus, bonus);
        both_roundtrip(&g);
    }
    let mut g = fresh("classic-4944-classes-v47", [Class::Warrior; 2]);
    body(&mut g, ONE, "EX1_055");
    for _ in 0..15 {
        play(&mut g, "GAME_005", None);
    }
    assert_eq!(g.p(ONE).board[0].temporary_attack_bonus, 30);
    both_roundtrip(&g);
}
