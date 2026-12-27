//! Public actions only: opposing Axe spent to 1 durability, Harrison in hand.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_weapon_draw()?);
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
            if actor == PlayerId::One
                && view.phase == Phase::Playing
                && view.players[0].mana >= 5
                && view.players[0].deck_count >= 3
                && view.hand.iter().any(|c| c.card_id.0 == "EX1_558")
                && view.players[1]
                    .weapon
                    .as_ref()
                    .is_some_and(|w| w.durability == 1)
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared weapon-draw checkpoint: {} accepted actions",
                    replay.steps.len()
                );
                return Ok(());
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::Two {
                view.legal_actions
                    .iter()
                    .find(|a| match a.action {
                        Action::PlayCard { card, .. } => {
                            view.players[1].weapon.is_none()
                                && view
                                    .hand
                                    .iter()
                                    .any(|c| c.handle == card && c.card_id.0 == "CS2_106")
                        }
                        Action::Attack { attacker, defender } => {
                            matches!(attacker, Target::Hero(p) if p == actor)
                                && matches!(defender, Target::Hero(q) if q == actor.other())
                                && view.players[1]
                                    .weapon
                                    .as_ref()
                                    .is_some_and(|w| w.durability == 2)
                        }
                        _ => false,
                    })
                    .map_or(Action::EndTurn, |a| a.action.clone())
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded weapon-draw checkpoint found".into())
}
