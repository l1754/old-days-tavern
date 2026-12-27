//! Real legal replay prefix: exhaust Gorehowl to zero before native buff actions.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{save, FileKind};
use std::{path::PathBuf, sync::Arc};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = PathBuf::from(std::env::args().nth(1).ok_or("output required")?);
    let content = Arc::new(game_content::tgt_upgrade()?);
    let classes = [Class::Warrior; 2];
    let rules = game_engine::deck_rules(&content, Class::Warrior)?;
    let mut own: Vec<CardId> = ["EX1_411", "EX1_409", "EX1_409", "CS2_105", "CS2_105"]
        .into_iter()
        .map(Into::into)
        .collect();
    let mut other = vec![];
    for choice in &rules.choices {
        let c = content.card(&choice.card_id).unwrap();
        if c.kind == CardKind::Minion && c.attack <= 1 && c.health <= 4 && c.cost <= 4 {
            for _ in 0..choice.max_copies {
                if other.len() < 30 {
                    other.push(choice.card_id.clone());
                }
            }
        }
    }
    for d in [&mut own, &mut other] {
        for choice in &rules.choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == choice.card_id).count()
                    < usize::from(choice.max_copies)
            {
                d.push(choice.card_id.clone());
            }
        }
    }
    for seed in 0..2048 {
        let config = GameConfig {
            seed,
            classes,
            decks: [own.clone(), other.clone()],
        };
        let mut g = Game::new(content.clone(), config.clone())?;
        let mut replay = FullReplay::new(&g, config)?;
        for actor in PlayerId::ALL {
            replay.apply_and_record(&mut g, actor, Action::Mulligan { cards: vec![] })?;
        }
        for _ in 0..180 {
            if g.outcome().is_some() {
                break;
            }
            let actor = g.active_player();
            let v = g.observe(actor);
            if actor == PlayerId::One
                && v.players[0].weapon.as_ref().is_some_and(|w| {
                    w.card_id.0 == "EX1_411"
                        && w.attack == 0
                        && w.attack_deficit == 0
                        && w.upgrades == 0
                })
                && v.players[0].hero_attacks_used == 0
                && v.players[0].mana >= 4
                && v.hand.iter().filter(|c| c.card_id.0 == "EX1_409").count() == 2
                && v.hand.iter().any(|c| c.card_id.0 == "CS2_105")
                && v.players[1].board.iter().any(|m| !m.stealth)
            {
                save(
                    &output.join("upgrade-debt.tavern.json"),
                    &replay,
                    FileKind::Save,
                    content.clone(),
                )?;
                println!("Prepared seed{seed}, {} legal steps", replay.steps.len());
                return Ok(());
            }
            let action = if actor == PlayerId::One {
                let weapon = v.players[0].weapon.as_ref();
                let swing = v
                    .legal_actions
                    .iter()
                    .filter(|a| {
                        matches!(
                            a.action,
                            Action::Attack {
                                attacker: Target::Hero(PlayerId::One),
                                defender: Target::Minion(_)
                            }
                        )
                    })
                    .min_by_key(|a| {
                        if let Action::Attack {
                            defender: Target::Minion(h),
                            ..
                        } = a.action
                        {
                            v.players[1]
                                .board
                                .iter()
                                .find(|m| m.handle == h)
                                .unwrap()
                                .attack
                        } else {
                            0
                        }
                    });
                let gore=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_411")));
                let filler=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,position:Some(p),..}if usize::from(p)==v.players[0].board.len()&&v.hand.iter().any(|c|c.handle==card&&content.card(&c.card_id).unwrap().kind==CardKind::Minion)));
                if let Some(a) = gore.filter(|_| weapon.is_none()) {
                    a.action.clone()
                } else if let Some(a) = swing {
                    a.action.clone()
                } else if let Some(a) =
                    filler.filter(|_| v.hand.len() >= 8 && v.players[0].board.len() < 5)
                {
                    a.action.clone()
                } else if let Some(a) = v
                    .legal_actions
                    .iter()
                    .find(|a| matches!(a.action, Action::UseHeroPower { .. }))
                {
                    a.action.clone()
                } else {
                    Action::EndTurn
                }
            } else {
                v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,position:Some(p),..}if usize::from(p)==v.players[1].board.len()&&v.hand.iter().any(|c|c.handle==card&&content.card(&c.card_id).is_some_and(|d|d.kind==CardKind::Minion&&d.attack<=1&&d.health<=4)))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn)
            };
            replay.apply_and_record(&mut g, actor, action)?;
        }
    }
    Err("No bounded zero-Gorehowl legal setup".into())
}
