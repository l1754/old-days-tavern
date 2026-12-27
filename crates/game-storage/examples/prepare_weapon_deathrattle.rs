//! Public actions only: Death's Bite is one swing from breaking while a Haunted
//! Creeper and the human's own Nerubian Egg sit on the board.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_weapon_deathrattle()?);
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
                let egg = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_007");
                let creeper = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_002");
                let axe = view.players[0]
                    .weapon
                    .as_ref()
                    .filter(|w| w.card_id.0 == "FP1_021" && w.durability == 1);
                if let (Some(egg), Some(creeper)) = (egg, creeper) {
                    let ready = axe.is_some()
                        && !egg.can_attack
                        && view.players[0].board.len() == 1
                        && view.players[1].board.len() == 1
                        && view.players[1].weapon.is_none()
                        && view.minions_died_this_turn == 0
                        && view.players[0].hero_attacks_used == 0
                        && view.legal_actions.iter().any(|a| {
                            matches!(
                                &a.action,
                                Action::Attack { attacker, defender }
                                    if *attacker == Target::Hero(PlayerId::One)
                                        && *defender == Target::Minion(creeper.handle)
                            )
                        });
                    if ready {
                        save(&output, &replay, FileKind::Save, content.clone())?;
                        println!(
                            "Prepared weapon deathrattle checkpoint: {} accepted actions",
                            replay.steps.len()
                        );
                        return Ok(());
                    }
                }
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::One {
                let has_weapon = view.players[0]
                    .weapon
                    .as_ref()
                    .is_some_and(|w| w.card_id.0 == "FP1_021");
                let has_egg = view.players[0]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "FP1_007");
                if !has_weapon {
                    play_of(&view, "FP1_021").unwrap_or(Action::EndTurn)
                } else if !has_egg {
                    play_of(&view, "FP1_007").unwrap_or(Action::EndTurn)
                } else if view.players[0]
                    .weapon
                    .as_ref()
                    .is_some_and(|w| w.durability > 1)
                    && view.players[0].hero_attacks_used == 0
                {
                    // Spend the first durability on the enemy hero so the saved
                    // position is exactly one swing away from breaking.
                    view.legal_actions
                        .iter()
                        .find(|a| {
                            matches!(
                                &a.action,
                                Action::Attack { attacker, defender }
                                    if *attacker == Target::Hero(PlayerId::One)
                                        && *defender == Target::Hero(PlayerId::Two)
                            )
                        })
                        .map_or(Action::EndTurn, |a| a.action.clone())
                } else {
                    Action::EndTurn
                }
            } else if view.players[1]
                .board
                .iter()
                .any(|m| m.card_id.0 == "FP1_002")
            {
                Action::EndTurn
            } else if view.players[0]
                .weapon
                .as_ref()
                .is_some_and(|w| w.card_id.0 == "FP1_021")
            {
                // Wait until the axe is equipped so the weapon enters play first
                // and its sweep resolves before the creeper's spiders hatch.
                play_of(&view, "FP1_002").unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded weapon deathrattle checkpoint found".into())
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
