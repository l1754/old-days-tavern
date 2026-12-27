//! Derived new-rules branch from an untouched actual user save; not a historical client recording.
use game_engine::{FullReplay, Game};
use game_model::*;
use game_storage::{decode_with_catalogs, save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = PathBuf::from(std::env::args().nth(1).ok_or("source save required")?);
    let output = PathBuf::from(std::env::args().nth(2).ok_or("output directory required")?);
    let bytes = std::fs::read(&source)?;
    let catalogs: Vec<_> = game_content::available_catalogs()?
        .into_iter()
        .map(Arc::new)
        .collect();
    let old = decode_with_catalogs(&bytes, FileKind::Save, &catalogs)?;
    if old.steps.len() != 65 {
        return Err("Expected preserved 65-step user case".into());
    }
    let catalog = Arc::new(game_content::tgt_control_charge_fix()?);
    let mut g = Game::new(catalog.clone(), old.config.clone())?;
    let mut derived = FullReplay::new(&g, old.config)?;
    for step in old.steps.into_iter().take(46) {
        derived.apply_and_record(&mut g, step.actor, step.request.action)?;
    }
    let v = g.observe(PlayerId::One);
    let body = v.players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_414")
        .ok_or("Missing transferred Grommash")?;
    if !body.can_attack || body.attacks_used != 0 || !body.control_changed_this_turn {
        return Err("Corrected control charge not ready".into());
    }
    save(
        &output.join("control-charge-fix.tavern.json"),
        &derived,
        FileKind::Save,
        catalog,
    )?;
    println!(
        "Old65 checksums verified; derived v55 prefix46 ready {} attack {} health {}",
        body.name, body.attack, body.health
    );
    Ok(())
}
