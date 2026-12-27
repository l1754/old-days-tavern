//! Explicit data-driven runs. No implicit content version or class fallback.
use game_model::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Case = ([Class; 2], u64, PlayerId);

pub(super) struct Plan {
    pub classes: Vec<Class>,
    decks: BTreeMap<Class, Vec<CardId>>,
    pub release: String,
}

impl Plan {
    fn parse(spec: &Value, catalog: &ContentCatalog) -> Result<Self> {
        let identity = catalog.identity();
        if spec["schema"] != 1
            || spec["release"] != identity.release_id
            || spec["ruleset"] != identity.ruleset_id
            || spec["rng"] != identity.rng_version
            || game_engine::rules_profile(&identity.ruleset_id).is_none()
        {
            return Err("Batch content or rules mismatch".into());
        }
        let mut classes = vec![];
        let mut decks = BTreeMap::new();
        for row in spec["matrix"].as_array().ok_or("Missing matrix")? {
            let class: Class = serde_json::from_value(row["class"].clone())?;
            if !Class::ALL.contains(&class)
                || decks.contains_key(&class)
                || row
                    .as_object()
                    .ok_or("Invalid deck")?
                    .keys()
                    .any(|k| !matches!(k.as_str(), "class" | "extras" | "cards"))
            {
                return Err("Invalid or duplicate matrix class/fields".into());
            }
            let deck: Vec<CardId> = match (row.get("cards"), row.get("extras")) {
                (Some(cards), None) => serde_json::from_value(cards.clone())?,
                (None, Some(extras)) => {
                    let mut all: Vec<_> = catalog
                        .cards()
                        .values()
                        .filter(|card| card.collectible && card.class == class)
                        .map(|card| card.id.clone())
                        .collect();
                    let extra: Vec<CardId> = serde_json::from_value(extras.clone())?;
                    if all.is_empty() || extra.iter().any(|id| !all.contains(id)) {
                        return Err("Unknown coverage duplicate".into());
                    }
                    all.extend(extra);
                    all
                }
                (None, None) => game_content::fixed_deck_for(&identity.release_id, class)?,
                _ => return Err("Select cards or extras, not both".into()),
            };
            if deck.len() != 30 || !game_engine::inspect_deck(catalog, class, &deck).is_empty() {
                return Err(format!("Invalid batch deck for {class:?}").into());
            }
            classes.push(class);
            decks.insert(class, deck);
        }
        if classes.is_empty() {
            return Err("Empty matrix".into());
        }
        Ok(Self {
            classes,
            decks,
            release: identity.release_id.clone(),
        })
    }

    pub fn deck(&self, class: Class) -> Result<Vec<CardId>> {
        self.decks
            .get(&class)
            .cloned()
            .ok_or_else(|| "Class outside batch".into())
    }

    fn schedule(&self, start: u64, count: u64) -> Result<Vec<Case>> {
        let end = start.checked_add(count).ok_or("Seed range overflow")?;
        if !(1..=100).contains(&count) {
            return Err("Expected 1..100 seeds".into());
        }
        let mut cases = vec![];
        for (i, &first) in self.classes.iter().enumerate() {
            for &second in &self.classes[i..] {
                for seed in start..end {
                    for seat in PlayerId::ALL {
                        cases.push(([first, second], seed, seat));
                    }
                }
            }
        }
        Ok(cases)
    }

    pub fn finish(
        &self,
        catalog: &ContentCatalog,
        report: &mut Value,
        start: u64,
        count: usize,
    ) -> Result<()> {
        let (ability, semantics) = game_engine::rules_profile(&catalog.identity().ruleset_id)
            .ok_or("Missing engine profile")?;
        let expected = self.schedule(start, count as u64)?;
        report["schema"] = json!("matrix-batch-v1");
        report["method"] = json!("Unordered pairs including mirrors, fixed class positions, both search seats. Deck inclusion does not measure actual plays or strength.");
        report["classes"] = json!(self.classes);
        report["decks"] = json!(self.decks);
        report["ability_version"] = json!(ability);
        report["semantics_version"] = json!(semantics);
        report["pair_count"] = json!(self.classes.len() * (self.classes.len() + 1) / 2);
        report["seed_start"] = json!(start.to_string());
        report["seed_count"] = json!(count);
        report["strategy_seats"] = json!(PlayerId::ALL);
        if report["requested"] != expected.len()
            || report["finished"] != expected.len()
            || report["unfinished"] != 0
            || report["release"] != json!(catalog.identity())
            || report["search_config"] != json!({"depth":3,"beam":6,"samples":3,"node_budget":128})
        {
            return Err("Incomplete batch or incorrect budget".into());
        }
        super::match_validation::validate_matches(report, expected, semantics, |class| {
            self.deck(class)
        })
    }
}

pub(super) fn run(mode: &str, args: &[String]) -> Result<()> {
    if !matches!(args.len(), 1 | 3) {
        return Err("Expected batch.json [seed_start seed_count] or soak-batch batch.json [games max_steps]".into());
    }
    let spec: Value = serde_json::from_slice(&std::fs::read(&args[0])?)?;
    let catalog = game_content::available_catalogs()?
        .into_iter()
        .find(|c| spec["release"] == c.identity().release_id)
        .ok_or("Unknown batch release")?;
    let plan = Plan::parse(&spec, &catalog)?;
    if mode == "soak-batch" {
        let mut params = if args.len() == 1 {
            vec!["1000".into(), "600".into()]
        } else {
            args[1..].to_vec()
        };
        params.push(plan.release.clone());
        return super::soak::run_with_plan(&params, Some(&plan));
    }
    let start = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(0);
    let count = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(25);
    let cases = plan.schedule(start, count)?;
    if mode == "plan-batch" {
        println!(
            "{}",
            json!({"executed":false,"release":catalog.identity(),"classes":plan.classes,
            "decks":plan.decks,"node_budget":128,"requested":cases.len(),"seed_start":start.to_string(),"seed_count":count})
        );
        return Ok(());
    }
    super::matrix::execute_with_plan(128, &plan.release, cases, mode, Some(&plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> (Value, ContentCatalog) {
        let spec = serde_json::from_str(include_str!(
            "../../../content/batches/classic-4944-classes-v47.json"
        ))
        .unwrap();
        (spec, game_content::classic_classes_v47().unwrap())
    }

    #[test]
    fn schedule_and_ordered_decks_equal_original() {
        let (spec, catalog) = example();
        let plan = Plan::parse(&spec, &catalog).unwrap();
        let expected = crate::matrix_shaman::schedule(0, 25);
        assert_eq!(expected.len(), 1800);
        assert_eq!(plan.schedule(0, 25).unwrap(), expected);
        for &class in &plan.classes {
            assert_eq!(
                plan.deck(class).unwrap(),
                crate::matrix_shaman::deck_for(&catalog, class).unwrap()
            );
        }
        assert!(plan.schedule(u64::MAX, 1).is_err());
        assert!(plan.schedule(0, 0).is_err());
    }

    #[test]
    fn bad_or_ambiguous_matrix_is_rejected() {
        let (mut spec, catalog) = example();
        for rows in [
            json!([]),
            json!([{"class":"Neutral"}]),
            json!([{"class":"Mage"},{"class":"Mage"}]),
            json!([{"class":"Mage","extras":[],"cards":[]}]),
            json!([{"class":"Mage","cards":[]}]),
        ] {
            spec["matrix"] = rows;
            assert!(Plan::parse(&spec, &catalog).is_err());
        }
    }
}
