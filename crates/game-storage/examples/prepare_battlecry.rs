//! Public-action checkpoint for Nightblade -> Coin -> Frost Elemental on a protected target.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, CardKind, Class, EffectOp, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass a QA output path")?);
    let content = Arc::new(game_content::tgt_battlecry()?);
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
            let v = game.observe(actor);
            let own = &v.players[actor.index()];
            let enemy = &v.players[actor.other().index()];
            if actor == PlayerId::One
                && v.phase == Phase::Playing
                && own.mana == 10
                && own.board.len() <= 5
                && enemy.health + enemy.armor as i32 > 3
                && enemy
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "GVG_091" && m.elusive && !m.frozen)
                && ["EX1_593", "EX1_283", "GAME_005"]
                    .iter()
                    .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared battlecry checkpoint: {} accepted actions",
                    replay.steps.len()
                );
                return Ok(());
            }
            let action = v
                .legal_actions
                .iter()
                .find(|a| match &a.action {
                    Action::Mulligan { .. } => true,
                    Action::PlayCard { card, target, .. } => {
                        let c = v.hand.iter().find(|c| c.handle == *card).unwrap();
                        let def = content.card(&c.card_id).unwrap();
                        if actor == PlayerId::One
                            && ["EX1_593", "EX1_283", "GAME_005"].contains(&c.card_id.0.as_str())
                        {
                            return false;
                        }
                        let limit = if actor == PlayerId::One { 5 } else { 7 };
                        if def.kind == CardKind::Minion && own.board.len() >= limit {
                            return false;
                        }
                        if def
                            .effects
                            .iter()
                            .any(|e| matches!(e, EffectOp::DamageMinions { .. }))
                        {
                            return false;
                        }
                        target.is_none() || *target == Some(Target::Hero(actor.other()))
                    }
                    _ => false,
                })
                .or_else(|| {
                    v.legal_actions
                        .iter()
                        .find(|a| matches!(a.action, Action::EndTurn))
                })
                .ok_or("No legal continuation")?
                .action
                .clone();
            replay.apply_and_record(&mut game, actor, action)?;
        }
    }
    Err("No suitable checkpoint within explicit search limit".into())
}
