//! Explicit six-class v45 real-AI batch, separate from the legacy matrix CLI.
use game_model::*;

const RELEASE: &str = "classic-4944-classes-v45";
pub(super) const CLASSES: [Class; 6] = [
    Class::Mage,
    Class::Warrior,
    Class::Druid,
    Class::Hunter,
    Class::Paladin,
    Class::Priest,
];
pub(super) const DUPLICATES: [&str; 5] = ["CS2_004", "CS2_234", "EX1_622", "EX1_339", "CS1_112"];

struct Args {
    nodes: usize,
    release: String,
    seed_start: u64,
    seed_count: u64,
}
fn parse(args: &[String]) -> Result<Args, Box<dyn std::error::Error>> {
    if args.len() > 4 {
        return Err("Usage: simulator matrix-priest [nodes: 1..20000] [classic-4944-classes-v45] [seed_start: u64] [seed_count: 1..100]".into());
    }
    let nodes = args.first().map(|s| s.parse()).transpose()?.unwrap_or(128);
    let release = args.get(1).map_or(RELEASE, String::as_str);
    let seed_start: u64 = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(0);
    let seed_count: u64 = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(25);
    if !(1..=20_000).contains(&nodes)
        || release != RELEASE
        || !(1..=100).contains(&seed_count)
        || seed_start.checked_add(seed_count).is_none()
    {
        return Err(
            "Priest matrix requires v45, 1..20000 nodes, 1..100 seeds and representable seed range"
                .into(),
        );
    }
    Ok(Args {
        nodes,
        release: release.to_owned(),
        seed_start,
        seed_count,
    })
}

fn schedule(seed_start: u64, seed_count: u64) -> Vec<([Class; 2], u64, PlayerId)> {
    let mut cases = Vec::new();
    for (index, first) in CLASSES.iter().enumerate() {
        for second in &CLASSES[index..] {
            for seed in seed_start..seed_start + seed_count {
                // Keep the class matchup fixed and exchange strategies. Both
                // AI implementations therefore control Priest off the mirror.
                cases.push(([*first, *second], seed, PlayerId::One));
                cases.push(([*first, *second], seed, PlayerId::Two));
            }
        }
    }
    cases
}

