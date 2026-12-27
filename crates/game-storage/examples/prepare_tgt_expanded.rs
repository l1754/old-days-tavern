//! Public-action checkpoint: protected Taunt -> Kodo death -> discounted Drake.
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
    let content = Arc::new(game_content::tgt_expanded()?);
    let classes = [Class::Mage, Class::Warrior];
    let opponent = [
        "GVG_091", "AT_102", "CS2_182", "CS2_200", "CS2_186", "CS2_201", "CS2_213", "GVG_044",
        "GVG_070", "GVG_071", "CS2_197", "CS2_150", "EX1_028", "CS2_161", "BRM_025",
    ];
    let decks = [
        game_content::fixed_deck_for(&content.identity().release_id, Class::Mage)?,
        opponent
            .into_iter()
            .flat_map(|id| [id.into(), id.into()])
            .collect(),
    ];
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
            let enemy = &view.players[actor.other().index()];
            let eligible: Vec<_> = enemy.board.iter().filter(|m| m.attack <= 2).collect();
            if actor == PlayerId::One
                && view.phase == Phase::Playing
                && own.mana == 10
                && own.board.len() <= 5
                && view.minions_died_this_turn == 0
                && eligible.len() == 1
                && eligible[0].card_id.0 == "GVG_091"
                && eligible[0].taunt
                && eligible[0].elusive
                && own.board.iter().any(|m| m.can_attack)
                && ["CS2_029", "NEW1_041", "BRM_025"]
                    .iter()
                    .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(&output, &replay, FileKind::Save, content.clone())?;
                println!(
                    "Prepared TGT expanded checkpoint: {} accepted actions",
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
                            && ["CS2_029", "NEW1_041", "BRM_025"].contains(&c.card_id.0.as_str())
                        {
                            return false;
                        }
                        if actor == PlayerId::Two
                            && c.card_id.0 == "GVG_091"
                            && own.board.iter().any(|m| m.card_id.0 == "GVG_091")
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
    Err("No suitable checkpoint within explicit search limit".into())
}
