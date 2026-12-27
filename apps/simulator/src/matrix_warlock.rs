//! Fixed-budget seven-class v46 batch. This entry does not certify playing strength.
use game_model::*;
use serde_json::{json, Value};

pub(super) const RELEASE: &str = "classic-4944-classes-v46";
pub(super) const CLASSES: [Class; 7] = [
    Class::Mage,
    Class::Warrior,
    Class::Druid,
    Class::Hunter,
    Class::Paladin,
    Class::Priest,
    Class::Warlock,
];
pub(super) const WARLOCK_DUPLICATES: [&str; 5] =
    ["CS2_065", "EX1_319", "EX1_302", "EX1_308", "EX1_309"];
const PALADIN_DUPLICATES: [&str; 5] = ["CS2_087", "CS2_093", "EX1_363", "EX1_619", "EX1_366"];
const PRIEST_DUPLICATES: [&str; 5] = ["CS2_004", "CS2_234", "EX1_622", "EX1_339", "CS1_112"];

struct Args {
    seed_start: u64,
    seed_count: u64,
}
fn parse(args: &[String]) -> Result<Args, Box<dyn std::error::Error>> {
    if args.len() > 4 {
        return Err("Usage: simulator matrix-warlock [128] [classic-4944-classes-v46] [seed_start: u64] [seed_count: 1..100]".into());
    }
    let nodes: usize = args.first().map(|s| s.parse()).transpose()?.unwrap_or(128);
    let release = args.get(1).map_or(RELEASE, String::as_str);
    let seed_start: u64 = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(0);
    let seed_count: u64 = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(25);
    if nodes != 128
        || release != RELEASE
        || !(1..=100).contains(&seed_count)
        || seed_start.checked_add(seed_count).is_none()
    {
        return Err("Warlock matrix requires exact v46, fixed 128 nodes, 1..100 seeds and representable seed range".into());
    }
    Ok(Args {
        seed_start,
        seed_count,
    })
}
fn schedule(seed_start: u64, seed_count: u64) -> Vec<([Class; 2], u64, PlayerId)> {
    let mut cases = Vec::new();
    for (index, first) in CLASSES.iter().enumerate() {
        for second in &CLASSES[index..] {
            for seed in seed_start..seed_start + seed_count {
                cases.push(([*first, *second], seed, PlayerId::One));
                cases.push(([*first, *second], seed, PlayerId::Two));
            }
        }
    }
    cases
}
fn identity(catalog: &ContentCatalog) -> Result<(), Box<dyn std::error::Error>> {
    let release = catalog.identity();
    if release.release_id != RELEASE
        || release.ruleset_id != "classic-slice-rules-v108"
        || release.rng_version != "splitmix64-v1"
    {
        return Err("Warlock matrix requires exact v46/rules108/engine108/splitmix64-v1".into());
    }
    Ok(())
}
fn coverage_deck(
    catalog: &ContentCatalog,
    class: Class,
    duplicates: &[&str],
) -> Result<Vec<CardId>, Box<dyn std::error::Error>> {
    identity(catalog)?;
    let mut deck: Vec<_> = catalog
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.class == class
                && matches!(
                    c.kind,
                    CardKind::Minion | CardKind::Spell | CardKind::Weapon
                )
        })
        .map(|c| c.id.clone())
        .collect();
    if deck.len() != 25 {
        return Err(format!("{class:?} requires exactly 25 collectible definitions").into());
    }
    let originals = deck.clone();
    for id in duplicates {
        let def = catalog
            .card(&CardId::from(*id))
            .ok_or("Missing coverage duplicate")?;
        if !originals.contains(&def.id)
            || def.rarity == Some(Rarity::Legendary)
            || deck.iter().filter(|c| **c == def.id).count() != 1
        {
            return Err("Illegal coverage duplicate".into());
        }
        deck.push(def.id.clone());
    }
    if deck.len() != 30 || !game_engine::inspect_deck(catalog, class, &deck).is_empty() {
        return Err("Coverage deck violates engine construction rules".into());
    }
    Ok(deck)
}
// Used explicitly by matrix.rs: do not route Paladin through the v44-only helper,
// or Priest through the v45-only helper, when the cumulative release is v46.
pub(super) fn deck_for(
    catalog: &ContentCatalog,
    class: Class,
) -> Result<Vec<CardId>, Box<dyn std::error::Error>> {
    identity(catalog)?;
    let deck = match class {
        Class::Warlock => coverage_deck(catalog, class, &WARLOCK_DUPLICATES)?,
        Class::Paladin => coverage_deck(catalog, class, &PALADIN_DUPLICATES)?,
        Class::Priest => coverage_deck(catalog, class, &PRIEST_DUPLICATES)?,
        _ if CLASSES.contains(&class) => game_content::fixed_deck_for(RELEASE, class)?,
        _ => return Err("Class is outside the seven-class Warlock matrix".into()),
    };
    if !game_engine::inspect_deck(catalog, class, &deck).is_empty() {
        return Err("Illegal matrix deck".into());
    }
    Ok(deck)
}

