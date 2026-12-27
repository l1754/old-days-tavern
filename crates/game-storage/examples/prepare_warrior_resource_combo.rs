//! Prepare one legal-action checkpoint covering three unreleased warrior batches.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass checkpoint path")?);
    let content = Arc::new(if std::env::args().any(|a| a == "--latest") {
        game_content::tgt_ice_lance()?
    } else {
        game_content::tgt_rage_buff()?
    });
    let classes = [Class::Warrior, Class::Mage];
    let spells = ["EX1_607", "EX1_603", "EX1_410", "EX1_391", "EX1_408"];
    let decks = classes.map(|class| {
        let wanted: Vec<&str> = if class == Class::Warrior {
            spells
                .into_iter()
                .chain(["EX1_604", "EX1_402"])
                .flat_map(|id| [id, id])
                .collect()
        } else {
            vec!["CS2_203", "CS2_203", "EX1_048", "EX1_048"]
        };
        let mut deck: Vec<CardId> = wanted.into_iter().map(Into::into).collect();
        for option in game_engine::deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == option.card_id).count()
                    < usize::from(option.max_copies)
            {
                deck.push(option.card_id.clone());
            }
        }
        deck
    });
    for seed in 0..256 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config)?;
        for _ in 0..180 {
            if game.phase() == Phase::Finished {
                break;
            }
            let actor = if game.phase() == Phase::Mulligan {
                PlayerId::ALL
                    .into_iter()
                    .find(|&p| {
                        game.legal_actions(p)
                            .iter()
                            .any(|a| matches!(a.action, Action::Mulligan { .. }))
                    })
                    .unwrap()
            } else {
                game.active_player()
            };
            let view = game.observe(actor);
            let own = &view.players[0];
            let berserker = own.board.iter().find(|m| m.card_id.0 == "EX1_604");
            let smith = own
                .board
                .iter()
                .find(|m| m.card_id.0 == "EX1_402" && m.health == 4);
            if actor == PlayerId::One
                && game.phase() == Phase::Playing
                && own.mana >= 9
                && own.health > 0
                && own.health <= 12
                && own.board.len() < 7
                && own.spell_damage == 0
                && own.deck_count > 0
                && berserker.is_some_and(|m| m.silenced && m.health == 4)
                && smith.is_some()
                && !view.players[1].board.is_empty()
                && spells
                    .iter()
                    .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!("Prepared warrior combo: seed {seed}, {} accepted actions, health {}, mana {}, armor {}", replay.steps.len(), own.health, own.mana, own.armor);
                return Ok(());
            }
            let action = if game.phase() == Phase::Mulligan {
                Some(Action::Mulligan { cards: vec![] })
            } else if actor == PlayerId::One {
                let desired = if berserker.is_none() {
                    Some("EX1_604")
                } else if smith.is_none() {
                    Some("EX1_402")
                } else {
                    None
                };
                let desired = desired.and_then(|id| {
                    view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard { card, .. }
                            if view
                                .hand
                                .iter()
                                .any(|c| c.handle == card && c.card_id.0 == id) =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                });
                desired.or_else(|| {
                    if view.hand.len() < 9 || own.board.len() >= 4 {
                        return None;
                    }
                    view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard {
                            card,
                            position: Some(_),
                            ..
                        } if view.hand.iter().any(|c| {
                            c.handle == card
                                && !["EX1_603", "EX1_604", "EX1_402"]
                                    .contains(&c.card_id.0.as_str())
                                && content.card(&c.card_id).is_some_and(|d| {
                                    d.kind == CardKind::Minion
                                        && d.cost <= 4
                                        && d.effects.is_empty()
                                        && d.spell_damage == 0
                                })
                        }) =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                })
            } else {
                let silence = berserker.filter(|m| !m.silenced).and_then(|body| {
                    view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard {
                            card,
                            target: Some(Target::Minion(handle)),
                            ..
                        } if handle == body.handle
                            && view.hand.iter().any(|c| {
                                c.handle == card
                                    && ["CS2_203", "EX1_048"].contains(&c.card_id.0.as_str())
                            }) =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                });
                silence.or_else(|| {
                    view.legal_actions
                        .iter()
                        .find(|a| {
                            matches!(
                                a.action,
                                Action::UseHeroPower {
                                    target: Some(Target::Hero(PlayerId::One))
                                }
                            )
                        })
                        .map(|a| a.action.clone())
                })
            };
            replay.apply_and_record(&mut game, actor, action.unwrap_or(Action::EndTurn))?;
        }
    }
    Err("No bounded warrior combo checkpoint".into())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| run().map_err(|e| e.to_string()))?
        .join()
        .expect("checkpoint worker")
        .map_err(Into::into)
}
