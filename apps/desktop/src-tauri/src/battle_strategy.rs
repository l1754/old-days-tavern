//! Advisory signals from the acting seat's inventory and public observations.
//! No action selection, hidden zones or simulated rule resolution here.
use game_model::{Action, CardId, Class, ContentCatalog, PlayerObservation, PlayerView, Target};
use serde_json::{json, Value};
use std::collections::BTreeMap;

use game_ai::strategy::{next_mana, style, threats, Style};
fn profile(class: Class, has: impl Fn(&str) -> bool) -> Option<(&'static str, &'static str)> {
    Some(match style(class, has)? {
        Style::Freeze => ("冰法", "前期过牌，冰冻拖回合，留直伤集中斩杀；末日配冰冻。"),
        Style::Hand => ("手牌术", "控手牌数和血线，巨人接架墙，预留回血防爆发。"),
        Style::Zoo => (
            "动物园",
            "留低费站场，用小换大保输出，防清场，留补场或增益斩杀。",
        ),
        Style::Miracle => (
            "奇迹贼",
            "前期低费控场，保留廉价法术配拍卖师，算下回合连击爆发。",
        ),
        Style::Armor => ("防战", "叠甲控场，盾猛留给大威胁，乱斗等铺场。"),
        Style::Roar => ("咆哮德", "跳费站场，保留场攻和自然之力配咆哮。"),
        Style::HunterPressure => ("放狗猎", "维护野兽联动，预留杀戮和技能的斩杀费用。"),
        Style::Bloodlust => ("嗜血萨", "保护随从数量，爆发前控制过载并留嗜血。"),
        Style::Control => ("控制骑", "稳血控场，平等配奉献处理大场面，保留恢复。"),
        Style::Circle => ("环牧", "奥金尼配治疗之环清场，区分治疗和伤害回合。"),
        Style::Mech => (
            "机械铺场",
            "留低费机械并保护减费，提前规划连铺，避免过度展开。",
        ),
    })
}
fn face_damage(d: &game_model::CardDef) -> Option<u8> {
    use game_model::{EffectOp::*, EffectTarget, TargetKind};
    if d.kind != game_model::CardKind::Spell {
        return None;
    }
    let face = d
        .targeting
        .is_none_or(|t| matches!(t.kind, TargetKind::Character | TargetKind::Hero));
    d.effects.iter().find_map(|e| match e {
        Damage {
            amount,
            target: EffectTarget::OpposingHero,
        } => Some(*amount),
        Damage {
            amount,
            target: EffectTarget::Chosen,
        } if face => Some(*amount),
        ComboDamage { base, .. } if face => Some(*base),
        _ => None,
    })
}

// One affordable bundle of currently legal direct spells. This is arithmetic
// only. The model chooses targets, order and whether to use any of the cards.
fn burn_estimate(view: &PlayerObservation, catalog: &ContentCatalog) -> Option<Value> {
    let me = &view.players[view.viewer.index()];
    let mut spells = Vec::new();
    let mut mana = 0u32;
    let mut raw = 0u32;
    let mut sources = Vec::new();
    for c in &view.hand {
        let d = catalog.card(&c.card_id)?;
        let legal = |target_face: bool| {
            view.legal_actions.iter().any(|l|matches!(l.action,Action::PlayCard{card,target,..} if card==c.handle && (!target_face || target.is_none() || target==Some(Target::Hero(view.viewer.other())))))
        };
        if d.spell_damage > 0 && legal(false) {
            sources.push((c.handle, u32::from(c.cost), u32::from(d.spell_damage)));
        }
        if let Some(base) = face_damage(d).filter(|_| legal(true)) {
            spells.push(c.handle);
            mana += u32::from(c.cost);
            raw += u32::from(base) + u32::from(me.spell_damage);
        }
    }
    if spells.is_empty() || mana > u32::from(me.mana) {
        return None;
    }
    let boosted=sources.into_iter().filter(|(_,cost,_)|mana+cost<=u32::from(me.mana))
        .map(|(handle,cost,bonus)|json!({"source":handle,"mana":mana+cost,"damage":raw+bonus*spells.len() as u32})).collect::<Vec<_>>();
    if spells.len() < 2 && boosted.is_empty() {
        return None;
    }
    Some(
        json!({"spell_handles":spells,"mana":mana,"damage":raw,"with_one_source":boosted,
    "note":"按现费和基础直伤估算，含法强，不计技能、连击和防护。法强随从须先下且留场。若选择此组合，用 choices 编号一次列完。"}),
    )
}