// A machine-readable acceptance validator, used on the exact report printed by execute.
// It validates schedule uniqueness, real completion/verification flags and accounting;
// it does not turn a deck's inclusion into a claim of actual card-play coverage.
pub(super) fn validate(report: &Value) -> Result<(), Box<dyn std::error::Error>> {
    validate_with_diagnostics(report, &mut std::io::stderr().lock())
}

fn validate_with_diagnostics(
    report: &Value,
    diagnostics: &mut impl std::io::Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let result = validate_contract(report);
    if let Err(error) = &result {
        // Keep the original contract error even if the diagnostic stream cannot be written.
        let _ = writeln!(
            diagnostics,
            "MATRIX_WARLOCK_REPORT_CONTRACT_ERROR {error}\nMATRIX_WARLOCK_RAW_REPORT_BEGIN\n{report}\nMATRIX_WARLOCK_RAW_REPORT_END"
        );
    }
    result
}

fn diagnostic_count(value: &Value) -> Result<u128, Box<dyn std::error::Error>> {
    let fail = || "Warlock matrix report contract violation";
    let text = value.as_str().ok_or_else(fail)?;
    if text.is_empty()
        || !text.bytes().all(|byte| byte.is_ascii_digit())
        || (text.len() > 1 && text.starts_with('0'))
    {
        return Err(fail().into());
    }
    text.parse::<u128>().map_err(|_| fail().into())
}

