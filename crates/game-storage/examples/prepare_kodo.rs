//! Development QA fixture: only public engine actions; never edits authoritative state.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Pass a QA save output path")?,
    );
    let content = Arc::new(game_content::classic_random_destroy()?);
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
        for _ in 0..1000 {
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
            let kodo = view.hand.iter().find(|c| c.card_id.0 == "NEW1_041");
            if actor == PlayerId::One
                && view.phase == Phase::Playing
                && view.players[1]
                    .board
                    .iter()
                    .filter(|m| m.attack <= 2)
                    .count()
                    >= 2
                && kodo.is_some_and(|c| {
                    view.legal_actions
                        .iter()
                        .any(|a| matches!(a.action,Action::PlayCard { card,.. } if card==c.handle))
                })
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared legal QA checkpoint: {} accepted actions; {} candidates",
                    replay.steps.len(),
                    view.players[1]
                        .board
                        .iter()
                        .filter(|m| m.attack <= 2)
                        .count()
                );
                return Ok(());
            }
            let action = view
                .legal_actions
                .into_iter()
                .find(|a| !matches!(a.action, Action::Concede))
                .ok_or("No legal continuation")?
                .action;
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No suitable legal checkpoint found within the explicit search limit".into())
}