// Advisory costs only. Do not simulate damage, discounts or legality here.
fn resources(view: &PlayerObservation, catalog: &ContentCatalog, out: &mut Value) {
    use game_model::{CardKind, EffectOp::*};
    let mut hard = Vec::new();
    let mut burn = Vec::new();
    for c in &view.hand {
        let Some(d) = catalog.card(&c.card_id) else {
            continue;
        };
        if d.kind != CardKind::Spell {
            continue;
        }
        if d.effects.iter().any(|e| {
            matches!(
                e,
                Transform { .. }
                    | DestroyEnemyMinion
                    | DestroyDamagedEnemyMinion
                    | DestroyMinionWithAttackAtLeast { .. }
                    | DestroyMinionWithAttackAtMost { .. }
                    | DestroyMinionAndHealActingHero { .. }
            )
        }) {
            hard.push(c.handle);
        }
        if let Some(amount) = face_damage(d) {
            burn.push((c.handle, amount));
        }
    }
    if !hard.is_empty() {
        out["hard_removal_handles"] = json!(hard);
    }
    if !burn.is_empty() {
        out["burn_handle_base_damage"] = json!(burn);
        if let Some(estimate) = burn_estimate(view, catalog) {
            out["burn_estimate"] = estimate;
        }
    }
    let mut pairs = Vec::new();
    for (a, b) in [
        ("CS2_026", "NEW1_021"),
        ("CS2_024", "CS2_031"),
        ("EX1_571", "CS2_011"),
        ("EX1_591", "EX1_621"),
        ("EX1_619", "CS2_093"),
        ("EX1_567", "CS2_045"),
        ("EX1_095", "EX1_145"),
    ] {
        let held = |id: &str| view.hand.iter().find(|c| c.card_id.0 == id);
        if let (Some(x), Some(y)) = (held(a), held(b)) {
            pairs.push((x.handle, y.handle, u16::from(x.cost) + u16::from(y.cost)));
        }
    }
    if !pairs.is_empty() {
        out["combo_handles_current_cost"] = json!(pairs);
    }
}

pub(super) fn hints(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    inventory: &BTreeMap<CardId, [usize; 2]>,
    seen: Option<&BTreeMap<CardId, usize>>,
    curve: &[usize; 8],
) -> Value {
    let me = &view.players[view.viewer.index()];
    let other = view.viewer.other();
    let enemy = &view.players[other.index()];
    let own = profile(me.class, |id| {
        inventory.get(&CardId::from(id)).is_some_and(|n| n[0] > 0)
    });
    let mut out = json!({});
    if let Some((name, goal)) = own {
        out["deck_plan"] = json!([name, goal]);
    } else if curve.iter().sum::<usize>() > 0 {
        out["deck_plan"] = json!(if curve[..3].iter().sum::<usize>() >= 14 {
            "低费密集，争节奏并保留补场。"
        } else if curve[5..].iter().sum::<usize>() >= 9 {
            "高费偏多，优先活到强势回合。"
        } else {
            "按实际牌表判断制胜点，规划连续两回合曲线。"
        });
    }
    if let Some((name, _)) = profile(enemy.class, |id| {
        seen.is_some_and(|cards| cards.contains_key(&CardId::from(id)))
    }) {
        out["possible_opponent"] = json!(name);
    }
    if view.phase != game_model::Phase::Playing {
        return out;
    }
    resources(view, catalog, &mut out);
    let mana = next_mana(enemy);
    let risks: Vec<_> = threats(enemy.class)
        .iter()
        .filter_map(|&(id, kind)| {
            let id = CardId::from(id);
            let card = catalog.card(&id)?;
            if card.cost > mana {
                return None;
            }
            Some(json!([
                card.name,
                card.cost,
                kind,
                seen.and_then(|cards| cards.get(&id)).copied().unwrap_or(0)
            ]))
        })
        .collect();
    out["next_mana_estimate"] = json!({"own":next_mana(me),"enemy":mana});
    if !risks.is_empty() {
        out["possible_threats"] = json!(risks);
    }
    out.as_object_mut()
        .unwrap()
        .extend(endgame(view, catalog).as_object().unwrap().clone());
    out["enemy_hp_armor"] = json!(super::effective_health(enemy));
    out["own_hp_armor"] = json!(super::effective_health(me));
    out
}

