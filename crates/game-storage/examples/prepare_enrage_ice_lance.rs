//! Prepare two legal-action-only checkpoints; these are not desktop evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass output directory")?);
    let content = Arc::new(game_content::tgt_ice_lance()?);
    for warrior in [true, false] {
        let classes = if warrior {
            [Class::Warrior, Class::Mage]
        } else {
            [Class::Mage, Class::Warrior]
        };
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &[
                    "EX1_414", "EX1_393", "EX1_393", "EX1_607", "EX1_607", "EX1_011", "EX1_011",
                ]
            } else {
                &["CS2_031", "CS2_031", "CS2_231", "CS2_231"]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&content, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let mut saved = false;
        for seed in 0..512 {
            let config = GameConfig {
                seed,
                classes,
                decks: decks.clone(),
            };
            let mut g = Game::new(content.clone(), config.clone())?;
            let mut replay = FullReplay::new(&g, config)?;
            for actor in PlayerId::ALL {
                replay.apply_and_record(&mut g, actor, Action::Mulligan { cards: vec![] })?;
            }
            for _ in 0..110 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let own = g.observe(PlayerId::One);
                let other = g.observe(PlayerId::Two);
                let ready = if warrior {
                    own.players[0].mana == 10
                        && own.players[0]
                            .board
                            .iter()
                            .any(|m| m.card_id.0 == "EX1_393" && m.can_attack && m.health == 3)
                        && other.players[1]
                            .board
                            .iter()
                            .any(|m| m.card_id.0 == "CS2_231")
                        && ["EX1_414", "EX1_607", "EX1_011"]
                            .iter()
                            .all(|id| own.hand.iter().any(|c| c.card_id.0 == *id))
                } else {
                    own.players[0].mana >= 2
                        && own.hand.iter().filter(|c| c.card_id.0 == "CS2_031").count() == 2
                        && own.players[1]
                            .board
                            .iter()
                            .any(|m| m.card_id.0 == "EX1_414" && m.health == 9 && !m.frozen)
                };
                if actor == PlayerId::One && ready {
                    let name = if warrior {
                        "warrior-enrage.tavern.json"
                    } else {
                        "mage-ice-lance.tavern.json"
                    };
                    save(&output.join(name), &replay, FileKind::Save, content.clone())?;
                    println!(
                        "Prepared {name}: seed {seed}, {} accepted actions",
                        replay.steps.len()
                    );
                    saved = true;
                    break;
                }
                let desired = if warrior {
                    if actor == PlayerId::One {
                        Some("EX1_393")
                    } else {
                        Some("CS2_231")
                    }
                } else if actor == PlayerId::Two {
                    Some("EX1_414")
                } else {
                    None
                };
                let action=desired.filter(|id|!view.players[actor.index()].board.iter().any(|m|m.card_id.0==*id)).and_then(|id|view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card && c.card_id.0==id))).map(|a|a.action.clone())).unwrap_or(Action::EndTurn);
                replay.apply_and_record(&mut g, actor, action)?;
            }
            if saved {
                break;
            }
        }
        if !saved {
            return Err("No bounded legal enrage/Ice Lance checkpoint".into());
        }
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| run().map_err(|e| e.to_string()))?
        .join()
        .expect("checkpoint worker")
        .map_err(Into::into)
}
