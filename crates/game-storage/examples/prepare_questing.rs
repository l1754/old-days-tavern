//! Legal preparation only; desktop export supplies actual evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("output directory required")?);
    let catalog = Arc::new(game_content::tgt_questing()?);
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_044", "EX1_044", "CS2_231", "CS2_231", "CS2_106", "CS2_106", "EX1_607", "EX1_607",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
    });
    for seed in 0..512 {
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
        for _ in 0..90 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let v = g.observe(actor);
            if actor == PlayerId::One
                && v.players[0].mana == 10
                && v.players[0].board.len() == 1
                && ["EX1_044", "CS2_231", "CS2_106", "EX1_607"]
                    .iter()
                    .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(
                    &output.join("questing.tavern.json"),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!("Prepared seed{seed} {} steps", replay.steps.len());
                return Ok(());
            }
            let action = if actor == PlayerId::One && v.players[0].board.is_empty() {
                v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_044"))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded legal Questing setup".into())
}
