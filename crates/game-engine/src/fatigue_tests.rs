use super::*;
use crate::tests::{apply, begin};

fn exhausted(seed: u64) -> Game {
    let content = Arc::new(game_content::classic_slice().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|c| game_content::fixed_deck(c).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    for _ in 0..100 {
        if game.state.players.iter().all(|p| p.fatigue >= 2) {
            return game;
        }
        let actor = game.active_player();
        apply(&mut game, actor, Action::EndTurn);
    }
    panic!("did not reach fatigue checkpoint");
}

fn hidden(view: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: [vec![], vec![]],
        opponent_hand: game_content::fixed_deck(view.players[view.viewer.other().index()].class)
            .unwrap()
            .into_iter()
            .take(view.players[view.viewer.other().index()].hand_count)
            .collect(),
        simulation_seed: 999,
    }
}

#[test]
fn public_fatigue_and_hypothesis_follow_the_actual_next_fatigue_damage() {
    for seed in 0..4 {
        let mut actual = exhausted(seed);
        for _ in 0..2 {
            let actor = actual.active_player();
            let view = actual.observe(actor);
            let other_view = actual.observe(actor.other());
            for owner in PlayerId::ALL {
                assert_eq!(view.players[owner.index()].fatigue, actual.p(owner).fatigue);
                assert_eq!(
                    view.players[owner.index()].fatigue,
                    other_view.players[owner.index()].fatigue
                );
            }
            let before = actual.full_information_digest();
            let mut simulation =
                Game::from_hypothesis(actual.content.clone(), &view, hidden(&view)).unwrap();
            assert_eq!(simulation.observe(actor), view);
            assert_eq!(actual.full_information_digest(), before);
            let health = view.players[actor.index()].health;
            let next_damage = view.players[actor.index()].fatigue + 1;
            for _ in 0..2 {
                let current = actual.active_player();
                apply(&mut actual, current, Action::EndTurn);
                apply(&mut simulation, current, Action::EndTurn);
            }
            assert_eq!(actual.observe(actor), simulation.observe(actor));
            assert_eq!(actual.p(actor).health, health - next_damage as i32);
            let current = actual.active_player();
            apply(&mut actual, current, Action::EndTurn);
        }
    }
}

#[test]
fn legacy_observations_default_to_zero_and_out_of_range_public_fatigue_is_rejected() {
    let game = exhausted(1);
    let mut view = game.observe(game.active_player());
    let mut value = serde_json::to_value(&view.players[0]).unwrap();
    value.as_object_mut().unwrap().remove("fatigue");
    let old: PlayerView = serde_json::from_value(value).unwrap();
    assert_eq!(old.fatigue, 0);
    view.players[0].fatigue = 1001;
    let before = game.full_information_digest();
    assert!(Game::from_hypothesis(game.content.clone(), &view, hidden(&view)).is_err());
    assert_eq!(game.full_information_digest(), before);
}
