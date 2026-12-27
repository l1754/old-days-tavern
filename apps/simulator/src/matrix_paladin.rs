//! Explicit five-class v44 real-AI batch, separate from the legacy matrix CLI.
use game_model::*;

const RELEASE: &str = "classic-4944-classes-v44";
const CLASSES: [Class; 5] = [
    Class::Mage,
    Class::Warrior,
    Class::Druid,
    Class::Hunter,
    Class::Paladin,
];
const DUPLICATES: [&str; 5] = ["CS2_087", "CS2_093", "EX1_363", "EX1_619", "EX1_366"];

struct Args {
    nodes: usize,
    release: String,
    seed_start: u64,
    seed_count: u64,
}
fn parse(args: &[String]) -> Result<Args, Box<dyn std::error::Error>> {
    if args.len() > 4 {
        return Err("Usage: simulator matrix-paladin [nodes: 1..20000] [classic-4944-classes-v44] [seed_start: u64] [seed_count: 1..100]".into());
    }
    let nodes = args.first().map(|s| s.parse()).transpose()?.unwrap_or(128);
    let release = args.get(1).map_or(RELEASE, String::as_str);
    let seed_start: u64 = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(0);
    let seed_count: u64 = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(35);
    if !(1..=20_000).contains(&nodes)
        || release != RELEASE
        || !(1..=100).contains(&seed_count)
        || seed_start.checked_add(seed_count).is_none()
    {
        return Err("Paladin matrix requires v44, 1..20000 nodes, 1..100 seeds and representable seed range".into());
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
                // AI implementations therefore control Paladin off the mirror.
                cases.push(([*first, *second], seed, PlayerId::One));
                cases.push(([*first, *second], seed, PlayerId::Two));
            }
        }
    }
    cases
}

pub(super) fn paladin_deck(
    catalog: &ContentCatalog,
) -> Result<Vec<CardId>, Box<dyn std::error::Error>> {
    if catalog.identity().release_id != RELEASE {
        return Err("Paladin coverage deck requires exact v44".into());
    }
    let originals: Vec<_> = catalog
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.class == Class::Paladin
                && matches!(
                    c.kind,
                    CardKind::Minion | CardKind::Spell | CardKind::Weapon
                )
        })
        .map(|c| c.id.clone())
        .collect();
    if originals.len() != 25 {
        return Err(format!(
            "Paladin matrix requires exactly 25 collectible definitions, found {}",
            originals.len()
        )
        .into());
    }
    let mut deck = originals.clone();
    for id in DUPLICATES {
        let def = catalog
            .card(&id.into())
            .ok_or("Missing Paladin representative duplicate")?;
        if !originals.contains(&def.id) || def.rarity == Some(Rarity::Legendary) {
            return Err("Illegal Paladin representative duplicate".into());
        }
        deck.push(def.id.clone());
    }
    if deck.len() != 30 || originals.iter().any(|id| !deck.contains(id)) {
        return Err("Paladin 25/30 coverage mismatch".into());
    }
    Ok(deck)
}

pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let args = parse(args)?;
    super::matrix::execute(
        args.nodes,
        &args.release,
        schedule(args.seed_start, args.seed_count),
        "matrix-paladin",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schedule_is_fifteen_pairs_thirty_five_seeds_two_strategy_seats() {
        let cases = schedule(0, 35);
        assert_eq!(cases.len(), 1050);
        let unique: std::collections::BTreeSet<_> = cases
            .iter()
            .map(|(classes, _, _)| format!("{classes:?}"))
            .collect();
        assert_eq!(unique.len(), 15);
        assert_eq!(
            cases
                .iter()
                .filter(|(classes, _, _)| classes.contains(&Class::Paladin))
                .count(),
            350
        );
        for pair in cases.as_chunks::<2>().0 {
            assert_eq!(pair[0].0, pair[1].0);
            assert_eq!(pair[0].1, pair[1].1);
            assert_eq!((pair[0].2, pair[1].2), (PlayerId::One, PlayerId::Two));
        }
        assert!(cases.iter().any(
            |(classes, _, p)| classes[p.index()] == Class::Paladin && classes[0] != classes[1]
        ));
    }
    #[test]
    fn paladin_deck_is_legal_thirty_with_all_twenty_five_and_fixed_duplicates() {
        let content = std::sync::Arc::new(game_content::classic_classes_v44().unwrap());
        let deck = paladin_deck(&content).unwrap();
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
            .filter(|c| c.class == Class::Paladin && c.collectible)
        {
            assert!(deck.contains(&card.id));
        }
        game_engine::Game::new(
            content,
            game_engine::GameConfig {
                seed: 44,
                classes: [Class::Paladin; 2],
                decks: [deck.clone(), deck],
            },
        )
        .unwrap();
    }
    #[test]
    fn parser_defaults_and_boundaries_are_explicit() {
        let defaults = parse(&[]).unwrap();
        assert_eq!(
            (defaults.nodes, defaults.seed_start, defaults.seed_count),
            (128, 0, 35)
        );
        assert_eq!(defaults.release, RELEASE);
        for args in [
            vec!["0"],
            vec!["20001"],
            vec!["bad"],
            vec!["128", "classic-4944-classes-v43"],
            vec!["128", RELEASE, "0", "0"],
            vec!["128", RELEASE, "0", "101"],
            vec!["128", RELEASE, "18446744073709551615", "1"],
            vec!["128", RELEASE, "0", "1", "extra"],
        ] {
            assert!(parse(&args.into_iter().map(str::to_owned).collect::<Vec<_>>()).is_err());
        }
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
