//! Legal setup; the native debug UI casts twice, attacks once, and ends the turn.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("output required")?);
    let catalog = Arc::new(game_content::tgt_heroic_strike()?);
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = vec!["CS2_105".into(), "CS2_105".into()];
        for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
    });
    for seed in 0..256 {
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
        for _ in 0..50 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let v = g.observe(actor);
            if actor == PlayerId::One
                && v.players[0].mana == 10
                && v.hand.iter().filter(|c| c.card_id.0 == "CS2_105").count() == 2
            {
                save(
                    &output.join("heroic-strike.tavern.json"),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!("Prepared seed{seed}, {} steps", replay.steps.len());
                return Ok(());
            }
            replay.apply_and_record(&mut g, actor, Action::EndTurn)?;
        }
    }
    Err("No bounded legal Heroic Strike setup".into())
}
