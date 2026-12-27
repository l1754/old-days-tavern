//! Build a native Cleave checkpoint exclusively through legal actions.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Pass checkpoint output path")?,
    );
    let content = Arc::new(game_content::tgt_cleave()?);
    let classes = [Class::Warrior, Class::Mage];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for seed in 0..256 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config)?;
        for _ in 0..90 {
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
            let cleave = view.legal_actions.iter().find_map(|a| match a.action {
                Action::PlayCard { card, .. }
                    if view
                        .hand
                        .iter()
                        .any(|c| c.handle == card && c.card_id.0 == "CS2_114") =>
                {
                    Some(a.action.clone())
                }
                _ => None,
            });
            if actor == PlayerId::One && game.phase() == Phase::Playing {
                if let Some(action) = cleave {
                    save(&output, &replay, FileKind::Save, content.clone())?;
                    let health_before = view.players[1].board.iter().map(|m| m.health).sum::<i32>();
                    replay.apply_and_record(&mut game, actor, action)?;
                    assert!(
                        game.observe(actor).players[1]
                            .board
                            .iter()
                            .map(|m| m.health)
                            .sum::<i32>()
                            < health_before
                    );
                    assert_eq!(
                        replay.replay(content.clone())?.full_information_digest(),
                        game.full_information_digest()
                    );
                    println!(
                        "Prepared cleave: seed {seed}, {} accepted actions, {} enemy minions",
                        replay.steps.len() - 1,
                        view.players[1].board.len()
                    );
                    return Ok(());
                }
            }
            let action = if game.phase() == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::Two && view.players[1].board.len() < 3 {
                view.legal_actions
                    .iter()
                    .find_map(|a| match a.action {
                        Action::PlayCard { card, position, .. }
                            if position == Some(0)
                                || view
                                    .hand
                                    .iter()
                                    .any(|c| c.handle == card && c.card_id.0 == "CS2_027") =>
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
    Err("No bounded Cleave checkpoint".into())
}