// These are arithmetic checks against a single projected position, never
// alternate actions. The engine still owns damage, triggers and secrets.
fn end_damage(card: &game_model::CardDef, empty: bool) -> u64 {
    use game_model::EffectOp::*;
    card.end_of_turn
        .iter()
        .map(|effect| match effect {
            DamageAllOtherCharacters { amount } => u64::from(*amount),
            DamageRandomEnemyCharacter { amount } if empty => u64::from(*amount),
            _ => 0,
        })
        .sum()
}
fn fatigue(player: &PlayerView) -> u64 {
    if player.deck_count == 0 {
        u64::from(player.fatigue) + 1
    } else {
        0
    }
}
fn attack_value(player: &PlayerView, attacker: Target) -> u64 {
    match attacker {
        Target::Hero(_) => {
            u64::from(player.hero_attack_bonus)
                + player.weapon.as_ref().map_or(0, |w| u64::from(w.attack))
        }
        Target::Minion(h) => player
            .board
            .iter()
            .find(|m| m.handle == h)
            .map_or(0, |m| u64::from(m.attack)),
    }
}

fn pending_clear(enemy: &PlayerView, catalog: &ContentCatalog) -> bool {
    enemy.board.iter().any(|m| {
        !m.silenced
            && catalog.card(&m.card_id).is_some_and(|def| {
                def.start_of_turn
                    .contains(&game_model::StartTurnEffect::DestroyAllMinions)
            })
    })
}

fn card_warning(
    view: &PlayerObservation,
    card: &game_model::CardDef,
    clear: bool,
) -> Option<&'static str> {
    use game_model::EffectOp::*;
    let me = &view.players[view.viewer.index()];
    let enemy = &view.players[view.viewer.other().index()];
    if clear && card.kind == game_model::CardKind::Minion {
        return Some(
            "敌方回合开始可能消灭所有随从。检查能否先解除清场、立即斩杀，或战吼和亡语是否值得投入",
        );
    }
    match card.effects.as_slice() {
        [DamageEqualToArmor] if me.armor == 0 && me.spell_damage == 0 => {
            Some("护甲和法强均为零，预计伤害为零")
        }
        [FreezeMinions {
            scope: game_model::MinionScope::Enemy,
        }] if enemy.board.iter().all(|m| m.frozen) => {
            Some("没有未冻结的敌方随从，重复冻结没有新增目标")
        }
        _ => None,
    }
}

fn endgame(view: &PlayerObservation, catalog: &ContentCatalog) -> Value {
    let mut out = json!({});
    let me = &view.players[view.viewer.index()];
    let other = view.viewer.other();
    let enemy = &view.players[other.index()];
    let clear = pending_clear(enemy, catalog);
    if clear {
        out["enemy_start_clear"] = json!("若清场来源仍在场且未被沉默，敌方回合开始将消灭所有随从");
    }
    let mut hits = Vec::new();
    for l in &view.legal_actions {
        if let Action::Attack {
            attacker,
            defender: Target::Hero(p),
        } = l.action
        {
            if p == other && !hits.iter().any(|(a, _)| *a == attacker) {
                hits.push((attacker, attack_value(me, attacker)));
            }
        }
    }
    let direct: u64 = hits.iter().map(|(_, n)| n).sum();
    out["face_attack_once"] = json!(direct);
    if !hits.is_empty() {
        out["face_attack_sources"] = json!(hits);
    }
    if !enemy.secrets.is_empty()
        && enemy.class == Class::Mage
        && hits.len() > 1
        && direct as i64 >= super::effective_health(enemy)
    {
        out["secret_check"] =
            json!("若有寒冰屏障，比较攻击顺序，先压低生命再用小伤害破冰。奥秘身份未知。");
    }
    let tick: u64 = me
        .board
        .iter()
        .filter(|m| !m.silenced)
        .filter_map(|m| catalog.card(&m.card_id))
        .map(|c| end_damage(c, enemy.board.is_empty()))
        .sum();
    let next = fatigue(enemy);
    if next > 0 {
        out["enemy_next_fatigue"] = json!(next);
    }
    if fatigue(me) > 0 {
        out["own_next_fatigue"] = json!(fatigue(me));
    }
    if tick > 0 {
        out["enemy_end_damage_if_unchanged"] = json!(tick);
    }
    let mut warnings = Vec::new();
    let mut extra = Vec::new();
    let mut spells = Vec::new();
    for c in &view.hand {
        if !view
            .legal_actions
            .iter()
            .any(|a| matches!(a.action,Action::PlayCard{card,..} if card==c.handle))
        {
            continue;
        }
        let Some(def) = catalog.card(&c.card_id) else {
            continue;
        };
        if let Some(reason) = card_warning(view, def, clear) {
            warnings.push((c.handle, reason));
        }
        let damage = end_damage(def, enemy.board.is_empty());
        if damage > 0 {
            extra.push((c.handle, damage, tick + next + damage));
        }
        if def.kind == game_model::CardKind::Spell {
            use game_model::EffectOp::*;
            for effect in &def.effects {
                let base = match effect {
                    DamageEqualToArmor => me.armor,
                    Damage { amount, .. } | DamageMinions { amount, .. } => u32::from(*amount),
                    _ => continue,
                };
                spells.push((c.handle, base.saturating_add(u32::from(me.spell_damage))));
            }
        }
    }
    if !extra.is_empty() {
        out["end_sources"] = json!(extra);
    }
    if !warnings.is_empty() {
        out["check_cards"] = json!(warnings);
    }
    if !spells.is_empty() {
        out["spell_handle_raw_damage"] = json!(spells);
    }
    out
}

