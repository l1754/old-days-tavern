//! Reach both singleton legendaries, two Fireballs and an Owl through public actions.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, CardId, Class, Phase, PlayerId};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_legendary()?);
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for id in &mut decks[1] {
        if id.0 == "EX1_170" {
            *id = CardId::from("CS2_200");
        }
    }
    for seed in 0..512 {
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
                    .find(|p| {
                        game.legal_actions(*p)
                            .iter()
                            .any(|a| matches!(a.action, Action::Mulligan { .. }))
                    })
                    .unwrap()
            } else {
                game.active_player()
            };
            let view = game.observe(actor);
            if actor == PlayerId::One
                && view.phase == Phase::Playing
                && view.players[0].mana == 10
                && view.players[0].spell_damage == 5
                && view.players[0].board.iter().any(|m| {
                    m.card_id.0 == "FP1_010" && m.poisonous && m.can_attack && m.health == 8
                })
                && view.players[1]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "CS2_200" && m.health == 7)
                && view.players[1].health == 30
                && view.players[1].armor == 0
                && view
                    .hand
                    .iter()
                    .filter(|c| c.card_id.0 == "CS2_029")
                    .count()
                    == 2
                && view.hand.iter().any(|c| c.card_id.0 == "CS2_203")
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared legendary checkpoint: {} accepted actions",
                    replay.steps.len()
                );
                return Ok(());
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else {
                view.legal_actions
                    .iter()
                    .find(|a| match a.action {
                        Action::PlayCard { card, .. } => view.hand.iter().any(|c| {
                            c.handle == card
                                && if actor == PlayerId::One {
                                    ["EX1_563", "FP1_010"].contains(&c.card_id.0.as_str())
                                        || (view.hand.len() >= 9
                                            && ["CS2_026", "GAME_005"]
                                                .contains(&c.card_id.0.as_str()))
                                } else {
                                    c.card_id.0 == "CS2_200"
                                }
                        }),
                        _ => false,
                    })
                    .map_or(Action::EndTurn, |a| a.action.clone())
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded legendary checkpoint found".into())
}
