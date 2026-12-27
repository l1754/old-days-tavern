//! Shared schedule, match, fallback and decision accounting for batch and historical reports.
use game_model::*;
use serde_json::{json, Value};

pub(super) fn diagnostic_count(value: &Value) -> Result<u128, Box<dyn std::error::Error>> {
    let fail = || "Shaman matrix report contract violation";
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
    let fail = || "Shaman matrix report contract violation";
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

pub(super) fn validate_matches(
    report: &Value,
    expected: Vec<([Class; 2], u64, PlayerId)>,
    semantics: &str,
    get_deck: impl Fn(Class) -> Result<Vec<CardId>, Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let fail = || {
        if report["mode"] == "matrix-batch" {
            "Batch matrix report contract violation"
        } else {
            "Shaman matrix report contract violation"
        }
    };
    let matches = report["matches"].as_array().ok_or_else(fail)?;
    if expected.is_empty() || matches.len() != expected.len() {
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
            || !matches!(
                serde_json::from_value::<Outcome>(item["outcome"].clone()),
                Ok(Outcome::Draw | Outcome::Winner(_))
            )
            || item["decks"] != json!([get_deck(classes[0])?, get_deck(classes[1])?])
            || item["search_config"] != report["search_config"]
            || item["heuristic_budget"] != 20000
            || item["actions"].as_u64().is_none_or(|n| n == 0)
            || item["final_digest"].as_str().is_none_or(str::is_empty)
            || item["expanded_nodes"].as_u64().is_none_or(|n| n == 0)
            || item["replay_verified"] != true
            || item["both_observations_verified"] != true
            || item["internal_errors"] != 0
            || item["semantics_version"] != semantics
            || item["max_nodes"].as_u64().is_none_or(|n| n == 0 || n > 128)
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
            if n == 0 || witnesses.iter().filter(|w| w["reason"] == *reason).count() as u64 != n {
                return Err(fail().into());
            }
            match reason.as_str() {
                "tracking_choice" | "non_search_phase" | "budget_exhausted" => normal += n,
                "no_ranked_actions"
                | "hypothesis_unavailable"
                | "reconstruction_failed"
                | "root_action_rejected" => abnormal += n,
                _ => return Err(fail().into()),
            }
        }
        let decisions = item["search_diagnostics"]["decisions"]
            .as_array()
            .ok_or_else(fail)?;
        let mut fallback_revisions = std::collections::BTreeSet::new();
        for witness in witnesses {
            let revision = witness["revision"]
                .as_str()
                .filter(|text| !text.is_empty())
                .ok_or_else(fail)?;
            if !decisions.iter().any(|d| d["revision"] == revision)
                || !fallback_revisions.insert(revision)
                || witness["nodes"].as_u64().is_none_or(|n| n > 128)
                || witness["samples"].as_u64().is_none_or(|n| n > 3)
                || !(witness["detail"].is_null() || witness["detail"].is_string())
            {
                return Err(fail().into());
            }
        }
        if item["fallback_normal"] != normal
            || item["fallback_abnormal"] != abnormal
            || normal + abnormal != witnesses.len() as u64
            || abnormal != 0
            || normal + abnormal >= item["search_decisions"].as_u64().ok_or_else(fail)?
        {
            return Err(fail().into());
        }
        validate_search_diagnostics(item)?;
    }
    Ok(())
}
