//! Public actions only: a reproducible desktop test of spell/power versus battlecry targets.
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
    let content = Arc::new(game_content::naxx_slice()?);
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for id in &mut decks[0] {
        if id.0 == "EX1_010" {
            *id = "CS2_189".into();
        }
    }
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
            if actor == PlayerId::One
                && view.phase == Phase::Playing
                && own.mana >= 9
                && own.board.len() <= 5
                && ["CS2_029", "CS2_203", "CS2_189"]
                    .iter()
                    .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
                && own
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "NEW1_023" && m.elusive && m.can_attack)
                && view.players[1]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "FP1_008" && m.elusive && m.health >= 2)
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared Naxx target-protection checkpoint: {} accepted actions",
                    replay.steps.len()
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
                            && ["CS2_029", "CS2_203", "CS2_189"].contains(&c.card_id.0.as_str())
                        {
                            return false;
                        }
                        if def.kind == CardKind::Minion && own.board.len() >= 5 {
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
    Err("No suitable legal checkpoint within the explicit search limit".into())
}
