//! Generate a real-action checkpoint for Flamestrike -> discounted Drake/Breath desktop QA.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::{Action, CardKind, Class, EffectOp, Phase, PlayerId, Target};
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Pass a QA save output path")?,
    );
    let content = Arc::new(game_content::brm_slice()?);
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
            let own = &view.players[actor.index()];
            let kills = view.players[actor.other().index()]
                .board
                .iter()
                .filter(|m| !m.divine_shield && m.health <= 4 + i32::from(own.spell_damage))
                .count();
            if actor == PlayerId::One
                && view.phase == Phase::Playing
                && own.mana == 10
                && own.board.len() < 7
                && view.minions_died_this_turn == 0
                && kills >= 4
                && ["CS2_032", "BRM_025", "BRM_003"]
                    .iter()
                    .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared BRM checkpoint: {} accepted actions, {} publicly lethal minions",
                    replay.steps.len(),
                    kills
                );
                return Ok(());
            }
            let action = view
                .legal_actions
                .iter()
                .find(|a| match &a.action {
                    Action::Mulligan { .. } => true,
                    Action::PlayCard { card, target, .. } => {
                        let c = view.hand.iter().find(|c| c.handle == *card).unwrap();
                        let def = content.card(&c.card_id).unwrap();
                        if actor == PlayerId::One
                            && ["CS2_032", "BRM_025", "BRM_003"].contains(&c.card_id.0.as_str())
                        {
                            return false;
                        }
                        let limit = if actor == PlayerId::One { 6 } else { 7 };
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
    Err("No suitable checkpoint within the explicit search limit".into())
}
