//! Legal recorded prefix for a combined native Warsong/Commanding Shout check.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("output required")?);
    let content = Arc::new(game_content::tgt_commanding_shout()?);
    let classes = [Class::Warrior; 2];
    let rules = game_engine::deck_rules(&content, Class::Warrior)?;
    let decks = classes.map(|_| {
        let mut d: Vec<CardId> = [
            "EX1_084", "EX1_084", "EX1_007", "EX1_007", "NEW1_036", "NEW1_036", "CS2_231",
            "CS2_231", "CS2_196", "CS2_196", "CS2_200", "CS2_200",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in &rules.choices {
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
        let mut g = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&g, config)?;
        for p in PlayerId::ALL {
            replay.apply_and_record(&mut g, p, Action::Mulligan { cards: vec![] })?;
        }
        for _ in 0..100 {
            if g.outcome().is_some() {
                break;
            }
            let p = g.active_player();
            let v = g.observe(p);
            if p == PlayerId::One
                && v.players[0].mana >= 5
                && ["NEW1_036", "CS2_231", "CS2_196"]
                    .iter()
                    .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
                && ["EX1_084", "EX1_007"].iter().all(|id| {
                    v.players[0]
                        .board
                        .iter()
                        .any(|m| m.card_id.0 == *id && !m.summoned_this_turn)
                })
                && v.players[0].board.len() == 2
                && v.players[1]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "CS2_200" && m.health == 7)
            {
                save(
                    &output.join("commanding-warsong.tavern.json"),
                    &replay,
                    FileKind::Save,
                    content.clone(),
                )?;
                println!("Prepared seed{seed},{} legal steps", replay.steps.len());
                return Ok(());
            }
            let desired = if p == PlayerId::One {
                ["EX1_084", "EX1_007"]
                    .into_iter()
                    .find(|id| !v.players[0].board.iter().any(|m| m.card_id.0 == *id))
            } else if !v.players[1].board.iter().any(|m| m.card_id.0 == "CS2_200") {
                Some("CS2_200")
            } else {
                None
            };
            let action=desired.and_then(|id|v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,position:Some(at),..}if usize::from(at)==v.players[p.index()].board.len() && v.hand.iter().any(|c|c.handle==card && c.card_id.0==id)))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn);
            replay.apply_and_record(&mut g, p, action)?;
        }
    }
    Err("no bounded legal commanding/warSong native setup".into())
}
