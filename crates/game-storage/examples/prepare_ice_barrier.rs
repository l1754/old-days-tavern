//! A legal prefix; exported IPC checks remain separate from real mouse fixtures.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("output required")?);
    let content = Arc::new(game_content::tgt_ice_barrier()?);
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = vec![
            if class == Class::Mage {
                "EX1_289".into()
            } else {
                "CS2_106".into()
            };
            2
        ];
        for c in game_engine::deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                deck.push(c.card_id.clone());
            }
        }
        deck
    });
    for seed in 0..256 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut g = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&g, config)?;
        for p in PlayerId::ALL {
            replay.apply_and_record(&mut g, p, Action::Mulligan { cards: vec![] })?;
        }
        for _ in 0..32 {
            let actor = g.active_player();
            let view = g.observe(actor);
            if actor == PlayerId::One
                && view.players[0].mana >= 3
                && view.hand.iter().any(|c| c.card_id.0 == "EX1_289")
                && view.players[1].weapon.is_some()
            {
                save(
                    &out.join("quicksave.tavern.json"),
                    &replay,
                    FileKind::Save,
                    content.clone(),
                )?;
                println!("Prepared seed{seed},{} legal steps", replay.steps.len());
                return Ok(());
            }
            let equip = if actor == PlayerId::Two && view.players[1].weapon.is_none() {
                view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_106")))
            } else {
                None
            };
            replay.apply_and_record(
                &mut g,
                actor,
                equip.map(|a| a.action.clone()).unwrap_or(Action::EndTurn),
            )?;
        }
    }
    Err("no bounded legal Ice Barrier prefix".into())
}
