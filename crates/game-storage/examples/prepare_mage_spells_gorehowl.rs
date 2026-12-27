//! Legal-action preparation only; actual desktop validation is separate.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass output directory")?);
    let catalog = Arc::new(game_content::tgt_gorehowl()?);
    for weapon in [false, true] {
        let classes = if weapon {
            [Class::Warrior, Class::Mage]
        } else {
            [Class::Mage, Class::Warrior]
        };
        let decks = classes.map(|class| {
            let wanted: &[&str] = match (weapon, class) {
                (true, Class::Warrior) => &["EX1_411", "EX1_411"],
                (true, _) => &[
                    "CS2_027", "CS2_027", "EX1_405", "EX1_405", "FP1_007", "FP1_007",
                ],
                (false, Class::Mage) => &[
                    "EX1_275", "EX1_275", "EX1_277", "EX1_277", "CS2_142", "CS2_142",
                ],
                _ => &["CS2_200", "CS2_200", "CS2_182", "CS2_182"],
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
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
            let mut g = Game::new(catalog.clone(), config.clone())?;
            let mut replay = FullReplay::new(&g, config)?;
            for actor in PlayerId::ALL {
                replay.apply_and_record(&mut g, actor, Action::Mulligan { cards: vec![] })?;
            }
            let mut equipped = false;
            for _ in 0..180 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let own = &view.players[0];
                let attack = view.legal_actions.iter().find(|a| {
                    matches!(
                        a.action,
                        Action::Attack {
                            attacker: Target::Hero(_),
                            defender: Target::Minion(_)
                        }
                    )
                });
                let ready = actor == PlayerId::One
                    && if weapon {
                        own.weapon.as_ref().is_some_and(|w| w.attack == 1)
                            && own.hero_attacks_used == 0
                            && own.armor >= 10
                            && attack.is_some()
                    } else {
                        own.mana == 10
                            && own.board.iter().any(|m| m.card_id.0 == "CS2_142")
                            && view.players[1].board.len() == 3
                            && ["EX1_275", "EX1_277"]
                                .iter()
                                .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
                    };
                if ready {
                    let name = if weapon {
                        "gorehowl-one.tavern.json"
                    } else {
                        "mage-spells.tavern.json"
                    };
                    save(&output.join(name), &replay, FileKind::Save, catalog.clone())?;
                    println!(
                        "Prepared {name}: seed {seed}, {} legal actions",
                        replay.steps.len()
                    );
                    saved = true;
                    break;
                }
                let wanted: &[&str] = if weapon {
                    if actor == PlayerId::One {
                        if equipped {
                            &[]
                        } else {
                            &["EX1_411"]
                        }
                    } else {
                        &["CS2_027", "EX1_405", "FP1_007"]
                    }
                } else if actor == PlayerId::One {
                    if own.board.is_empty() {
                        &["CS2_142"]
                    } else {
                        &[]
                    }
                } else if view.players[1].board.len() < 3 {
                    &["CS2_200", "CS2_182"]
                } else {
                    &[]
                };
                let play = view.legal_actions.iter().find(|a| matches!(a.action, Action::PlayCard { card, .. } if view.hand.iter().any(|c| c.handle == card && wanted.contains(&c.card_id.0.as_str()))));
                let power = if weapon && actor == PlayerId::One {
                    view.legal_actions
                        .iter()
                        .find(|a| matches!(a.action, Action::UseHeroPower { .. }))
                } else {
                    None
                };
                let chosen = if weapon && actor == PlayerId::One {
                    power.or(attack).or(play)
                } else {
                    play
                };
                let action = chosen.map(|a| a.action.clone()).unwrap_or(Action::EndTurn);
                if weapon && actor == PlayerId::One && matches!(action, Action::PlayCard { .. }) {
                    equipped = true;
                }
                replay.apply_and_record(&mut g, actor, action)?;
            }
            if saved {
                break;
            }
        }
        if !saved {
            return Err("No bounded legal checkpoint".into());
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
