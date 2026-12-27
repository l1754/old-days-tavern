//! Public actions only: Sylvanas Windrunner faces Sneed's Old Shredder.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_control()?);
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
        for _ in 0..200 {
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
                let sylvanas = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_016");
                let shredder = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "GVG_114");
                if let (Some(sylvanas), Some(shredder)) = (sylvanas, shredder) {
                    let ready = view.players[0].board.len() == 1
                        && view.players[1].board.len() == 1
                        && view.minions_died_this_turn == 0
                        && view.players[0].health == 30
                        && view.players[1].health == 30
                        && sylvanas.can_attack
                        && view.legal_actions.iter().any(|a| {
                            matches!(
                                &a.action,
                                Action::Attack { attacker, defender }
                                    if *attacker == Target::Minion(sylvanas.handle)
                                        && *defender == Target::Minion(shredder.handle)
                            )
                        });
                    if ready {
                        save(&output, &replay, FileKind::Save, content.clone())?;
                        println!(
                            "Prepared control checkpoint: {} accepted actions",
                            replay.steps.len()
                        );
                        return Ok(());
                    }
                }
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::One {
                if view.players[0]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "EX1_016")
                {
                    Action::EndTurn
                } else {
                    play_of(&view, "EX1_016").unwrap_or(Action::EndTurn)
                }
            } else if view.players[1]
                .board
                .iter()
                .any(|m| m.card_id.0 == "GVG_114")
            {
                Action::EndTurn
            } else {
                play_of(&view, "GVG_114").unwrap_or(Action::EndTurn)
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded control checkpoint found".into())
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
