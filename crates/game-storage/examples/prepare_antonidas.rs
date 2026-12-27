//! Legal replay prefix for native fixed spell generation and full-hand checks.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("output required")?);
    let content = Arc::new(game_content::tgt_antonidas()?);
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = if class == Class::Mage {
            [
                "EX1_559", "CS2_027", "CS2_027", "EX1_277", "EX1_277", "CS2_031", "CS2_031",
                "CS2_029", "CS2_029",
            ]
            .into_iter()
            .map(Into::into)
            .collect()
        } else {
            vec![]
        };
        for c in game_engine::deck_rules(&content, class).unwrap().choices {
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
        let mut g = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&g, config)?;
        for p in PlayerId::ALL {
            replay.apply_and_record(&mut g, p, Action::Mulligan { cards: vec![] })?;
        }
        for _ in 0..80 {
            if g.outcome().is_some() {
                break;
            }
            let p = g.active_player();
            let v = g.observe(p);
            if p == PlayerId::One
                && v.players[0].mana >= 7
                && v.players[0].board.iter().any(|m| m.card_id.0 == "EX1_559")
                && ["CS2_027", "EX1_277", "CS2_031"]
                    .iter()
                    .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
                && v.hand.len() == 10
            {
                save(
                    &out.join("antonidas.tavern.json"),
                    &replay,
                    FileKind::Save,
                    content.clone(),
                )?;
                println!(
                    "Prepared seed{seed},{} legal steps,{} held Fireballs",
                    replay.steps.len(),
                    v.hand.iter().filter(|c| c.card_id.0 == "CS2_029").count()
                );
                return Ok(());
            }
            let antonidas = if p == PlayerId::One
                && !v.players[0].board.iter().any(|m| m.card_id.0 == "EX1_559")
            {
                v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,position:Some(0),..}if v.hand.iter().any(|c|c.handle==card && c.card_id.0=="EX1_559")))
            } else {
                None
            };
            replay.apply_and_record(
                &mut g,
                p,
                antonidas
                    .map(|a| a.action.clone())
                    .unwrap_or(Action::EndTurn),
            )?;
        }
    }
    Err("no bounded legal native Antonidas setup".into())
}
