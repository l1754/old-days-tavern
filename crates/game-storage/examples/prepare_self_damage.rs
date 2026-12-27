//! Legal replay preparation; these files are not actual desktop evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn prepare(output: &std::path::Path, removals: bool) -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Arc::new(game_content::tgt_gurubashi()?);
    let classes = [Class::Warrior; 2];
    let decks = [0, 1].map(|side| {
        let wanted: &[&str] = if side == 0 {
            if removals {
                &[
                    "EX1_399", "EX1_399", "EX1_607", "EX1_607", "CS2_117", "CS2_117", "CS2_203",
                    "CS2_203",
                ]
            } else {
                &[
                    "EX1_007", "EX1_007", "EX1_607", "EX1_607", "CS2_117", "CS2_117", "CS2_203",
                    "CS2_203",
                ]
            }
        } else {
            &[]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for c in game_engine::deck_rules(&catalog, classes[side])
            .unwrap()
            .choices
        {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                deck.push(c.card_id.clone());
            }
        }
        deck
    });
    for seed in 0..1024 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut g = Game::new(catalog.clone(), config.clone())?;
        let mut replay = FullReplay::new(&g, config)?;
        for actor in PlayerId::ALL {
            replay.apply_and_record(&mut g, actor, Action::Mulligan { cards: vec![] })?;
        }
        for _ in 0..80 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let view = g.observe(actor);
            let body = if removals { "EX1_399" } else { "EX1_007" };
            let ready = view.players.iter().all(|p| p.board.is_empty())
                && [body, "CS2_117", "CS2_203"]
                    .iter()
                    .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
                && view
                    .hand
                    .iter()
                    .filter(|c| c.card_id.0 == "EX1_607")
                    .count()
                    == 2;
            if actor == PlayerId::One && view.players[0].mana == 10 && ready {
                let name = if removals { "gurubashi" } else { "acolyte" };
                save(
                    &output.join(format!("{name}.tavern.json")),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!(
                    "Prepared {name}: seed{seed}, {} legal steps",
                    replay.steps.len()
                );
                return Ok(());
            }
            let action = Action::EndTurn;
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded legal preparation".into())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass output directory")?);
    prepare(&output, false)?;
    prepare(&output, true)
}
