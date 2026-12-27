//! Native QA starts from accepted actions only, never an injected board.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, PlayerObservation};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn play(view: &PlayerObservation, id: &str) -> Option<Action> {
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
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass QA output path")?);
    let content = Arc::new(game_content::tgt_water_elemental()?);
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for seed in 0..256 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config)?;
        for _ in 0..80 {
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
            let has_water = view.players[0]
                .board
                .iter()
                .any(|m| m.card_id.0 == "CS2_033");
            if actor == PlayerId::One && has_water {
                if let Some(action) = view.legal_actions.iter().find_map(|a| match &a.action {
                    Action::Attack {
                        attacker: game_model::Target::Minion(handle),
                        defender: game_model::Target::Hero(PlayerId::Two),
                    } if view.players[0]
                        .board
                        .iter()
                        .any(|m| m.handle == *handle && m.card_id.0 == "CS2_033") =>
                    {
                        Some(a.action.clone())
                    }
                    _ => None,
                }) {
                    save(&output, &replay, FileKind::Save, content.clone())?;
                    replay.apply_and_record(&mut game, actor, action)?;
                    let after = game.observe(actor);
                    assert!(after.players[1].frozen);
                    assert_eq!(
                        replay.replay(content.clone())?.full_information_digest(),
                        game.full_information_digest()
                    );
                    println!(
                        "Prepared water elemental: seed {seed}, {} accepted actions",
                        replay.steps.len() - 1
                    );
                    return Ok(());
                }
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::One && !has_water {
                play(&view, "CS2_033").unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded water elemental checkpoint".into())
}
