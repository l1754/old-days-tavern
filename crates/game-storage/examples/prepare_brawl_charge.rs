//! Legal preparation only; actual clicks are recorded separately.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("Pass output directory")?);
    let catalog = Arc::new(game_content::tgt_charge_spell()?);
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "EX1_407", "EX1_407", "CS2_103", "CS2_103", "CS2_231", "CS2_231", "CS2_200", "CS2_200",
            "CS2_182", "CS2_182",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                deck.push(c.card_id.clone());
            }
        }
        deck
    });
    for seed in 0..512 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut g = Game::new(catalog.clone(), config.clone())?;
        let mut replay = FullReplay::new(&g, config)?;
        for actor in PlayerId::ALL {
            replay.apply_and_record(&mut g, actor, Action::Mulligan { cards: vec![] })?;
        }
        for _ in 0..100 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let view = g.observe(actor);
            if actor == PlayerId::One
                && view.players[0].mana == 10
                && view.players.iter().all(|p| p.board.len() == 2)
                && ["EX1_407", "CS2_103", "CS2_231"]
                    .iter()
                    .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
            {
                save(
                    &output.join("brawl-charge.tavern.json"),
                    &replay,
                    FileKind::Save,
                    catalog.clone(),
                )?;
                println!("Prepared seed {seed}, {} legal actions", replay.steps.len());
                return Ok(());
            }
            let action=if view.players[actor.index()].board.len()<2 {view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&["CS2_200","CS2_182"].contains(&c.card_id.0.as_str())))).map(|a|a.action.clone())}else{None}.unwrap_or(Action::EndTurn);
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded legal checkpoint".into())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| run().map_err(|e| e.to_string()))?
        .join()
        .expect("checkpoint worker")
        .map_err(Into::into)
}
