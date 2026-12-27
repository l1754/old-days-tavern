use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_blademaster().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "CS2_181", "EX1_007", "EX1_007", "EX1_402", "EX1_402", "EX1_604", "EX1_604", "EX1_400",
            "CS2_114", "CS2_231", "CS2_231", "EX1_008",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for option in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == option.card_id).count()
                    < usize::from(option.max_copies)
            {
                deck.push(option.card_id.clone());
            }
        }
        deck
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

#[test]
fn blademaster_damage_binds_played_source_at_every_position_and_reuses_triggers() {
    for position in 0..=4 {
        let mut g = setup();
        let mut e = Vec::new();
        for id in ["EX1_402", "EX1_604", "EX1_563", "EX1_007"] {
            let right = g.p(PlayerId::One).board.len();
            g.summon_token(PlayerId::One, &id.into(), right, &mut e);
        }
        g.pm(PlayerId::One).armor = 30;
        let card = hand(&mut g, PlayerId::One, "CS2_181");
        let before = g.observe(PlayerId::One);
        let n = g.p(PlayerId::One).deck.len();
        assert!(before.legal_actions.iter().any(|a|matches!(a.action,Action::PlayCard{card:c,position:Some(p),target:None, ..} if c==card&&p==position)));
        apply(
            &mut g,
            PlayerId::One,
            Action::PlayCard {
                card,
                target: None,
                position: Some(position),
                choice: None,
            },
        );
        let b = &g.p(PlayerId::One).board[usize::from(position)];
        assert_eq!(b.card.card.0, "CS2_181");
        assert_eq!(
            (g.minion_attack(b), g.minion_max_health(b), b.damage),
            (4, 7, 4)
        );
        assert_eq!(g.p(PlayerId::One).armor, 31);
        assert_eq!(
            g.p(PlayerId::One).deck.len(),
            n,
            "another minion's injury does not trigger Acolyte"
        );
        for m in &g.p(PlayerId::One).board {
            if m.card.card.0 != "CS2_181" {
                assert_eq!(m.damage, 0);
            }
            if m.card.card.0 == "EX1_604" {
                assert_eq!(g.minion_attack(m), 3);
            }
        }
    }
}
#[test]
fn blademaster_summon_transform_and_healing_do_not_repeat_battlecry() {
    let mut g = setup();
    let mut e = Vec::new();
    g.summon_token(PlayerId::One, &"CS2_181".into(), 0, &mut e);
    let id = g.p(PlayerId::One).board[0].card.id;
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    g.damage(InternalTarget::Minion(id), 4, None, &mut e);
    g.effects(
        PlayerId::One,
        &[EffectOp::HealFriendlyCharacters { amount: 2 }],
        None,
        false,
        None,
        &mut e,
    );
    assert_eq!(g.p(PlayerId::One).board[0].damage, 2);
    g.effects(
        PlayerId::One,
        &[EffectOp::HealFriendlyCharacters { amount: 2 }],
        None,
        false,
        None,
        &mut e,
    );
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    g.transform_minion(InternalTarget::Minion(id), &"CS2_181".into(), &mut e);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
}
#[test]
fn blademaster_invalid_target_and_old_rules_are_rejected() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "CS2_181");
    let before = g.state.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::One)),
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.state, before);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v46".into();
    let c =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "bad".into()).unwrap();
    let d = game_content::fixed_deck_for("classic-4944-blademaster-v1", Class::Warrior).unwrap();
    assert!(Game::new(
        Arc::new(c),
        GameConfig {
            seed: 1,
            classes: [Class::Warrior; 2],
            decks: [d.clone(), d]
        }
    )
    .is_err());
}

#[test]
fn self_damage_source_rejects_unimplemented_poison_and_freeze_damage_contexts() {
    let g = setup();
    let d = game_content::fixed_deck_for("classic-4944-blademaster-v1", Class::Warrior).unwrap();
    for keyword in [Keyword::Poisonous, Keyword::FreezeOnDamage] {
        let mut cards = g.content.cards().clone();
        cards
            .get_mut(&"CS2_181".into())
            .unwrap()
            .keywords
            .push(keyword);
        let c = ContentCatalog::checked_parts(
            g.content.manifest().clone(),
            cards,
            "unsupported-source".into(),
        )
        .unwrap();
        assert!(Game::new(
            Arc::new(c),
            GameConfig {
                seed: 1,
                classes: [Class::Warrior; 2],
                decks: [d.clone(), d.clone()]
            }
        )
        .is_err());
    }
}
