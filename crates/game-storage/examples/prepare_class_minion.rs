//! Accepted actions only: a mage can Fireball its own Sylvanas and steal a
//! warrior's Kor'kron Elite, exercising real cross-class board reconstruction.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Phase, PlayerId, PlayerObservation};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn play(view: &PlayerObservation, id: &str) -> Option<Action> {
    view.legal_actions
        .iter()
        .find_map(|action| match action.action {
            Action::PlayCard { card, .. }
                if view
                    .hand
                    .iter()
                    .any(|c| c.handle == card && c.card_id.0 == id) =>
            {
                Some(action.action.clone())
            }
            _ => None,
        })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_class_minion_v2()?);
    let classes = [game_model::Class::Mage, game_model::Class::Warrior];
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
        for _ in 0..120 {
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
            if game.phase() == Phase::Mulligan {
                replay.apply_and_record(&mut game, actor, Action::Mulligan { cards: vec![] })?;
                continue;
            }
            let sylvanas = view.players[0]
                .board
                .iter()
                .any(|m| m.card_id.0 == "EX1_016");
            let elite = view.players[1]
                .board
                .iter()
                .any(|m| m.card_id.0 == "NEW1_011");
            if actor == PlayerId::One && sylvanas && elite && play(&view, "CS2_029").is_some() {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared class-minion checkpoint: seed {seed}, {} accepted actions",
                    replay.steps.len()
                );
                return Ok(());
            }
            let action = if actor == PlayerId::One && !sylvanas {
                play(&view, "EX1_016").unwrap_or(Action::EndTurn)
            } else if actor == PlayerId::Two && sylvanas && !elite {
                play(&view, "NEW1_011").unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded class-minion checkpoint found".into())
}
