//! Legal replay preparation; these files are not actual desktop evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn prepare(output: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Arc::new(game_content::tgt_group_heal()?);
    let classes = [Class::Warrior; 2];
    let decks = [0, 1].map(|side| {
        let wanted: &[&str] = if side == 0 {
            &[
                "EX1_399", "EX1_399", "EX1_393", "EX1_393", "EX1_607", "EX1_607", "DS1_055",
                "DS1_055",
            ]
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
            let bodies = &view.players[0].board;
            let ready = ["EX1_399", "EX1_393"].iter().all(|id| {
                bodies
                    .iter()
                    .any(|m| m.card_id.0 == *id && i64::from(m.health) < i64::from(m.max_health))
            }) && view.hand.iter().any(|c| c.card_id.0 == "DS1_055");
            if actor == PlayerId::One && view.players[0].mana == 10 && ready {
                let name = "group-heal";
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
            let action = if actor == PlayerId::One {
                view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Minion(h)),..} if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_607") && bodies.iter().any(|m|m.handle==h && ["EX1_393","EX1_399"].contains(&m.card_id.0.as_str()) && i64::from(m.health)==i64::from(m.max_health))))
                .or_else(||view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&["EX1_393","EX1_399"].contains(&c.card_id.0.as_str())&&!bodies.iter().any(|m|m.card_id==c.card_id)))))
                .map(|a|a.action.clone()).unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded legal preparation".into())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass output directory")?);
    prepare(&output)
}
