//! Public actions only: Harvest Golem ready to trade into Sludge Belcher for P1.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_summon()?);
    let classes = [Class::Warrior; 2];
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
        for _ in 0..160 {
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
                let golem = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_556");
                let belcher = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_012");
                if let (Some(golem), Some(belcher)) = (golem, belcher) {
                    let ready = view.players[0].board.len() == 1
                        && view.players[1].board.len() == 1
                        && view.players[0].weapon.is_none()
                        && view.players[1].weapon.is_none()
                        && view.minions_died_this_turn == 0
                        && golem.can_attack
                        && golem.attacks_used == 0
                        && view.legal_actions.iter().any(|a| {
                            matches!(
                                &a.action,
                                Action::Attack { attacker, defender }
                                    if *attacker == Target::Minion(golem.handle)
                                        && *defender == Target::Minion(belcher.handle)
                            )
                        });
                    if ready {
                        save(&output, &replay, FileKind::Save, content.clone())?;
                        println!(
                            "Prepared summon checkpoint: {} accepted actions",
                            replay.steps.len()
                        );
                        return Ok(());
                    }
                }
            }
            let wanted = if actor == PlayerId::One {
                "EX1_556"
            } else {
                "FP1_012"
            };
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if view.players[actor.index()]
                .board
                .iter()
                .any(|m| m.card_id.0 == wanted)
            {
                Action::EndTurn
            } else {
                view.legal_actions
                    .iter()
                    .find(|a| match a.action {
                        Action::PlayCard { card, .. } => view
                            .hand
                            .iter()
                            .any(|c| c.handle == card && c.card_id.0 == wanted),
                        _ => false,
                    })
                    .map_or(Action::EndTurn, |a| a.action.clone())
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded summon checkpoint found".into())
}
