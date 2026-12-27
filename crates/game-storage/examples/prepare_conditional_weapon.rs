//! Legal preparation only; the desktop run creates actual evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("output directory required")?);
    let catalog = Arc::new(game_content::tgt_corsair()?);
    let classes = [Class::Warrior; 2];
    let decks = [0, 1].map(|side| {
        let wanted: &[&str] = if side == 0 {
            &[
                "CS2_146", "CS2_146", "NEW1_025", "NEW1_025", "EX1_402", "EX1_402", "CS2_106",
                "CS2_106",
            ]
        } else {
            &["FP1_021", "FP1_021", "CS2_231", "CS2_231"]
        };
        let mut d: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for c in game_engine::deck_rules(&catalog, classes[side])
            .unwrap()
            .choices
        {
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
        for _ in 0..100 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let v = g.observe(actor);
            let player = &v.players[actor.index()];
            if actor == PlayerId::One
                && player.mana == 10
                && player.hero_attacks_used == 0
                && v.players.iter().all(|p| {
                    p.board.len() == 1 && p.weapon.as_ref().is_some_and(|w| w.durability == 1)
                })
                && ["CS2_146", "NEW1_025"]
                    .iter()
                    .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(
                    &output.join("conditional-weapon.tavern.json"),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!("Prepared seed{seed} {} steps", replay.steps.len());
                return Ok(());
            }
            let wanted = if player.board.is_empty() {
                if actor == PlayerId::One {
                    "EX1_402"
                } else {
                    "CS2_231"
                }
            } else if player.weapon.is_none() {
                if actor == PlayerId::One {
                    "CS2_106"
                } else {
                    "FP1_021"
                }
            } else {
                ""
            };
            let action=if player.weapon.as_ref().is_some_and(|w|w.durability==2){v.legal_actions.iter().find(|a|matches!(a.action,Action::Attack{attacker:Target::Hero(p),defender:Target::Hero(q)}if p==actor&&q==actor.other())).map(|a|a.action.clone())}else{None}.or_else(||v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|a.action.clone())).unwrap_or(Action::EndTurn);
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded legal conditional weapon preparation".into())
}
