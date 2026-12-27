//! Bounded legal setup; actual desktop export is separate evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("output directory required")?);
    let catalog = Arc::new(game_content::tgt_giants()?);
    let classes = [Class::Mage; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_620", "EX1_620", "EX1_586", "EX1_586", "CS2_029", "CS2_029", "CS2_231", "CS2_231",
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
        let mut stage = 0;
        for _ in 0..90 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let v = g.observe(actor);
            if stage == 3 && actor == PlayerId::One && v.players[0].mana == 10 {
                save(
                    &output.join("giants.tavern.json"),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!("Prepared seed{seed} {} steps", replay.steps.len());
                return Ok(());
            }
            let desired = if actor == PlayerId::One {
                if stage == 0
                    && v.players[0].mana >= 8
                    && v.hand.iter().filter(|c| c.card_id.0 == "CS2_029").count() == 2
                    && ["EX1_620", "EX1_586", "CS2_231"]
                        .iter()
                        .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
                {
                    Some("CS2_231")
                } else if stage == 1 || stage == 2 {
                    Some("CS2_029")
                } else {
                    None
                }
            } else {
                None
            };
            let action=desired.and_then(|id|v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0==id)&&(id=="CS2_231"||target==Some(Target::Hero(PlayerId::One)))))).map(|a|{stage+=1;a.action.clone()}).unwrap_or(Action::EndTurn);
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded legal giant setup".into())
}
