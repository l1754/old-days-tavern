use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_thalnos().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Mage {
            &["EX1_012", "CS2_025", "CS2_029"]
        } else {
            &["CS2_182", "CS2_231"]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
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
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn spell(g: &mut Game, id: &str, target: Option<Target>) -> Transition {
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    )
}
#[test]
fn thalnos_adds_spellpower_then_death_draws_one_and_removes_spellpower() {
    let mut g = setup(1);
    let id = minion(&mut g, PlayerId::One, "EX1_012");
    minion(&mut g, PlayerId::Two, "CS2_182");
    assert_eq!(g.spell_damage(PlayerId::One), 1);
    spell(&mut g, "CS2_025", None);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 2);
    let before = g.p(PlayerId::One).deck.len();
    let target = Some(Target::Minion(g.handle(PlayerId::One, id)));
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target });
    assert_eq!(g.spell_damage(PlayerId::One), 0);
    assert_eq!(g.p(PlayerId::One).deck.len(), before - 1);
    spell(&mut g, "CS2_029", Some(Target::Hero(PlayerId::Two)));
    assert_eq!(g.p(PlayerId::Two).health, 24);
}
#[test]
fn silence_disables_both_abilities_and_death_draw_still_uses_fatigue_when_not_silenced() {
    for silent in [false, true] {
        let mut g = setup(2);
        let id = minion(&mut g, PlayerId::One, "EX1_012");
        let mut e = vec![];
        if silent {
            g.effects(
                PlayerId::One,
                &[EffectOp::Silence],
                Some(InternalTarget::Minion(id)),
                false,
                None,
                &mut e,
            );
        }
        g.pm(PlayerId::One).deck.clear();
        g.checkpoint_with_destroyed(&mut e, &[id]);
        assert_eq!(g.p(PlayerId::One).health, if silent { 30 } else { 29 });
        assert_eq!(g.p(PlayerId::One).fatigue, if silent { 0 } else { 1 });
        assert_eq!(g.spell_damage(PlayerId::One), 0);
    }
}
#[test]
fn both_random_pools_can_generate_thalnos_with_abilities_and_old_catalog_has_no_card() {
    assert!(game_content::tgt_shattered_sun()
        .unwrap()
        .card(&"EX1_012".into())
        .is_none());
    for (cost, rarity) in [(Some(2), None), (None, Some(Rarity::Legendary))] {
        let mut seen = false;
        for seed in 0..128 {
            let mut g = setup(seed);
            let mut e = vec![];
            g.summon_random(PlayerId::One, cost, rarity, 0, &mut e);
            if g.p(PlayerId::One).board[0].card.card.0 == "EX1_012" {
                assert_eq!(g.spell_damage(PlayerId::One), 1);
                let before = g.p(PlayerId::One).deck.len();
                let id = g.p(PlayerId::One).board[0].card.id;
                g.checkpoint_with_destroyed(&mut e, &[id]);
                assert_eq!(g.p(PlayerId::One).deck.len(), before - 1);
                seen = true;
                break;
            }
        }
        assert!(seen);
    }
}
#[test]
fn legendary_construction_limit_remains_one_without_limiting_generated_bodies() {
    let g = setup(3);
    for class in [Class::Mage, Class::Warrior] {
        assert_eq!(
            deck_rules(&g.content, class)
                .unwrap()
                .choices
                .iter()
                .find(|c| c.card_id.0 == "EX1_012")
                .unwrap()
                .max_copies,
            1
        );
    }
    let mut config = GameConfig {
        seed: 1,
        classes: [Class::Mage, Class::Warrior],
        decks: [
            game_content::fixed_deck_for(&g.content.identity().release_id, Class::Mage).unwrap(),
            game_content::fixed_deck_for(&g.content.identity().release_id, Class::Warrior).unwrap(),
        ],
    };
    let i = config.decks[0]
        .iter()
        .position(|id| id.0 != "EX1_012")
        .unwrap();
    config.decks[0][i] = "EX1_012".into();
    assert!(Game::new(g.content.clone(), config).is_err());
}
