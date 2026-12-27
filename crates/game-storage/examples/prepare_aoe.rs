//! Public actions only: a ready Explosive Sheep faces a Haunted Creeper, and an
//! Unstable Ghoul watches from the human side so the sweep chain stays visible.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_aoe()?);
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
                let sheep = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "GVG_076");
                let ghoul = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_024");
                let creeper = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_002");
                if let (Some(sheep), Some(ghoul), Some(creeper)) = (sheep, ghoul, creeper) {
                    let ready = view.players[0].board.len() == 2
                        && view.players[1].board.len() == 1
                        && view.players[0].weapon.is_none()
                        && view.players[1].weapon.is_none()
                        && view.minions_died_this_turn == 0
                        && sheep.can_attack
                        && !ghoul.can_attack
                        && view.legal_actions.iter().any(|a| {
                            matches!(
                                &a.action,
                                Action::Attack { attacker, defender }
                                    if *attacker == Target::Minion(sheep.handle)
                                        && *defender == Target::Minion(creeper.handle)
                            )
                        });
                    if ready {
                        save(&output, &replay, FileKind::Save, content.clone())?;
                        println!(
                            "Prepared deathrattle sweep checkpoint: {} accepted actions",
                            replay.steps.len()
                        );
                        return Ok(());
                    }
                }
            }
            let wanted = if actor == PlayerId::One {
                if view.players[0]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "GVG_076")
                {
                    "FP1_024"
                } else {
                    "GVG_076"
                }
            } else {
                "FP1_002"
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
    Err("No bounded deathrattle sweep checkpoint found".into())
}
