use super::*;
impl Game {
    pub(super) fn rogue_rules(&self) -> bool {
        rules_profile(&self.content.identity().ruleset_id).is_some_and(|(level, _)| level >= 119)
    }
    pub(super) fn rogue_targets(&self, def: &CardDef, actor: PlayerId, targets: &mut Vec<Target>) {
        use EffectOp::*;
        for e in &def.effects {
            let friendly = match e {
                GrantStealth | ReturnFriendlyDiscount { .. } => Some(true),
                ReturnEnemyMinion | DestroyEnemyMinion | StrikeAdjacent => Some(false),
                DamageUndamaged { .. } => None,
                _ => continue,
            };
            targets.retain(|t| {
                let Target::Minion(h) = *t else { return false };
                let Some((owner, i)) = self.resolve(actor, h).and_then(|id| self.locate(id)) else {
                    return false;
                };
                match friendly {
                    Some(own) => (owner == actor) == own,
                    None => self.p(owner).board[i].damage == 0,
                }
            });
        }
    }
    pub(super) fn rogue_start(&mut self, actor: PlayerId, events: &mut Vec<Event>) {
        for player in &mut self.state.players {
            player.cards_played_this_turn = 0;
            player.next_spell_discount = 0;
            for m in &mut player.board {
                if m.concealed_until == Some(actor) {
                    m.stealth = false;
                    m.concealed_until = None;
                }
            }
        }
        let count = std::mem::take(&mut self.pm(actor).pending_head_cracks);
        for _ in 0..count {
            self.create_hand_card(actor, "EX1_137".into(), events)
        }
    }
    // Combo counts cards already played, including a spell that was countered.
    // The calling PlayCard has already incremented the counter.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rogue_effect(
        &mut self,
        actor: PlayerId,
        op: EffectOp,
        chosen: Option<InternalTarget>,
        spell: bool,
        source: Option<EntityId>,
        origin: Option<&LogSource>,
        events: &mut Vec<Event>,
    ) {
        use EffectOp::*;
        let prior = self.p(actor).cards_played_this_turn.saturating_sub(1);
        let combo = prior > 0;
        let bonus = if spell {
            u32::from(self.spell_damage(actor))
        } else {
            0
        };
        let selected = match chosen {
            Some(InternalTarget::Minion(id)) => Some(id),
            _ => None,
        };
        let minion = selected.and_then(|id| self.locate(id));
        match op {
            DamageUndamaged { amount } => {
                if let Some(t) = chosen {
                    self.damage(t, u32::from(amount) + bonus, origin, events);
                }
            }
            ComboDamage {
                base,
                combo: enhanced,
            } => {
                if let Some(t) = chosen {
                    self.damage(
                        t,
                        u32::from(if combo { enhanced } else { base }) + bonus,
                        origin,
                        events,
                    );
                }
            }
            ComboDraw {
                base,
                combo: enhanced,
            } => {
                for _ in 0..if combo { enhanced } else { base } {
                    self.draw(actor, events);
                }
            }
            ComboAttack {
                base,
                combo: enhanced,
            } => {
                if let Some((p, i)) = minion {
                    let m = &mut self.pm(p).board[i];
                    m.attack_bonus = m.attack_bonus.saturating_add(u32::from(if combo {
                        enhanced
                    } else {
                        base
                    }));
                }
            }
            ComboSummon { card } => {
                if combo {
                    if let Some((p, i)) = source.and_then(|id| self.locate(id)) {
                        self.summon_token(p, &card, i + 1, events);
                    }
                }
            }
            ComboReturnNextTurn => {
                if combo {
                    let p = self.pm(actor);
                    p.pending_head_cracks = p.pending_head_cracks.saturating_add(1);
                }
            }
            StatsPerPriorCard { amount } => {
                if let Some((p, i)) = source.and_then(|id| self.locate(id)) {
                    let gain = prior.saturating_mul(amount.into());
                    let m = &mut self.pm(p).board[i];
                    m.attack_bonus = m.attack_bonus.saturating_add(gain);
                    priest_add_health_raw(m, gain);
                }
            }
            NextSpellDiscount { amount } => self.pm(actor).next_spell_discount = amount,
            ReturnFriendlyDiscount { amount } => {
                if let Some(id) = selected {
                    self.return_minion_to_owner_hand(id, 0, events);
                    for player in &mut self.state.players {
                        if let Some(card) = player.hand.iter_mut().find(|c| c.id == id) {
                            card.cost_reduction = card.cost_reduction.saturating_add(amount);
                        }
                    }
                }
            }
            ReturnEnemyMinion | ComboReturnMinion => {
                if let Some(id) = selected {
                    self.return_minion_to_owner_hand(id, 0, events);
                }
            }
            ReturnAllMinions => {
                let mut ordered: Vec<_> = self
                    .state
                    .players
                    .iter()
                    .flat_map(|p| p.board.iter().map(|m| (m.play_order, m.card.id)))
                    .collect();
                ordered.sort_by_key(|(order, id)| (*order, id.0));
                for (_, id) in ordered {
                    self.return_minion_to_owner_hand(id, 0, events);
                }
            }
            DestroyEnemyMinion => {
                if let Some(id) = selected {
                    self.checkpoint_with_destroyed(events, &[id]);
                }
            }
            GrantStealth => {
                if let Some((p, i)) = minion {
                    let m = &mut self.pm(p).board[i];
                    m.stealth = true;
                    m.concealed_until = None;
                }
            }
            ConcealFriendly => {
                for m in &mut self.pm(actor).board {
                    if !m.stealth {
                        m.stealth = true;
                        m.concealed_until = Some(actor);
                    }
                }
            }
            WeaponBurst => {
                if let Some(w) = &self.p(actor).weapon {
                    let amount = u32::from(self.weapon_attack(actor, w)) + bonus;
                    let enemy = actor.other();
                    let mut hits = vec![InternalTarget::Hero(enemy)];
                    hits.extend(
                        self.p(enemy)
                            .board
                            .iter()
                            .map(|m| InternalTarget::Minion(m.card.id)),
                    );
                    self.destroy_weapon(actor, events);
                    self.damage_batch(&hits, amount, origin, events);
                }
            }
            StrikeAdjacent => {
                if let Some((p, i)) = minion {
                    let board = &self.p(p).board;
                    let attacker = InternalTarget::Minion(board[i].card.id);
                    let amount = self.minion_attack(&board[i]);
                    let targets: Vec<_> = board
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| i.abs_diff(*j) == 1)
                        .map(|(_, m)| m.card.id)
                        .collect();
                    let src = self.attack_source(attacker);
                    let mut hits = vec![];
                    let mut destroyed = vec![];
                    for id in targets {
                        let t = InternalTarget::Minion(id);
                        let hit = self.damage_raw_unscaled(t, amount, src.as_ref(), events);
                        hits.push((t, hit));
                        if hit && self.poisonous(attacker) {
                            destroyed.push(id)
                        }
                        if hit && self.freezes_on_damage(attacker) {
                            self.freeze(t, events);
                        }
                    }
                    self.minion_damage_triggers(&hits, events);
                    if !destroyed.is_empty() {
                        self.checkpoint_with_destroyed(events, &destroyed)
                    }
                }
            }
            _ => unreachable!("closed Rogue effects"),
        }
    }
}
