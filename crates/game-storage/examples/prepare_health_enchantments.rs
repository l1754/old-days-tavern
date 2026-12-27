//! Two legal-only preparation sequences; these are not native desktop evidence.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass output directory")?);
    let catalog = Arc::new(game_content::tgt_shattered_sun()?);
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &[
                "CS2_104", "CS2_104", "EX1_019", "EX1_019", "CS2_203", "CS2_203", "EX1_607",
                "EX1_607", "CS2_182", "CS2_182",
            ]
        } else {
            &["CS2_029", "CS2_029"]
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
    for low in [false, true] {
        let mut saved = false;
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
            let mut prepared = false;
            for _ in 0..160 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let own = g.observe(PlayerId::One);
                let body = own.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "CS2_182");
                let ready = actor == PlayerId::One
                    && own.players[0].mana == 10
                    && body.is_some_and(|m| m.attack == 6 && m.health == 4)
                    && ["CS2_104", "EX1_019", "CS2_203"]
                        .iter()
                        .all(|id| own.hand.iter().any(|c| c.card_id.0 == *id));
                if (!low && ready)
                    || (low
                        && prepared
                        && actor == PlayerId::One
                        && body.is_some_and(|m| m.health == 2 && m.max_health == 9)
                        && own.hand.iter().any(|c| c.card_id.0 == "CS2_203"))
                {
                    let name = if low {
                        "health-low.tavern.json"
                    } else {
                        "health-high.tavern.json"
                    };
                    save(&output.join(name), &replay, FileKind::Save, catalog.clone())?;
                    println!(
                        "Prepared {name}: seed {seed}, {} legal actions",
                        replay.steps.len()
                    );
                    saved = true;
                    break;
                }
                if low && ready {
                    prepared = true;
                }
                let wanted = if actor == PlayerId::One {
                    match body {
                        None => Some("CS2_182"),
                        Some(m) if m.health == 5 && m.max_health == 5 => Some("EX1_607"),
                        Some(m) if low && prepared && m.max_health == 5 => Some("CS2_104"),
                        Some(m) if low && prepared && m.max_health == 8 => Some("EX1_019"),
                        _ => None,
                    }
                } else if low
                    && prepared
                    && body.is_some_and(|m| m.health == 8 && m.max_health == 9)
                {
                    Some("CS2_029")
                } else {
                    None
                };
                let target = body.map(|m| {
                    if actor == PlayerId::One {
                        Target::Minion(m.handle)
                    } else {
                        let other = view.players[0]
                            .board
                            .iter()
                            .find(|m| m.card_id.0 == "CS2_182")
                            .unwrap();
                        Target::Minion(other.handle)
                    }
                });
                let action=wanted.and_then(|id|view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:chosen,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==id)&&(id=="CS2_182"||chosen==target))).map(|a|a.action.clone())).unwrap_or(Action::EndTurn);
                replay.apply_and_record(&mut g, actor, action)?;
            }
            if saved {
                break;
            }
        }
        if !saved {
            return Err("No bounded legal health checkpoint".into());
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