pub(super) fn priest_deck(
    catalog: &ContentCatalog,
) -> Result<Vec<CardId>, Box<dyn std::error::Error>> {
    if catalog.identity().release_id != RELEASE
        || catalog.identity().ruleset_id != "classic-slice-rules-v107"
    {
        return Err("Priest coverage deck requires exact v45/rules-v107".into());
    }
    let originals: Vec<_> = catalog
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.class == Class::Priest
                && matches!(
                    c.kind,
                    CardKind::Minion | CardKind::Spell | CardKind::Weapon
                )
        })
        .map(|c| c.id.clone())
        .collect();
    if originals.len() != 25 {
        return Err(format!(
            "Priest matrix requires exactly 25 collectible definitions, found {}",
            originals.len()
        )
        .into());
    }
    let mut deck = originals.clone();
    for id in DUPLICATES {
        let def = catalog
            .card(&id.into())
            .ok_or("Missing Priest representative duplicate")?;
        if !originals.contains(&def.id) || def.rarity == Some(Rarity::Legendary) {
            return Err("Illegal Priest representative duplicate".into());
        }
        deck.push(def.id.clone());
    }
    if deck.len() != 30 || originals.iter().any(|id| !deck.contains(id)) {
        return Err("Priest 25/30 coverage mismatch".into());
    }
    if !game_engine::inspect_deck(catalog, Class::Priest, &deck).is_empty() {
        return Err("Priest coverage deck violates engine construction rules".into());
    }
    Ok(deck)
}

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let args = parse(args)?;
    super::matrix::execute(
        args.nodes,
        &args.release,
        schedule(args.seed_start, args.seed_count),
        "matrix-priest",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schedule_is_twenty_one_pairs_twenty_five_seeds_two_strategy_seats() {
        let cases = schedule(0, 25);
        assert_eq!(cases.len(), 1050);
        let unique: std::collections::BTreeSet<_> = cases
            .iter()
            .map(|(classes, _, _)| format!("{classes:?}"))
            .collect();
        assert_eq!(unique.len(), 21);
        let identities: std::collections::BTreeSet<_> = cases
            .iter()
            .map(|(classes, seed, player)| format!("{classes:?}/{seed}/{player:?}"))
            .collect();
        assert_eq!(identities.len(), 1050);
        for class in CLASSES {
            assert_eq!(
                cases
                    .iter()
                    .flat_map(|(c, _, _)| c)
                    .filter(|c| **c == class)
                    .count(),
                350
            );
            assert_eq!(
                cases.iter().filter(|(c, _, _)| *c == [class; 2]).count(),
                50
            );
        }
        assert_eq!(
            cases
                .iter()
                .filter(|(classes, _, _)| classes.contains(&Class::Priest))
                .count(),
            300
        );
        for pair in cases.as_chunks::<2>().0 {
            assert_eq!(pair[0].0, pair[1].0);
            assert_eq!(pair[0].1, pair[1].1);
            assert_eq!((pair[0].2, pair[1].2), (PlayerId::One, PlayerId::Two));
        }
        assert!(
            cases
                .iter()
                .any(|(classes, _, p)| classes[p.index()] == Class::Priest
                    && classes[0] != classes[1])
        );
    }
    #[test]
    fn priest_deck_is_legal_thirty_with_all_twenty_five_and_fixed_duplicates() {
        let content = std::sync::Arc::new(
            game_content::available_catalogs()
                .unwrap()
                .into_iter()
                .find(|c| c.identity().release_id == RELEASE)
                .expect("v45 content contract must be integrated before this test"),
        );
        for class in CLASSES.into_iter().filter(|c| *c != Class::Priest) {
            let fixed = game_content::fixed_deck_for(RELEASE, class).unwrap();
            assert_eq!(fixed.len(), 30);
            assert!(game_engine::inspect_deck(&content, class, &fixed).is_empty());
        }
        let deck = priest_deck(&content).unwrap();
        assert_eq!(deck.len(), 30);
        let counts = deck
            .iter()
            .fold(std::collections::BTreeMap::new(), |mut counts, id| {
                *counts.entry(id.clone()).or_insert(0) += 1;
                counts
            });
        assert_eq!(counts.len(), 25);
        for id in DUPLICATES {
            assert_eq!(counts[&CardId::from(id)], 2);
        }
        for card in content
            .cards()
            .values()
            .filter(|c| c.class == Class::Priest && c.collectible)
        {
            assert!(deck.contains(&card.id));
        }
        game_engine::Game::new(
            content,
            game_engine::GameConfig {
                seed: 45,
                classes: [Class::Priest; 2],
                decks: [deck.clone(), deck],
            },
        )
        .unwrap();
    }
    #[test]
    fn priest_coverage_rejects_historical_catalog() {
        assert!(priest_deck(&game_content::classic_classes_v44().unwrap()).is_err());
    }
    #[test]
    fn parser_defaults_and_boundaries_are_explicit() {
        let defaults = parse(&[]).unwrap();
        assert_eq!(
            (defaults.nodes, defaults.seed_start, defaults.seed_count),
            (128, 0, 25)
        );
        assert_eq!(defaults.release, RELEASE);
        let maximum = parse(
            &["20000", RELEASE, "0", "100"]
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert_eq!(schedule(maximum.seed_start, maximum.seed_count).len(), 4200);
        for args in [
            vec!["0"],
            vec!["20001"],
            vec!["bad"],
            vec!["128", RELEASE, "bad", "1"],
            vec!["128", RELEASE, "0", "bad"],
            vec!["128", RELEASE, "-1", "1"],
            vec!["128", "classic-4944-classes-v43"],
            vec!["128", RELEASE, "0", "0"],
            vec!["128", RELEASE, "0", "101"],
            vec!["128", RELEASE, "18446744073709551615", "1"],
            vec!["128", RELEASE, "0", "1", "extra"],
        ] {
            assert!(parse(&args.into_iter().map(str::to_owned).collect::<Vec<_>>()).is_err());
        }
        let high_seed = parse(
            &["20000", RELEASE, "18446744073709551614", "1"]
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert_eq!(high_seed.seed_start, u64::MAX - 1);
        assert_eq!(schedule(high_seed.seed_start, 1).len(), 42);
        let valid = parse(
            &["1", RELEASE, "9", "1"]
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert_eq!((valid.nodes, valid.seed_start, valid.seed_count), (1, 9, 1));
    }
}
