//! Native QA starts from accepted actions only, never an injected board.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerEvent, PlayerId, PlayerObservation};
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
    let content = Arc::new(game_content::tgt_spell_trigger()?);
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
            let has_wyrm = view.players[0]
                .board
                .iter()
                .any(|m| m.card_id.0 == "NEW1_012");
            if actor == PlayerId::One && has_wyrm {
                if let Some(action) = play(&view, "CS2_027") {
                    save(&output, &replay, FileKind::Save, content.clone())?;
                    let result = replay.apply_and_record(&mut game, actor, action)?;
                    let after = game.observe(actor);
                    assert_eq!(
                        after.players[0]
                            .board
                            .iter()
                            .find(|m| m.card_id.0 == "NEW1_012")
                            .unwrap()
                            .attack,
                        2
                    );
                    assert_eq!(
                        after.players[0]
                            .board
                            .iter()
                            .filter(|m| m.card_id.0 == "CS2_mirror")
                            .count(),
                        2
                    );
                    let gain = result
                        .events
                        .iter()
                        .position(|e| matches!(e, PlayerEvent::AttackGained { .. }))
                        .unwrap();
                    let summon = result
                        .events
                        .iter()
                        .position(|e| matches!(e, PlayerEvent::Summoned { .. }))
                        .unwrap();
                    assert!(gain < summon);
                    assert_eq!(
                        replay.replay(content.clone())?.full_information_digest(),
                        game.full_information_digest()
                    );
                    println!(
                        "Prepared spell trigger: seed {seed}, {} accepted actions",
                        replay.steps.len() - 1
                    );
                    return Ok(());
                }
            }
            let action = if view.phase == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::One && !has_wyrm {
                play(&view, "NEW1_012").unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded spell trigger checkpoint".into())
}
