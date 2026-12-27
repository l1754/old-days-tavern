//! Legal replay setup; native UI supplies the subsequent four operations.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("output required")?);
    let catalog = Arc::new(game_content::tgt_watcher()?);
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_045", "EX1_045", "EX1_058", "EX1_058", "CS2_103", "CS2_103", "EX1_050", "EX1_050",
            "EX1_396", "EX1_396", "CS2_203", "CS2_203",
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
    for seed in 0..2048 {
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
        for _ in 0..75 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let v = g.observe(actor);
            let watcher = v.players[0].board.iter().find(|m| m.card_id.0 == "EX1_045");
            if actor == PlayerId::One
                && v.players[0].mana == 10
                && v.players[0].board.len() == 2
                && watcher.is_some_and(|m| {
                    m.granted_taunt && m.granted_charge && !m.summoned_this_turn && !m.can_attack
                })
                && ["EX1_050", "EX1_396", "CS2_203"]
                    .iter()
                    .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(
                    &output.join("watcher-coldlight.tavern.json"),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!("Prepared seed{seed}, {} legal steps", replay.steps.len());
                return Ok(());
            }
            let desired = if actor != PlayerId::One {
                None
            } else if watcher.is_none() {
                Some(("EX1_045", None, Some(0)))
            } else if !watcher.unwrap().granted_taunt {
                Some(("EX1_058", None, Some(1)))
            } else if !watcher.unwrap().granted_charge {
                Some((
                    "CS2_103",
                    Some(Target::Minion(watcher.unwrap().handle)),
                    None,
                ))
            } else {
                None
            };
            let action = desired.and_then(|(id,t,p)|v.legal_actions.iter().find(|a| matches!(a.action,Action::PlayCard{card,target,position, ..} if target==t && position==p && v.hand.iter().any(|c|c.handle==card&&c.card_id.0==id)))).map(|a| a.action.clone()).unwrap_or(Action::EndTurn);
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded legal Watcher/Coldlight setup".into())
}
