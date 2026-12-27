//! Legal preparation, not actual desktop evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("output directory required")?);
    let catalog = Arc::new(game_content::tgt_bloodsail_raider()?);
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "NEW1_018", "NEW1_018", "CS2_226", "CS2_226", "EX1_411", "EX1_411", "CS2_231",
            "CS2_231",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                deck.push(c.card_id.clone());
            }
        }
        deck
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
        for _ in 0..100 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let v = g.observe(actor);
            if actor == PlayerId::One
                && v.players[0].mana == 10
                && v.players[0].board.len() == 2
                && v.players[1].board.len() == 1
                && v.players[0].weapon.as_ref().is_some_and(|w| w.attack == 7)
                && ["NEW1_018", "CS2_226"]
                    .iter()
                    .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(
                    &output.join("self-battlecry-stats.tavern.json"),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!("Prepared seed{seed} {} steps", replay.steps.len());
                return Ok(());
            }
            let target_count = if actor == PlayerId::One { 2 } else { 1 };
            let wanted = if v.players[actor.index()].board.len() < target_count {
                "CS2_231"
            } else if actor == PlayerId::One && v.players[0].weapon.is_none() {
                "EX1_411"
            } else {
                ""
            };
            let action=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn);
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded preparation".into())
}