fn validate_search_diagnostics(item: &Value) -> Result<(), Box<dyn std::error::Error>> {
    let fail = || "Warlock matrix report contract violation";
    let diagnostics = &item["search_diagnostics"];
    let decisions = diagnostics["decisions"].as_array().ok_or_else(fail)?;
    let decision_count = decisions.len() as u128;
    if diagnostics["schema"] != "matrix-search-diagnostics-v1"
        || diagnostics["count_encoding"]
            != "decimal strings; checked u128 sums of observed decisions only"
        || diagnostics["observation_status"] != "complete"
        || diagnostics["observed_decisions"].as_u64().map(u128::from) != Some(decision_count)
        || item["search_decisions"].as_u64().map(u128::from) != Some(decision_count)
        || diagnostics["unavailable_decisions"] != 0
        || decisions.is_empty()
    {
        return Err(fail().into());
    }
    for (index, decision) in decisions.iter().enumerate() {
        if decision["index"] != index
            || decision["observed"] != true
            || decision["revision"].as_str().is_none_or(str::is_empty)
        {
            return Err(fail().into());
        }
    }
    let counts = diagnostics["counts"].as_object().ok_or_else(fail)?;
    if counts.len() != 8 {
        return Err(fail().into());
    }
    let count = |name: &str| diagnostic_count(&diagnostics["counts"][name]);
    let hypothesis_attempts = count("hypothesis_attempts")?;
    let hypothesis_unavailable = count("hypothesis_unavailable")?;
    let reconstruction_attempts = count("reconstruction_attempts")?;
    let reconstruction_failures = count("reconstruction_failures")?;
    let root_attempts = count("root_attempts")?;
    let root_rejections = count("root_rejections")?;
    let descendant_attempts = count("descendant_attempts")?;
    let descendant_rejections = count("descendant_rejections")?;
    let expanded = root_attempts
        .checked_add(descendant_attempts)
        .ok_or_else(fail)?;
    if reconstruction_attempts.checked_add(hypothesis_unavailable) != Some(hypothesis_attempts)
        || reconstruction_failures > reconstruction_attempts
        || root_rejections > root_attempts
        || descendant_rejections > descendant_attempts
        || item["expanded_nodes"].as_u64().map(u128::from) != Some(expanded)
    {
        return Err(fail().into());
    }
    let rejections = [
        ("hypothesis_unavailable", hypothesis_unavailable),
        ("reconstruction_failed", reconstruction_failures),
        ("root_action_rejected", root_rejections),
        ("descendant_action_rejected", descendant_rejections),
    ];
    let rejection_total = rejections.iter().try_fold(0u128, |sum, (_, count)| {
        sum.checked_add(*count).ok_or_else(fail)
    })?;
    let reasons = diagnostics["reason_counts"].as_object().ok_or_else(fail)?;
    let witnesses = diagnostics["witnesses"].as_array().ok_or_else(fail)?;
    let mut witness_reasons = std::collections::BTreeMap::<String, u128>::new();
    let mut witness_stages = std::collections::BTreeMap::<&str, u128>::new();
    for witness in witnesses {
        let fields = witness.as_object().ok_or_else(fail)?;
        if fields.len() != 9
            || [
                "reason",
                "rule_error",
                "sample",
                "revision",
                "actor",
                "action",
                "depth",
                "decision_index",
                "decision_revision",
            ]
            .iter()
            .any(|key| !fields.contains_key(*key))
        {
            return Err(fail().into());
        }
        let index = witness["decision_index"].as_u64().ok_or_else(fail)?;
        let decision = usize::try_from(index)
            .ok()
            .and_then(|index| decisions.get(index))
            .ok_or_else(fail)?;
        if witness["decision_revision"] != decision["revision"]
            || witness["revision"].as_str().is_none_or(str::is_empty)
            || witness["sample"].as_u64().is_none()
            || !matches!(witness["actor"].as_str(), Some("One") | Some("Two"))
            || !(witness["action"].is_null()
                || witness["action"].is_string()
                || witness["action"].is_object())
            || (!witness["depth"].is_null()
                && witness["depth"].as_u64().is_none_or(|depth| depth > 255))
        {
            return Err(fail().into());
        }
        let reason = witness["reason"].as_str().ok_or_else(fail)?;
        let key = match reason {
            "hypothesis_unavailable" if witness["rule_error"].is_null() => reason.to_owned(),
            "reconstruction_failed" | "root_action_rejected" | "descendant_action_rejected" => {
                let error = witness["rule_error"]
                    .as_str()
                    .filter(|text| !text.is_empty())
                    .ok_or_else(fail)?;
                format!("{reason}:{error}")
            }
            _ => return Err(fail().into()),
        };
        let total = witness_reasons.entry(key).or_default();
        *total = total.checked_add(1).ok_or_else(fail)?;
        let stage = witness_stages.entry(reason).or_default();
        *stage = stage.checked_add(1).ok_or_else(fail)?;
    }
    let mut reason_total = 0u128;
    for (reason, value) in reasons {
        let value = diagnostic_count(value)?;
        reason_total = reason_total.checked_add(value).ok_or_else(fail)?;
        if witness_reasons.get(reason).copied() != Some(value) {
            return Err(fail().into());
        }
    }
    if reason_total != rejection_total
        || rejection_total != witnesses.len() as u128
        || reasons.len() != witness_reasons.len()
        || rejections
            .iter()
            .any(|(stage, count)| witness_stages.get(stage).copied().unwrap_or(0) != *count)
        || rejection_total != 0
        || !reasons.is_empty()
        || !witnesses.is_empty()
    {
        return Err(fail().into());
    }
    Ok(())
}

