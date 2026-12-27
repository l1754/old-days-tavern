//! Legal replay preparation; these files are not actual desktop evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn prepare(output: &std::path::Path, removals: bool) -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Arc::new(game_content::tgt_raging_worgen()?);
    let classes = if removals {
        [Class::Warrior; 2]
    } else {
        [Class::Warrior, Class::Mage]
    };
    let decks = [0, 1].map(|side| {
        let wanted: &[&str] = match (removals, side) {
            (false, 0) => &[
                "EX1_412", "EX1_412", "CS2_103", "CS2_103", "EX1_607", "EX1_607", "CS2_117",
                "CS2_117",
            ],
            (true, 0) => &[
                "EX1_002", "EX1_005", "EX1_005", "EX1_607", "EX1_607", "CS2_179", "CS2_179",
            ],
            (true, _) => &["FP1_012", "FP1_012"],
            _ => &[],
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
            let ready = if removals {
                view.players.iter().all(|p| p.board.len() == 1)
                    && ["EX1_002", "EX1_005"]
                        .iter()
                        .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
                    && view
                        .hand
                        .iter()
                        .filter(|c| c.card_id.0 == "EX1_607")
                        .count()
                        == 2
            } else {
                view.players.iter().all(|p| p.board.is_empty())
                    && ["EX1_412", "CS2_103", "EX1_607", "CS2_117"]
                        .iter()
                        .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
            };
            if actor == PlayerId::One && view.players[0].mana == 10 && ready {
                let name = if removals { "removals" } else { "worgen" };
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
            let action=if removals&&view.players[actor.index()].board.is_empty(){let wanted=if actor==PlayerId::One{"CS2_179"}else{"FP1_012"};view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|a.action.clone())}else{None}.unwrap_or(Action::EndTurn);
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
