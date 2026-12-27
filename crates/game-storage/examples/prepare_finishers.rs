//! Accepted-action checkpoints for native class-finisher QA.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().ok_or("Pass pyro or reaper")?;
    let output = PathBuf::from(args.next().ok_or("Pass output file")?);
    let (classes, id) = match mode.as_str() {
        "pyro" => ([Class::Mage, Class::Warrior], "EX1_279"),
        "reaper" => ([Class::Warrior, Class::Mage], "CS2_112"),
        _ => return Err("Unknown mode".into()),
    };
    let content = Arc::new(game_content::tgt_finishers()?);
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
        for _ in 0..70 {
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
            if actor == PlayerId::One && game.phase() == Phase::Playing {
                let action = view.legal_actions.iter().find_map(|a| match &a.action {
                    Action::PlayCard { card, target, .. }
                        if view
                            .hand
                            .iter()
                            .any(|c| c.handle == *card && c.card_id.0 == id)
                            && (mode == "reaper"
                                || *target == Some(Target::Hero(PlayerId::Two))) =>
                    {
                        Some(a.action.clone())
                    }
                    _ => None,
                });
                if let Some(action) = action {
                    save(&output, &replay, FileKind::Save, content.clone())?;
                    replay.apply_and_record(&mut game, actor, action)?;
                    let after = game.observe(actor);
                    if mode == "pyro" {
                        assert_eq!(after.players[1].health, view.players[1].health - 10);
                    } else {
                        let w = after.players[0].weapon.as_ref().unwrap();
                        assert_eq!((w.attack, w.durability), (5, 2));
                    }
                    assert_eq!(
                        replay.replay(content.clone())?.full_information_digest(),
                        game.full_information_digest()
                    );
                    println!(
                        "Prepared {mode}: seed {seed}, {} accepted actions",
                        replay.steps.len() - 1
                    );
                    return Ok(());
                }
            }
            let action = if game.phase() == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No bounded finisher checkpoint".into())
}
