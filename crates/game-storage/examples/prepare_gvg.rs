//! Produce a targeted QA checkpoint entirely through accepted public actions.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Pass a QA save output path")?,
    );
    let content = Arc::new(game_content::gvg_slice()?);
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for seed in 0..128 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config)?;
        for _ in 0..500 {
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
            let own = &view.players[actor.index()].board;
            let enemy = &view.players[actor.other().index()].board;
            if actor == PlayerId::One && view.phase == Phase::Playing
                && own.iter().any(|m| m.card_id.0 == "GVG_081" && m.stealth && m.can_attack
                    && view.legal_actions.iter().any(|a| matches!(a.action, Action::Attack { attacker: Target::Minion(h), .. } if h == m.handle)))
                && enemy.iter().any(|m| m.card_id.0 == "GVG_081" && m.stealth)
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!("Prepared both-side GvG Stealth checkpoint: {} accepted actions", replay.steps.len());
                return Ok(());
            }
            // Preserve both Stalkers until the target state; do not inspect hidden zones.
            let action = view
                .legal_actions
                .iter()
                .find(|a| {
                    matches!(
                        &a.action,
                        Action::Mulligan { .. }
                            | Action::PlayCard { target: None, .. }
                            | Action::PlayCard {
                                target: Some(Target::Hero(_)),
                                ..
                            }
                    )
                })
                .or_else(|| {
                    view.legal_actions
                        .iter()
                        .find(|a| matches!(a.action, Action::EndTurn))
                })
                .ok_or("No legal continuation")?
                .action
                .clone();
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No suitable legal checkpoint found within the explicit search limit".into())
}
