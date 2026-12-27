//! Create Battle Rage's native checkpoint using accepted actions only.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, CardKind, Class, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass checkpoint path")?);
    let content = Arc::new(game_content::tgt_battle_rage()?);
    let classes = [Class::Warrior, Class::Mage];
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
        for _ in 0..100 {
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
            let player = &view.players[0];
            let count = usize::from(player.health < 30)
                + player
                    .board
                    .iter()
                    .filter(|m| m.health < i32::try_from(m.max_health).unwrap())
                    .count();
            let play_rage = view.legal_actions.iter().find_map(|a| match a.action {
                Action::PlayCard { card, .. }
                    if view
                        .hand
                        .iter()
                        .any(|c| c.handle == card && c.card_id.0 == "EX1_392") =>
                {
                    Some(a.action.clone())
                }
                _ => None,
            });
            if actor == PlayerId::One
                && game.phase() == Phase::Playing
                && count >= 2
                && view.hand.len() < 9
            {
                if let Some(action) = play_rage {
                    save(&output, &replay, FileKind::Save, content.clone())?;
                    replay.apply_and_record(&mut game, actor, action)?;
                    let after = game.observe(actor);
                    assert_eq!(after.players[0].deck_count, player.deck_count - count);
                    assert_eq!(after.hand.len(), view.hand.len() - 1 + count);
                    assert_eq!(
                        replay.replay(content.clone())?.full_information_digest(),
                        game.full_information_digest()
                    );
                    println!("Prepared battle rage: seed {seed}, {} accepted actions, draw count {count}",replay.steps.len()-1);
                    return Ok(());
                }
            }
            let action = if game.phase() == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else if actor == PlayerId::One && player.board.len() < 2 {
                view.legal_actions
                    .iter()
                    .find_map(|a| match a.action {
                        Action::PlayCard {
                            card,
                            position: Some(0),
                            ..
                        } if view.hand.iter().any(|c| {
                            c.handle == card
                                && content
                                    .card(&c.card_id)
                                    .is_some_and(|d| d.kind == CardKind::Minion && d.health > 1)
                        }) =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or(Action::EndTurn)
            } else if actor == PlayerId::Two {
                let target = if player.health == 30 {
                    Some(Target::Hero(PlayerId::One))
                } else {
                    player
                        .board
                        .iter()
                        .find(|m| m.health > 1 && m.health == i32::try_from(m.max_health).unwrap())
                        .map(|m| Target::Minion(m.handle))
                };
                view.legal_actions.iter().find(|a| matches!(a.action,Action::UseHeroPower {target:t} if target.is_some() && t==target)).map(|a| a.action.clone()).unwrap_or(Action::EndTurn)
            } else {
                Action::EndTurn
            };
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No Battle Rage checkpoint".into())
}
