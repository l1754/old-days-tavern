//! Public-action checkpoint: two ready Cobras into one Sunwalker, then discounted Drake.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, CardId, Class, Phase, PlayerId};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_poisonous()?);
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for id in &mut decks[1] {
        if id.0 == "EX1_283" {
            *id = CardId::from("EX1_032");
        }
    }
    for seed in 0..128 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config)?;
        for _ in 0..180 {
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
            if actor == PlayerId::One
                && view.phase == Phase::Playing
                && view.players[0].mana >= 3
                && view.players[0]
                    .board
                    .iter()
                    .filter(|m| m.card_id.0 == "EX1_170" && m.poisonous && m.can_attack)
                    .count()
                    == 2
                && view.players[1]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "EX1_032" && m.divine_shield && m.health == 5)
                && view.hand.iter().any(|c| c.card_id.0 == "BRM_025")
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared poisonous checkpoint: {} accepted actions",
                    replay.steps.len()
                );
                return Ok(());
            }
            let desired = if actor == PlayerId::One {
                "EX1_170"
            } else {
                "EX1_032"
            };
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else {
                view.legal_actions
                    .iter()
                    .find(|a| match a.action {
                        Action::PlayCard { card, .. } => view
                            .hand
                            .iter()
                            .any(|c| c.handle == card && c.card_id.0 == desired),
                        _ => false,
                    })
                    .map_or(Action::EndTurn, |a| a.action.clone())
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded poisonous checkpoint found".into())
}
