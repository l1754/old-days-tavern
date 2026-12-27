//! Soft preferences for close desktop decisions. Scoped to one observation.
//! The only history used here is the acting seat's own inventory and public plays.
use game_model::*;
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Freeze,
    Hand,
    Zoo,
    Miracle,
    Armor,
    Roar,
    HunterPressure,
    Bloodlust,
    Control,
    Circle,
    Mech,
}
pub fn style(class: Class, has: impl Fn(&str) -> bool) -> Option<Style> {
    use Class::*;
    Some(match class {
        Mage if has("EX1_295") && has("CS2_026") => Style::Freeze,
        Warlock if has("EX1_105") && has("EX1_620") => Style::Hand,
        Warlock if has("EX1_319") && (has("CS2_065") || has("EX1_316")) => Style::Zoo,
        Rogue if has("EX1_095") && has("EX1_145") => Style::Miracle,
        Warrior if has("EX1_410") && has("EX1_407") => Style::Armor,
        Druid if has("EX1_571") && has("CS2_011") => Style::Roar,
        Hunter if has("EX1_538") && has("EX1_539") => Style::HunterPressure,
        Shaman if has("CS2_046") => Style::Bloodlust,
        Paladin if has("EX1_619") && has("CS2_093") => Style::Control,
        Priest if has("EX1_591") && has("EX1_621") => Style::Circle,
        _ if has("GVG_006") && has("GVG_085") => Style::Mech,
        _ => return None,
    })
}

pub fn next_mana(p: &PlayerView) -> u8 {
    p.max_mana
        .saturating_add(1)
        .min(10)
        .saturating_sub(p.overload_pending)
}

pub fn threats(class: Class) -> &'static [(&'static str, &'static str)] {
    use Class::*;
    match class {
        Mage => &[
            ("CS2_029", "直伤"),
            ("CS2_028", "群伤冻结"),
            ("CS2_032", "清场"),
        ],
        Warrior => &[("CS2_112", "武器爆发"), ("EX1_407", "清场")],
        Druid => &[("CS2_012", "群伤"), ("CS2_011", "场攻爆发")],
        Warlock => &[("CS2_062", "群伤"), ("EX1_316", "随从爆发")],
        Rogue => &[("EX1_124", "连击直伤"), ("CS2_233", "武器群伤")],
        Hunter => &[("EX1_539", "野兽直伤"), ("EX1_538", "铺场反制")],
        Priest => &[("CS1_112", "群伤"), ("EX1_624", "直伤回血")],
        Shaman => &[("EX1_259", "群伤"), ("CS2_046", "场攻爆发")],
        Paladin => &[("CS2_093", "群伤"), ("CS2_097", "武器爆发")],
        _ => &[],
    }
}