fn validate_contract(report: &Value) -> Result<(), Box<dyn std::error::Error>> {
    let fail = || "Warlock matrix report contract violation";
    let start = report["seed_start"]
        .as_str()
        .ok_or_else(fail)?
        .parse::<u64>()?;
    let count = report["seed_count"].as_u64().ok_or_else(fail)?;
    if !(1..=100).contains(&count) || start.checked_add(count).is_none() {
        return Err(fail().into());
    }
    let expected = schedule(start, count);
    let matches = report["matches"].as_array().ok_or_else(fail)?;
    if report["schema"] != "matrix-warlock-v1"
        || report["mode"] != "matrix-warlock"
        || report["release"]["release_id"] != RELEASE
        || report["release"]["ruleset_id"] != "classic-slice-rules-v108"
        || report["requested"].as_u64() != Some(expected.len() as u64)
        || report["finished"].as_u64() != Some(expected.len() as u64)
        || report["unfinished"] != 0
        || report["pair_count"] != 28
        || report["search_config"]["node_budget"] != 128
        || matches.len() != expected.len()
    {
        return Err(fail().into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for (index, (item, (classes, seed, player))) in matches.iter().zip(expected).enumerate() {
        let seed_text = seed.to_string();
        if item["index"] != index
            || item["seed"].as_str() != Some(seed_text.as_str())
            || item["classes"] != json!(classes)
            || item["search_player"] != json!(player)
            || !seen.insert(format!("{classes:?}/{seed}/{player:?}"))
            || item["outcome"].is_null()
            || item["replay_verified"] != true
            || item["both_observations_verified"] != true
            || item["internal_errors"] != 0
            || item["max_nodes"].as_u64().is_none_or(|n| n > 128)
            || item["search_decisions"].as_u64().is_none_or(|n| n == 0)
            || item["decision_total_us"].as_u64().is_none()
        {
            return Err(fail().into());
        }
        let fallbacks = item["fallbacks"].as_object().ok_or_else(fail)?;
        let witnesses = item["fallback_witnesses"].as_array().ok_or_else(fail)?;
        let mut normal = 0u64;
        let mut abnormal = 0u64;
        for (reason, number) in fallbacks {
            let n = number.as_u64().ok_or_else(fail)?;
            if witnesses.iter().filter(|w| w["reason"] == *reason).count() as u64 != n {
                return Err(fail().into());
            }
            match reason.as_str() {
                "tracking_choice" | "non_search_phase" | "zero_budget" | "budget_exhausted"
                | "cancelled" => normal += n,
                "no_ranked_actions"
                | "hypothesis_unavailable"
                | "reconstruction_failed"
                | "root_action_rejected" => abnormal += n,
                _ => return Err(fail().into()),
            }
        }
        if item["fallback_normal"] != normal
            || item["fallback_abnormal"] != abnormal
            || normal + abnormal != witnesses.len() as u64
            || normal + abnormal > item["search_decisions"].as_u64().ok_or_else(fail)?
        {
            return Err(fail().into());
        }
        validate_search_diagnostics(item)?;
    }
    Ok(())
}
pub fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let args = parse(args)?;
    super::matrix::execute(
        128,
        RELEASE,
        schedule(args.seed_start, args.seed_count),
        "matrix-warlock",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn warlock_schedule_has_twenty_eight_pairs_and_fourteen_hundred_unique_cases() {
        let cases = schedule(0, 25);
        assert_eq!(cases.len(), 1400);
        let pairs: std::collections::BTreeSet<_> =
            cases.iter().map(|(c, _, _)| format!("{c:?}")).collect();
        assert_eq!(pairs.len(), 28);
        for class in CLASSES {
            assert_eq!(
                cases.iter().filter(|(c, _, _)| *c == [class; 2]).count(),
                50
            );
            assert_eq!(
                cases.iter().filter(|(c, _, _)| c.contains(&class)).count(),
                350
            );
        }
        for pair in cases.as_chunks::<2>().0 {
            assert_eq!(pair[0].0, pair[1].0);
            assert_eq!(pair[0].1, pair[1].1);
            assert_eq!((pair[0].2, pair[1].2), (PlayerId::One, PlayerId::Two));
        }
    }
    #[test]
    fn warlock_parser_requires_exact_release_fixed_budget_and_bounded_seeds() {
        let defaults = parse(&[]).unwrap();
        assert_eq!((defaults.seed_start, defaults.seed_count), (0, 25));
        for args in [
            vec!["0"],
            vec!["127"],
            vec!["129"],
            vec!["bad"],
            vec!["128", "classic-4944-classes-v45"],
            vec!["128", RELEASE, "0", "0"],
            vec!["128", RELEASE, "0", "101"],
            vec!["128", RELEASE, "18446744073709551615", "1"],
            vec!["128", RELEASE, "0", "1", "extra"],
        ] {
            assert!(parse(&args.into_iter().map(str::to_owned).collect::<Vec<_>>()).is_err());
        }
        let args =
            parse(&["128", RELEASE, "18446744073709551614", "1"].map(str::to_owned)).unwrap();
        assert_eq!(schedule(args.seed_start, args.seed_count).len(), 56);
    }
    #[test]
    fn warlock_seven_decks_are_legal_and_coverage_decks_contain_all_twenty_five() {
        let content = game_content::available_catalogs()
            .unwrap()
            .into_iter()
            .find(|c| c.identity().release_id == RELEASE)
            .expect("integrate v46 content first");
        for class in CLASSES {
            let deck = deck_for(&content, class).unwrap();
            assert_eq!(deck.len(), 30);
            assert!(game_engine::inspect_deck(&content, class, &deck).is_empty());
            assert!(deck.iter().all(|id| content.card(id).is_some_and(
                |c| c.collectible && !matches!(c.kind, CardKind::Hero | CardKind::HeroPower)
            )));
            if matches!(class, Class::Warlock | Class::Paladin | Class::Priest) {
                let unique: std::collections::BTreeSet<_> = deck.iter().collect();
                assert_eq!(unique.len(), 25);
                for c in content
                    .cards()
                    .values()
                    .filter(|c| c.collectible && c.class == class)
                {
                    assert!(deck.contains(&c.id));
                }
            }
            game_engine::Game::new(
                std::sync::Arc::new(content.clone()),
                game_engine::GameConfig {
                    seed: 46,
                    classes: [class; 2],
                    decks: [deck.clone(), deck],
                },
            )
            .unwrap();
        }
        assert!(deck_for(&content, Class::Rogue).is_err());
        assert!(deck_for(
            &game_content::classic_classes_v44().unwrap(),
            Class::Warlock
        )
        .is_err());
    }
    // Synthetic contract fixtures only; these are not runtime or AI-quality evidence.
    fn complete_search_diagnostics() -> Value {
        json!({
            "schema":"matrix-search-diagnostics-v1",
            "observation_status":"complete",
            "count_encoding":"decimal strings; checked u128 sums of observed decisions only",
            "observed_decisions":2,"unavailable_decisions":0,
            "counts":{
                "hypothesis_attempts":"2","hypothesis_unavailable":"0",
                "reconstruction_attempts":"2","reconstruction_failures":"0",
                "root_attempts":"4","root_rejections":"0",
                "descendant_attempts":"8","descendant_rejections":"0"
            },
            "reason_counts":{},"witnesses":[],
            "decisions":[
                {"index":0,"revision":"0","observed":true},
                {"index":1,"revision":"1","observed":true}
            ]
        })
    }

    fn report() -> Value {
        let matches: Vec<_> = schedule(0, 1).into_iter().enumerate().map(|(index, (classes, seed, player))| json!({"index":index,"seed":seed.to_string(),"classes":classes,"search_player":player,"outcome":Outcome::Draw,"replay_verified":true,"both_observations_verified":true,"internal_errors":0,"max_nodes":128,"search_decisions":2,"decision_total_us":100,"expanded_nodes":12,"search_diagnostics":complete_search_diagnostics(),"fallbacks":{"non_search_phase":1},"fallback_witnesses":[{"reason":"non_search_phase"}],"fallback_normal":1,"fallback_abnormal":0})).collect();
        json!({"schema":"matrix-warlock-v1","mode":"matrix-warlock","release":{"release_id":RELEASE,"ruleset_id":"classic-slice-rules-v108"},"requested":56,"finished":56,"unfinished":0,"pair_count":28,"seed_start":"0","seed_count":1,"search_config":{"node_budget":128},"matches":matches})
    }
    #[test]
    fn warlock_internal_contract_accepts_explicit_complete_zero_rejections() {
        let valid = report();
        let before = valid.clone();
        validate_contract(&valid).unwrap();
        assert_eq!(valid, before);
        assert_eq!(
            diagnostic_count(&json!(u128::MAX.to_string())).unwrap(),
            u128::MAX
        );
    }

    #[test]
    fn warlock_internal_contract_rejects_hidden_reconstruction_and_preserves_raw() {
        let mut invalid = report();
        {
            let item = &mut invalid["matches"][0];
            item["fallbacks"] = json!({});
            item["fallback_witnesses"] = json!([]);
            item["fallback_normal"] = json!(0);
            item["fallback_abnormal"] = json!(0);
            assert_eq!(item["internal_errors"], 0);
        }
        validate_contract(&invalid).unwrap();
        let diagnostics = &mut invalid["matches"][0]["search_diagnostics"];
        diagnostics["counts"]["reconstruction_failures"] = json!("1");
        diagnostics["reason_counts"] = json!({"reconstruction_failed:InvalidDeck":"1"});
        diagnostics["witnesses"] = json!([{
            "reason":"reconstruction_failed","rule_error":"InvalidDeck","sample":0,
            "revision":"0","actor":"One","action":null,"depth":null,
            "decision_index":0,"decision_revision":"0"
        }]);
        let mut output = Vec::new();
        assert!(validate_with_diagnostics(&invalid, &mut output).is_err());
        let text = String::from_utf8(output).unwrap();
        let raw = text
            .split_once("MATRIX_WARLOCK_RAW_REPORT_BEGIN\n")
            .unwrap()
            .1
            .strip_suffix("\nMATRIX_WARLOCK_RAW_REPORT_END\n")
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(raw).unwrap(), invalid);
    }

    #[test]
    fn warlock_internal_contract_rejects_unknown_partial_and_unbound_decisions() {
        let valid = report();
        let mut missing = valid.clone();
        missing["matches"][0]
            .as_object_mut()
            .unwrap()
            .remove("search_diagnostics");
        assert!(validate_contract(&missing).is_err());
        for (pointer, value) in [
            ("/observation_status", json!("partial")),
            ("/observation_status", json!("unavailable")),
            ("/observed_decisions", json!(1)),
            ("/unavailable_decisions", json!(1)),
            ("/decisions/0/observed", json!(false)),
            ("/decisions/0/index", json!(1)),
            ("/decisions/0/revision", json!(null)),
            ("/decisions/0/revision", json!("")),
            ("/decisions", json!([])),
            ("/counts", json!(null)),
            (
                "/reason_counts",
                json!({"reconstruction_failed:InvalidDeck":"1"}),
            ),
            ("/witnesses", json!([{}])),
        ] {
            let mut invalid = valid.clone();
            *invalid["matches"][0]["search_diagnostics"]
                .pointer_mut(pointer)
                .unwrap() = value;
            assert!(validate_contract(&invalid).is_err(), "{pointer}");
        }
    }

    #[test]
    fn warlock_internal_contract_requires_canonical_u128_counters_and_checked_sums() {
        let valid = report();
        for counter in [
            "hypothesis_attempts",
            "hypothesis_unavailable",
            "reconstruction_attempts",
            "reconstruction_failures",
            "root_attempts",
            "root_rejections",
            "descendant_attempts",
            "descendant_rejections",
        ] {
            for malformed in [
                json!(0),
                json!(""),
                json!("01"),
                json!("+1"),
                json!("-1"),
                json!("1.0"),
                json!(" 0"),
                json!("0 "),
                json!("٠"),
                json!("340282366920938463463374607431768211456"),
            ] {
                let mut invalid = valid.clone();
                invalid["matches"][0]["search_diagnostics"]["counts"][counter] = malformed;
                assert!(validate_contract(&invalid).is_err(), "{counter}");
            }
            let mut missing = valid.clone();
            missing["matches"][0]["search_diagnostics"]["counts"]
                .as_object_mut()
                .unwrap()
                .remove(counter);
            assert!(validate_contract(&missing).is_err(), "missing {counter}");
        }
        let mut overflow = valid.clone();
        overflow["matches"][0]["search_diagnostics"]["counts"]["root_attempts"] =
            json!(u128::MAX.to_string());
        assert!(validate_contract(&overflow).is_err());
    }

    #[test]
    fn warlock_report_diagnostic_preserves_raw_value_and_error_and_is_silent_on_success() {
        let mut invalid = report();
        invalid["finished"] = json!(55);
        invalid["diagnostic_probe"] = json!({"integer":u64::MAX,"text":"中文\n\"quoted\""});
        let mut diagnostics = Vec::new();
        let error = validate_with_diagnostics(&invalid, &mut diagnostics).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Warlock matrix report contract violation"
        );
        let text = String::from_utf8(diagnostics).unwrap();
        let prefix = format!(
            "MATRIX_WARLOCK_REPORT_CONTRACT_ERROR {error}\nMATRIX_WARLOCK_RAW_REPORT_BEGIN\n"
        );
        let raw = text
            .strip_prefix(prefix.as_str())
            .unwrap()
            .strip_suffix("\nMATRIX_WARLOCK_RAW_REPORT_END\n")
            .unwrap();
        let restored: Value = serde_json::from_str(raw).unwrap();
        assert_eq!(restored, invalid);
        assert_eq!(
            restored["diagnostic_probe"]["integer"].as_u64(),
            Some(u64::MAX)
        );
        assert!(raw.contains("18446744073709551615"));

        let mut silent = Vec::new();
        validate_with_diagnostics(&report(), &mut silent).unwrap();
        assert!(silent.is_empty());
    }

    #[test]
    fn warlock_report_validator_rejects_incomplete_duplicate_and_fallback_mismatch() {
        let valid = report();
        validate_contract(&valid).unwrap();
        for pointer in [
            "/finished",
            "/matches/0/replay_verified",
            "/matches/0/both_observations_verified",
            "/matches/0/max_nodes",
            "/matches/0/internal_errors",
            "/matches/0/fallback_normal",
        ] {
            let mut invalid = valid.clone();
            *invalid.pointer_mut(pointer).unwrap() = json!(999);
            assert!(validate_contract(&invalid).is_err(), "{pointer}");
        }
        let mut duplicate = valid.clone();
        duplicate["matches"][1] = duplicate["matches"][0].clone();
        assert!(validate_contract(&duplicate).is_err());
        let mut unknown = valid.clone();
        unknown["matches"][0]["fallbacks"] = json!({"unknown":1});
        assert!(validate_contract(&unknown).is_err());
    }
}
