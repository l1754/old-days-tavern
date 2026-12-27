//! Random-legal-action soak: all nine classes, full replay verification.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use std::sync::Arc;

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
}

// Catalog lookup validates the release before this roster is used. All classes
// series releases provide nine hero powers; future content must not silently
// fall back to a two-class soak because a version whitelist was not updated.
fn playable_classes(release: &str) -> Vec<Class> {
    if release == super::matrix_shaman::RELEASE {
        super::matrix_shaman::CLASSES.to_vec()
    } else if release.starts_with("classic-4944-classes-v") {
        Class::ALL.to_vec()
    } else {
        vec![Class::Mage, Class::Warrior]
    }
}

fn deck_for(
    catalog: &ContentCatalog,
    release: &str,
    class: Class,
) -> Result<Vec<CardId>, Box<dyn std::error::Error>> {
    if release == super::matrix_shaman::RELEASE {
        super::matrix_shaman::deck_for(catalog, class)
    } else {
        Ok(game_content::fixed_deck_for(release, class)?)
    }
}

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    run_with_plan(args, None)
}

pub(super) fn run_with_plan(
    args: &[String],
    plan: Option<&super::batch::Plan>,
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() > 3 {
        return Err(
            "Usage: simulator soak [games: 1..1000] [max_steps: 10..5000] [release_id]".into(),
        );
    }
    let games: usize = args.first().map(|s| s.parse()).transpose()?.unwrap_or(9);
    let max_steps: usize = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(600);
    if !(1..=1000).contains(&games) || !(10..=5000).contains(&max_steps) {
        return Err("Invalid soak bounds".into());
    }
    let release = args
        .get(2)
        .map_or("classic-4944-classes-v43", String::as_str);
    let catalog = Arc::new(
        game_content::available_catalogs()?
            .into_iter()
            .find(|c| c.identity().release_id == release)
            .ok_or("Unknown release")?,
    );
    let playable = plan.map_or_else(|| playable_classes(release), |p| p.classes.clone());
    let select_deck = |class| match plan {
        Some(plan) => plan.deck(class),
        None => deck_for(&catalog, release, class),
    };
    let mut finished = 0;
    let mut unfinished = 0;
    let mut total_steps = 0;
    let mut rng = Lcg(0x5eed_4944);
    let mut cases = Vec::new();
    println!(
        "soak_identity={} initial_action_rng_seed=0x5eed4944 max_steps={max_steps} strict=true",
        serde_json::to_string(catalog.identity())?
    );
    for game_index in 0..games {
        let first = playable[game_index % playable.len()];
        let second = playable[(game_index + 1) % playable.len()];
        let config = GameConfig {
            seed: rng.next(),
            classes: [first, second],
            decks: [select_deck(first)?, select_deck(second)?],
        };
        let mut game = Game::new(catalog.clone(), config.clone())?;
        let mut replay = FullReplay::new(&game, config)?;
        let mut attempted = None;
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            for player in PlayerId::ALL {
                attempted = Some((player, Action::Mulligan { cards: vec![] }));
                replay.apply_and_record(&mut game, player, Action::Mulligan { cards: vec![] })?;
                attempted = None;
            }
            let mut steps = 0;
            while game.phase() != Phase::Finished && steps < max_steps {
                let actor = game.active_player();
                let view = game.observe(actor);
                let choices: Vec<Action> = view
                    .legal_actions
                    .iter()
                    .map(|a| a.action.clone())
                    .filter(|a| !matches!(a, Action::Concede))
                    .collect();
                if choices.is_empty() {
                    break;
                }
                let action = choices[(rng.next() as usize) % choices.len()].clone();
                attempted = Some((actor, action.clone()));
                replay.apply_and_record(&mut game, actor, action)?;
                attempted = None;
                steps += 1;
            }
            total_steps += steps;
            if game.phase() == Phase::Finished {
                finished += 1;
            } else {
                unfinished += 1;
            }
            crate::verification::verify_replay(&game, &replay, catalog.clone())?;
            crate::verification::require_finished(game_index + 1, finished)?;
            Ok(())
        })();
        cases.push(serde_json::json!({"index":game_index,"seed":replay.config.seed,"classes":replay.config.classes,"decks":replay.config.decks,"replay_verified":true,"both_observations_verified":true,"steps":replay.steps.len(),"digest":game.full_information_digest(),"finished":game.outcome().is_some()}));
        if let Err(error) = result {
            crate::verification::failure(
                if plan.is_some() { "soak-batch" } else { "soak" },
                game_index,
                &replay,
                &attempted,
                &error.to_string(),
            )?;
            eprintln!("soak release={release} games={games} finished={finished} unfinished={unfinished} steps={total_steps}");
            return Err(error);
        }
    }
    println!(
        "soak release={release} games={games} finished={finished} unfinished={unfinished} steps={total_steps}"
    );
    println!(
        "{}",
        serde_json::to_string(
            &serde_json::json!({"release":catalog.identity(),"requested":games,"finished":finished,"unfinished":unfinished,"max_steps":max_steps,"initial_action_rng_seed":0x5eed_4944_u64,"cases":cases})
        )?
    );
    crate::verification::require_finished(games, finished)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v47_soak_uses_all_eight_complete_roster_and_full_shaman_deck() {
        assert_eq!(
            playable_classes(super::super::matrix_shaman::RELEASE),
            super::super::matrix_shaman::CLASSES
        );
        let catalog = game_content::available_catalogs()
            .unwrap()
            .into_iter()
            .find(|c| c.identity().release_id == super::super::matrix_shaman::RELEASE)
            .unwrap();
        let deck = deck_for(
            &catalog,
            super::super::matrix_shaman::RELEASE,
            Class::Shaman,
        )
        .unwrap();
        assert_eq!(
            deck.iter().collect::<std::collections::BTreeSet<_>>().len(),
            25
        );
        assert_eq!(deck.len(), 30);
        assert!(game_engine::inspect_deck(&catalog, Class::Shaman, &deck).is_empty());
    }
    #[test]
    fn classes_series_keeps_nine_class_roster_including_v44_and_future_versions() {
        for release in [
            "classic-4944-classes-v1",
            "classic-4944-classes-v43",
            "classic-4944-classes-v44",
            "classic-4944-classes-v45",
        ] {
            assert_eq!(playable_classes(release), Class::ALL);
        }
        assert_eq!(
            playable_classes("classic-4944-slice-v1"),
            vec![Class::Mage, Class::Warrior]
        );
    }
}
