//! Public actions only: Stalagg and Feugen face Maexxna.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_pair()?);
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
                let stalagg = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_014");
                let feugen = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_015");
                let maexxna = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_010");
                if let (Some(stalagg), Some(feugen), Some(maexxna)) = (stalagg, feugen, maexxna) {
                    let attack = |attacker: &game_model::MinionView| {
                        view.legal_actions.iter().any(|a| {
                            matches!(
                                &a.action,
                                Action::Attack { attacker: from, defender }
                                    if *from == Target::Minion(attacker.handle)
                                        && *defender == Target::Minion(maexxna.handle)
                            )
                        })
                    };
                    let ready = view.players[0].board.len() == 2
                        && view.players[1].board.len() == 1
                        && view.minions_died_this_turn == 0
                        && view.players[0].health == 30
                        && view.players[1].health == 30
                        && attack(stalagg)
                        && attack(feugen);
                    if ready {
                        save(&output, &replay, FileKind::Save, content.clone())?;
                        println!(
                            "Prepared pair checkpoint: {} accepted actions",
                            replay.steps.len()
                        );
                        return Ok(());
                    }
                }
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::One {
                if let Some(card) = ["FP1_014", "FP1_015"]
                    .into_iter()
                    .find_map(|id| play_of(&view, id))
                {
                    card
                } else {
                    Action::EndTurn
                }
            } else if view.players[1]
                .board
                .iter()
                .any(|m| m.card_id.0 == "FP1_010")
            {
                Action::EndTurn
            } else {
                play_of(&view, "FP1_010").unwrap_or(Action::EndTurn)
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded pair checkpoint found".into())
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
