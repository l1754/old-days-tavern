//! Builds a desktop QA checkpoint using accepted actions, without state injection.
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
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_equip()?);
    let classes = [Class::Warrior; 2];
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
            let has_bite = view.players[0]
                .weapon
                .as_ref()
                .is_some_and(|w| w.card_id.0 == "FP1_021");
            if actor == PlayerId::One && has_bite && play(&view, "EX1_398").is_some() {
                save(&output, &replay, FileKind::Save, content.clone())?;
                // Verify the prepared action really exercises replacement and sweep.
                let action = play(&view, "EX1_398").unwrap();
                replay.apply_and_record(&mut game, actor, action)?;
                let after = game.observe(actor);
                assert_eq!(
                    after.players[0].weapon.as_ref().unwrap().card_id.0,
                    "EX1_398t"
                );
                assert_eq!(after.players[0].board[0].health, 2);
                assert_eq!(
                    replay.replay(content.clone())?.full_information_digest(),
                    game.full_information_digest()
                );
                println!(
                    "Prepared equip checkpoint: seed {seed}, {} accepted actions",
                    replay.steps.len() - 1
                );
                return Ok(());
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::One && !has_bite {
                play(&view, "FP1_021").unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded equip checkpoint found".into())
}
