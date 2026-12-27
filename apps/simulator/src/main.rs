//! Small CLI harness, not a production AI agent or desktop UI.
mod batch;
mod bench;
mod match_validation;
mod matrix;
mod matrix_paladin;
mod matrix_priest;
mod matrix_shaman;
mod matrix_warlock;
mod soak;
mod verification;
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use std::{
    io::{self, Write},
    sync::Arc,
};

fn demo_action(view: &PlayerObservation) -> Action {
    if view.phase == Phase::Mulligan {
        return Action::Mulligan { cards: vec![] };
    }
    // Deliberately simple, observation-only smoke-test policy.
    view.legal_actions
        .iter()
        .find(|a| {
            matches!(
                a.action,
                Action::Attack {
                    defender: Target::Hero(_),
                    ..
                }
            )
        })
        .or_else(|| {
            view.legal_actions
                .iter()
                .find(|a| matches!(a.action, Action::Attack { .. }))
        })
        .or_else(|| {
            view.legal_actions.iter().find(|a| match &a.action {
                Action::PlayCard { card, target, .. } => view
                    .hand
                    .iter()
                    .find(|c| c.handle == *card)
                    .is_some_and(|c| {
                        c.card_id.0 != "CS2_029"
                            || *target == Some(Target::Hero(view.viewer.other()))
                    }),
                _ => false,
            })
        })
        .or_else(|| {
            view.legal_actions.iter().find(|a| match a.action {
                Action::UseHeroPower { target } => {
                    target.is_none() || target == Some(Target::Hero(view.viewer.other()))
                }
                _ => false,
            })
        })
        .map_or(Action::EndTurn, |a| a.action.clone())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let Some(mode @ ("plan-batch" | "matrix-batch" | "soak-batch")) =
        args.first().map(String::as_str)
    {
        return batch::run(mode, &args[1..]);
    }
    if args.first().is_some_and(|s| s == "bench") {
        return bench::run(&args[1..]);
    }
    if args.first().is_some_and(|s| s == "matrix-shaman") {
        return matrix_shaman::run(&args[1..]);
    }
    if args.first().is_some_and(|s| s == "matrix-warlock") {
        return matrix_warlock::run(&args[1..]);
    }
    if args.first().is_some_and(|s| s == "matrix-priest") {
        return matrix_priest::run(&args[1..]);
    }
    if args.first().is_some_and(|s| s == "matrix-paladin") {
        return matrix_paladin::run(&args[1..]);
    }
    if args.first().is_some_and(|s| s == "matrix") {
        return matrix::run(&args[1..]);
    }
    if args.first().is_some_and(|s| s == "soak") {
        return soak::run(&args[1..]);
    }
    let interactive =
        match args.first().map(String::as_str) {
            None | Some("demo") => false,
            Some("play") => true,
            _ => return Err(
                "Usage: simulator [plan-batch|matrix-batch|soak-batch|demo|play|bench|soak|matrix|matrix-paladin|matrix-priest|matrix-warlock|matrix-shaman] ..."
                    .into(),
            ),
        };
    if args.len() > 2 {
        return Err("Usage: simulator [demo|play] [seed: u64]".into());
    }
    let seed = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(4944);
    let content = Arc::new(game_content::classic_slice()?);
    let config = GameConfig {
        seed,
        classes: [Class::Mage, Class::Warrior],
        decks: [
            game_content::fixed_deck(Class::Mage)?,
            game_content::fixed_deck(Class::Warrior)?,
        ],
    };
    let mut game = Game::new(content.clone(), config.clone())?;
    let mut replay = FullReplay::new(&game, config)?;
    println!("Classic 1.0.0.4944 / partial card pool / Windows CLI");
    println!("{}", content.identity().content_digest);
    if interactive {
        println!("You: Player One (Mage). Opponent: observation-only demo policy. Choose an action number.");
    }
    for _ in 0..5000 {
        if game.outcome().is_some() {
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
        let action = if interactive && actor == PlayerId::One {
            println!(
                "\nTurn {} | {:?} | Mage HP {} armor {} / Warrior HP {} armor {} | mana {}/{}",
                view.turn,
                view.phase,
                view.players[0].health,
                view.players[0].armor,
                view.players[1].health,
                view.players[1].armor,
                view.players[0].mana,
                view.players[0].max_mana
            );
            for p in PlayerId::ALL {
                println!("{:?} board: {:?}", p, view.players[p.index()].board);
            }
            println!("Your hand: {:?}", view.hand);
            for a in &view.legal_actions {
                println!("{}: {:?}", a.action_id, a.action);
            }
            loop {
                print!("Action> ");
                io::stdout().flush()?;
                let mut line = String::new();
                if io::stdin().read_line(&mut line)? == 0 {
                    return Err("Input closed; match not completed".into());
                }
                if let Some(a) = line
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .and_then(|n| view.legal_actions.iter().find(|a| a.action_id == n))
                {
                    break a.action.clone();
                }
                println!("Enter a listed number.");
            }
        } else {
            demo_action(&view)
        };
        // Never print the opponent's private hand or private draw events in play mode.
        if !interactive || actor == PlayerId::One {
            println!("{} {:?}: {:?}", view.revision, actor, action);
        }
        replay.apply_and_record(&mut game, actor, action)?;
    }
    if game.outcome().is_none() {
        return Err("Demo step budget exceeded; no result fabricated".into());
    }
    let restored = replay.replay(content)?;
    if restored.full_information_digest() != game.full_information_digest() {
        return Err("Replay mismatch".into());
    }
    println!(
        "Result: {:?}; {} accepted actions; replay verified",
        game.outcome(),
        replay.steps.len()
    );
    Ok(())
}
