//! Reach an empty-deck Arcane Intellect checkpoint using accepted public actions only.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_battlecry()?);
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for seed in 0..128 {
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
                    .find(|p| {
                        game.legal_actions(*p)
                            .iter()
                            .any(|a| matches!(a.action, Action::Mulligan { .. }))
                    })
                    .unwrap()
            } else {
                game.active_player()
            };
            let view = game.observe(actor);
            let own = &view.players[actor.index()];
            if actor == PlayerId::One
                && view.phase == Phase::Playing
                && own.deck_count == 0
                && own.fatigue == 2
                && own.health > 7
                && view.hand.iter().any(|c| c.card_id.0 == "CS2_023")
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared fatigue checkpoint: {} accepted actions, fatigue {}, health {}",
                    replay.steps.len(),
                    own.fatigue,
                    own.health
                );
                return Ok(());
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded public-action checkpoint found".into())
}
