//! Public actions only: the Mage holds Polymorph while a Harvest Golem waits.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_polymorph()?);
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for seed in 0..256 {
        let cfg = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), cfg.clone())?;
        let mut replay = FullReplay::new(&game, cfg)?;
        for _ in 0..240 {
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
            if actor == PlayerId::One && view.phase == Phase::Playing {
                let golem = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_556");
                let spell = view.hand.iter().find(|c| c.card_id.0 == "CS2_022");
                if let (Some(golem), Some(spell)) = (golem, spell) {
                    let ready = view.players[0].board.is_empty()
                        && view.players[1].board.len() == 1
                        && view.minions_died_this_turn == 0
                        && view.players[0].mana >= 4
                        && view.legal_actions.iter().any(|a| {
                            matches!(
                                &a.action,
                                Action::PlayCard { card, target: Some(Target::Minion(handle)), .. }
                                    if *card == spell.handle && *handle == golem.handle
                            )
                        });
                    if ready {
                        save(&output, &replay, FileKind::Save, content.clone())?;
                        println!(
                            "Prepared polymorph checkpoint: {} accepted actions",
                            replay.steps.len()
                        );
                        return Ok(());
                    }
                }
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::Two {
                if view.players[1]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "EX1_556")
                {
                    Action::EndTurn
                } else {
                    play_of(&view, "EX1_556").unwrap_or(Action::EndTurn)
                }
            } else if view.players[0].mana >= 4
                && view.hand.iter().any(|c| c.card_id.0 == "CS2_022")
                && view.players[1].board.is_empty()
            {
                // Wait for the golem before spending the spell.
                Action::EndTurn
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded polymorph checkpoint found".into())
}

fn play_of(view: &game_model::PlayerObservation, id: &str) -> Option<Action> {
    view.legal_actions
        .iter()
        .find(|a| match &a.action {
            Action::PlayCard { card, .. } => view
                .hand
                .iter()
                .any(|c| c.handle == *card && c.card_id.0 == id),
            _ => false,
        })
        .map(|a| a.action.clone())
}
