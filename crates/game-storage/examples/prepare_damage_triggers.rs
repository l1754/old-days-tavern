//! Prepare a desktop checkpoint using only accepted public actions.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass checkpoint path")?);
    let content = Arc::new(game_content::tgt_damage_triggers()?);
    let classes = [Class::Warrior, Class::Mage];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for seed in 0..512 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config)?;
        for _ in 0..45 {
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
            if game.phase() == Phase::Playing
                && actor == PlayerId::One
                && view.players[0].mana >= 6
                && ["EX1_402", "EX1_604", "EX1_400"]
                    .iter()
                    .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                for id in ["EX1_402", "EX1_604", "EX1_400"] {
                    let view = game.observe(actor);
                    let card = view.hand.iter().find(|c| c.card_id.0 == id).unwrap().handle;
                    let action = view
                        .legal_actions
                        .iter()
                        .find(|a| matches!(a.action, Action::PlayCard {card: c, ..} if c == card))
                        .unwrap()
                        .action
                        .clone();
                    replay.apply_and_record(&mut game, actor, action)?;
                }
                let after = game.observe(actor);
                assert_eq!(after.players[0].armor, 2);
                assert_eq!(
                    after.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == "EX1_604")
                        .unwrap()
                        .attack,
                    4
                );
                assert_eq!(
                    replay.replay(content.clone())?.full_information_digest(),
                    game.full_information_digest()
                );
                println!(
                    "Prepared damage triggers: seed {seed}, {} pre-checkpoint steps",
                    replay.steps.len() - 3
                );
                return Ok(());
            }
            let action = if game.phase() == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded damage trigger checkpoint".into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| run().map_err(|e| e.to_string()))?
        .join()
        .expect("checkpoint worker")
        .map_err(Into::into)
}
