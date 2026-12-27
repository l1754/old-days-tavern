//! Prepare a replay using legal actions only; UI actions are recorded separately.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass output directory")?);
    let catalog = Arc::new(game_content::tgt_alexstrasza()?);
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Mage {
            &["EX1_012", "EX1_067", "EX1_561"]
        } else {
            &["EX1_020", "EX1_020"]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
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
        for _ in 0..70 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let view = g.observe(actor);
            if actor == PlayerId::One
                && view.players[0].mana == 10
                && view.players[0].board.is_empty()
                && view.players[1].board.len() == 1
                && ["EX1_012", "EX1_067", "EX1_561"]
                    .iter()
                    .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(
                    &output.join("alex-group.tavern.json"),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!("Prepared seed {seed}, {} legal actions", replay.steps.len());
                return Ok(());
            }
            let action=if actor==PlayerId::Two && view.players[1].board.is_empty(){view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card && c.card_id.0=="EX1_020"))).map(|a|a.action.clone())}else{None}.unwrap_or(Action::EndTurn);
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded legal checkpoint".into())
}
