//! Public-action-only checkpoints for native Mirror Image and Execute QA.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, PlayerObservation};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn play(view: &PlayerObservation, id: &str) -> Option<Action> {
    view.legal_actions.iter().find_map(|a| match a.action {
        Action::PlayCard { card, .. }
            if view
                .hand
                .iter()
                .any(|c| c.handle == card && c.card_id.0 == id) =>
        {
            Some(a.action.clone())
        }
        _ => None,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass an output path")?);
    let mode = std::env::args().nth(2).ok_or("Pass mirror or execute")?;
    if !["mirror", "execute"].contains(&mode.as_str()) {
        return Err("Unknown scenario".into());
    }
    let content = Arc::new(game_content::tgt_class_spells()?);
    let classes = if mode == "mirror" {
        [Class::Mage, Class::Warrior]
    } else {
        [Class::Warrior, Class::Mage]
    };
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    for seed in 0..256 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config)?;
        for _ in 0..100 {
            if game.phase() == Phase::Finished {
                break;
            }
            let actor = if game.phase() == Phase::Mulligan {
                PlayerId::ALL
                    .into_iter()
                    .find(|&p| {
                        game.legal_actions(p)
                            .iter()
                            .any(|a| matches!(a.action, Action::Mulligan { .. }))
                    })
                    .unwrap()
            } else {
                game.active_player()
            };
            let view = game.observe(actor);
            let spell = if mode == "mirror" {
                "CS2_027"
            } else {
                "CS2_108"
            };
            if actor == PlayerId::One && view.phase == Phase::Playing {
                if let Some(action) = play(&view, spell) {
                    save(&output, &replay, FileKind::Save, content.clone())?;
                    let enemy_count = view.players[1].board.len();
                    replay.apply_and_record(&mut game, actor, action)?;
                    let after = game.observe(actor);
                    if mode == "mirror" {
                        assert_eq!(after.players[0].board.len(), 2);
                        assert!(after.players[0]
                            .board
                            .iter()
                            .all(|m| m.card_id.0 == "CS2_mirror" && m.taunt && m.health == 2));
                    } else {
                        assert!(after.minions_died_this_turn > view.minions_died_this_turn);
                        assert!(enemy_count > 0);
                    }
                    assert_eq!(
                        replay.replay(content.clone())?.full_information_digest(),
                        game.full_information_digest()
                    );
                    println!(
                        "Prepared {mode}: seed {seed}, {} accepted actions",
                        replay.steps.len() - 1
                    );
                    return Ok(());
                }
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if mode == "execute"
                && actor == PlayerId::One
                && !view.players[1].board.is_empty()
            {
                play(&view, "EX1_400").unwrap_or(Action::EndTurn)
            } else if mode == "execute"
                && actor == PlayerId::Two
                && view.players[1].board.is_empty()
            {
                view.legal_actions
                    .iter()
                    .find_map(|a| match a.action {
                        Action::PlayCard {
                            card,
                            position: Some(_),
                            ..
                        } if view.hand.iter().any(|c| {
                            c.handle == card
                                && content
                                    .card(&c.card_id)
                                    .is_some_and(|d| d.health >= 2 && d.deathrattle.is_empty())
                        }) =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded class spell checkpoint".into())
}
