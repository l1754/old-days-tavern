use super::*;
#[test]
fn both_projections_of_computer_turn_use_distinct_handles_and_private_draws() {
    let content = Arc::new(game_content::classic_slice().unwrap());
    let config = GameConfig {
        seed: 4944,
        classes: [Class::Mage, Class::Warrior],
        decks: [
            game_content::fixed_deck(Class::Mage).unwrap(),
            game_content::fixed_deck(Class::Warrior).unwrap(),
        ],
    };
    let mut g = Game::new(content, config).unwrap();
    for p in PlayerId::ALL {
        let revision = g.revision();
        g.apply_for_both(
            p,
            ActionRequest {
                expected_revision: revision,
                action: Action::Mulligan { cards: vec![] },
            },
        )
        .unwrap();
    }
    let actor = g.active_player();
    let revision = g.revision();
    let both = g
        .apply_for_both(
            actor,
            ActionRequest {
                expected_revision: revision,
                action: Action::EndTurn,
            },
        )
        .unwrap();
    for viewer in PlayerId::ALL {
        assert_eq!(both[viewer.index()].observation, g.observe(viewer));
        let visible = both[viewer.index()]
            .events
            .iter()
            .find_map(|e| {
                if let PlayerEvent::Drawn { card, .. } = e {
                    Some(card)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(visible.is_some(), viewer == actor.other());
    }
}