pub(super) fn review(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    action: &Action,
) -> Option<&'static str> {
    if view.phase != game_model::Phase::Playing {
        return None;
    }
    let me = &view.players[view.viewer.index()];
    let enemy = &view.players[view.viewer.other().index()];
    match action {
        Action::PlayCard { card, .. } => {
            let held = view.hand.iter().find(|c| c.handle == *card)?;
            card_warning(
                view,
                catalog.card(&held.card_id)?,
                pending_clear(enemy, catalog),
            )
        }
        Action::Attack {
            attacker,
            defender: Target::Hero(p),
        } if *p == view.viewer.other()
            && !enemy.immune
            && enemy.class == Class::Mage
            && !enemy.secrets.is_empty() =>
        {
            let first = attack_value(me, *attacker) as i64;
            let hp = super::effective_health(enemy);
            view.legal_actions
                .iter()
                .any(|l| match l.action {
                    Action::Attack {
                        attacker: a,
                        defender: Target::Hero(t),
                    } if t == *p => {
                        let larger = attack_value(me, a) as i64;
                        larger > first && larger < hp && larger + first >= hp
                    }
                    _ => false,
                })
                .then_some("法师有未知奥秘，比较两次攻击的先后顺序，防止过早触发寒冰屏障")
        }
        Action::EndTurn => {
            let facts = endgame(view, catalog);
            if facts["end_sources"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|r| r[2].as_i64().unwrap_or(0) >= super::effective_health(enemy))
            }) {
                return Some("可能存在回合结束伤害加疲劳的斩杀，请核算双方血甲与触发顺序");
            }
            if me.spell_damage > 0
                && !enemy.immune
                && burn_estimate(view, catalog).is_some_and(|facts| {
                    facts["spell_handles"]
                        .as_array()
                        .is_some_and(|spells| spells.len() >= 2)
                })
            {
                return Some("法强已在场，剩余法力够打多张直伤。核对 burn_estimate 的伤害和留牌收益，再决定是否结束");
            }
            if facts["face_attack_once"].as_u64().unwrap_or(0) > 0 && !enemy.immune {
                return Some("尚有可攻击敌方英雄的单位，检查漏攻、武器耐久和奥秘风险");
            }
            // A deliberate pass into lethal fatigue is not an idle turn.
            if me.mana >= 4
                && (fatigue(enemy) as i64) < super::effective_health(enemy)
                && me.mana == me.max_mana
                && !me.power_used
                && me.cards_played_this_turn == 0
                && view.legal_actions.iter().any(|l| {
                    matches!(
                        l.action,
                        Action::PlayCard { .. } | Action::UseHeroPower { .. }
                    )
                })
            {
                return Some("仍有整回合法力，检查是否需要保命、铺场或使用技能");
            }
            None
        }
        _ => None,
    }
}