#[derive(Clone, Copy, Default)]
pub struct Outlook {
    pub style: Option<Style>,
    pub clear_risk: bool,
    pub burst_risk: bool,
}
impl Outlook {
    pub fn read(
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        inventory: &BTreeMap<CardId, [usize; 2]>,
        seen: &BTreeMap<CardId, usize>,
    ) -> Self {
        let me = &view.players[view.viewer.index()];
        let foe = &view.players[view.viewer.other().index()];
        let mut plan = Self {
            style: style(me.class, |id| {
                inventory.get(&CardId::from(id)).is_some_and(|v| v[0] > 0)
            }),
            ..Self::default()
        };
        for &(id, _) in threats(foe.class) {
            let id = CardId::from(id);
            let Some(card) = catalog.card(&id) else {
                continue;
            };
            if card.cost > next_mana(foe) || seen.get(&id).copied().unwrap_or_default() >= 2 {
                continue;
            }
            if matches!(
                id.0.as_str(),
                "CS2_028"
                    | "CS2_032"
                    | "EX1_407"
                    | "CS2_012"
                    | "CS2_062"
                    | "CS2_233"
                    | "EX1_538"
                    | "CS1_112"
                    | "EX1_259"
                    | "CS2_093"
            ) {
                plan.clear_risk = true;
            } else {
                plan.burst_risk = true;
            }
        }
        plan
    }
    pub(crate) fn keep(self, id: &str) -> i32 {
        use Style::*;
        match (self.style, id) {
            (Some(Freeze), "CS2_023" | "EX1_096" | "NEW1_021") => 5,
            (Some(Freeze), "CS2_031") => -6,
            (Some(Hand), "EX1_105" | "EX1_620") => 11,
            (Some(Miracle), "EX1_145") => -4,
            (Some(Roar), "CS2_013" | "EX1_169") => 4,
            (Some(Mech), "GVG_006") => 4,
            (Some(Armor), "CS2_106") => 5,
            (Some(HunterPressure), "EX1_539") => -3,
            _ => 0,
        }
    }
    pub(crate) fn preference(
        self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        action: &Action,
    ) -> f64 {
        use Style::*;
        let me = &view.players[view.viewer.index()];
        let foe = &view.players[view.viewer.other().index()];
        let fragile = me.health.saturating_add(me.armor.min(100) as i32) <= 10;
        let enemy_damage = foe
            .board
            .iter()
            .filter(|m| !m.frozen && !m.expires_this_turn)
            .map(|m| u64::from(m.attack))
            .sum::<u64>();
        let defend = fragile && self.burst_risk
            || enemy_damage + 3 >= u64::from(me.health.max(0) as u32) + u64::from(me.armor);
        let press = matches!(
            self.style,
            Some(Zoo | Mech | HunterPressure | Bloodlust | Roar)
        );
        match action {
            Action::Attack {
                defender: Target::Hero(_),
                ..
            } if press && !defend => 0.7,
            Action::UseHeroPower { .. } if self.style == Some(Armor) && defend => 1.,
            Action::UseHeroPower { .. }
                if self.style == Some(Hand) && !defend && me.hand_count < 8 =>
            {
                0.7
            }
            Action::PlayCard { card, target, .. } => {
                let Some(slot) = view.hand.iter().find(|s| s.handle == *card) else {
                    return 0.;
                };
                let Some(d) = catalog.card(&slot.card_id) else {
                    return 0.;
                };
                let id = d.id.0.as_str();
                if defend {
                    return if d.keywords.contains(&Keyword::Taunt) {
                        1.5
                    } else {
                        0.
                    };
                }
                if d.kind == CardKind::Minion
                    && self.clear_risk
                    && me.board.len() >= 3
                    && d.deathrattle.is_empty()
                    && !d.keywords.contains(&Keyword::DivineShield)
                    && d.health <= 4
                    && me.hand_count <= 6
                {
                    return -2.5;
                }
                let next = next_mana(me);
                let ready = |other: &str| {
                    view.hand.iter().any(|s| {
                        let sum = u16::from(s.cost) + u16::from(slot.cost);
                        s.card_id.0 == other && sum > u16::from(me.mana) && sum <= u16::from(next)
                    })
                };
                match self.style {
                    Some(Freeze)
                        if matches!(id, "CS2_024" | "CS2_029" | "CS2_031")
                            && *target == Some(Target::Hero(view.viewer.other()))
                            && foe.health > 10 =>
                    {
                        -1.7
                    }
                    Some(Miracle)
                        if d.kind == CardKind::Spell
                            && slot.cost <= 1
                            && ready("EX1_095")
                            && !me
                                .board
                                .iter()
                                .any(|m| !m.silenced && m.card_id.0 == "EX1_095") =>
                    {
                        -2.
                    }
                    Some(Roar)
                        if id == "EX1_571" && ready("CS2_011")
                            || id == "CS2_011" && ready("EX1_571") =>
                    {
                        -1.7
                    }
                    Some(Bloodlust)
                        if d.overload > 0
                            && me.board.len() >= 2
                            && view.hand.iter().any(|s| {
                                s.card_id.0 == "CS2_046"
                                    && s.cost <= next
                                    && s.cost > next.saturating_sub(d.overload)
                            }) =>
                    {
                        -2.
                    }
                    Some(Control) if id == "EX1_619" && ready("CS2_093") && foe.board.len() < 3 => {
                        -1.6
                    }
                    Some(Circle)
                        if id == "EX1_621"
                            && ready("EX1_591")
                            && !me
                                .board
                                .iter()
                                .any(|m| !m.silenced && m.card_id.0 == "EX1_591") =>
                    {
                        -1.2
                    }
                    Some(Armor) if id == "EX1_407" && foe.board.len() <= 2 => -1.6,
                    _ if press && d.kind == CardKind::Minion && me.board.len() < 3 => 0.85,
                    _ => 0.,
                }
            }
            _ => 0.,
        }
    }
}
