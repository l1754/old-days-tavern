//! Mechanics shared by the 7234 card set. Only the authoritative session RNG
//! selects cards, random targets, and spare parts.
use super::*;
use InternalTarget::{Hero, Minion as Body};
use Workshop::*;

pub(super) fn has(def: &CardDef, ability: Workshop) -> bool {
    def.effects.contains(&EffectOp::Workshop { ability })
}
impl Game {
    pub(super) fn workshop(&self) -> bool {
        game_model::is_gvg_rules(&self.content.identity().ruleset_id)
    }
    pub(super) fn live_ability(&self, m: &Minion, a: Workshop) -> bool {
        !m.silenced && has(self.def(&m.card.card), a) && m.damage < self.minion_max_health(m)
    }
    pub(super) fn machine_count(&self, p: PlayerId, a: Workshop) -> usize {
        if !self.workshop() {
            return 0;
        }
        self.p(p)
            .board
            .iter()
            .filter(|m| self.live_ability(m, a))
            .count()
    }
    pub(super) fn has_mech(&self, p: PlayerId) -> bool {
        self.p(p).board.iter().any(|m| {
            self.def(&m.card.card).race == Some(Race::Mech) && m.damage < self.minion_max_health(m)
        })
    }
    fn bodies(&self, p: PlayerId) -> Vec<EntityId> {
        self.p(p)
            .board
            .iter()
            .filter(|m| m.damage < self.minion_max_health(m))
            .map(|m| m.card.id)
            .collect()
    }
    fn all_bodies(&self) -> Vec<EntityId> {
        [self.state.active, self.state.active.other()]
            .into_iter()
            .flat_map(|p| self.bodies(p))
            .collect()
    }
    fn pick<T: Clone>(&mut self, pool: &[T]) -> Option<T> {
        (!pool.is_empty()).then(|| pool[self.state.rng.below(pool.len())].clone())
    }
    fn random_definition(&mut self, filter: impl Fn(&CardDef) -> bool) -> Option<CardId> {
        let pool: Vec<_> = self
            .content
            .cards()
            .values()
            .filter(|c| c.collectible && filter(c))
            .map(|c| c.id.clone())
            .collect();
        self.pick(&pool)
    }
    fn spare(&mut self, p: PlayerId, ev: &mut Vec<Event>) {
        let n = self.state.rng.below(7) + 1;
        self.create_hand_card(p, CardId(format!("PART_{n:03}")), ev);
    }
    pub(super) fn manufactured(&mut self, card: CardId) -> CardInstance {
        let id = EntityId(self.state.next_entity);
        self.state.next_entity += 1;
        CardInstance {
            id,
            card,
            cost_reduction: 0,
            cost_increase: 0,
        }
    }
    fn shuffle_in(&mut self, p: PlayerId, card: CardInstance) {
        let at = self.state.rng.below(self.p(p).deck.len() + 1);
        self.pm(p).deck.insert(at, card);
    }
    fn append_token(&mut self, p: PlayerId, id: &str, ev: &mut Vec<Event>) {
        self.summon_token(p, &id.into(), self.p(p).board.len(), ev);
    }
    fn enemy_hit(&mut self, p: PlayerId, n: u32, origin: Option<&LogSource>, ev: &mut Vec<Event>) {
        let mut pool = vec![Hero(p.other())];
        pool.extend(self.bodies(p.other()).into_iter().map(Body));
        if let Some(t) = self.pick(&pool) {
            self.damage(t, n, origin, ev);
        }
    }
    fn is_rattle(&self, m: &Minion) -> bool {
        m.forest_deathrattles > 0
            || m.ancestral_spirits > 0
            || (!m.silenced && !self.def(&m.card.card).deathrattle.is_empty())
    }
    fn race_of(&self, id: EntityId) -> Option<Race> {
        let (p, i) = self.locate(id)?;
        self.def(&self.p(p).board[i].card.card).race
    }
    pub(super) fn workshop_effect(
        &mut self,
        p: PlayerId,
        a: Workshop,
        t: Option<InternalTarget>,
        source: Option<EntityId>,
        origin: Option<&LogSource>,
        ev: &mut Vec<Event>,
    ) {
        let q = p.other();
        let target = match t {
            Some(Body(id)) => self.locate(id).map(|(o, i)| (id, o, i)),
            _ => None,
        };
        let spell = u32::from(self.spell_damage(p));
        match a {
            Portal => {
                if let Some(card) = self.random_definition(|c| c.kind == CardKind::Minion) {
                    let len = self.p(p).hand.len();
                    self.create_hand_card(p, card, ev);
                    if let Some(c) = self.pm(p).hand.get_mut(len) {
                        c.cost_reduction = 3;
                    }
                }
            }
            Blastmage => {
                if self.has_mech(p) {
                    for _ in 0..4 {
                        self.enemy_hit(p, 1, origin, ev);
                    }
                }
            }
            Echo => {
                let ids: Vec<_> = self
                    .p(p)
                    .board
                    .iter()
                    .map(|m| m.card.card.clone())
                    .collect();
                for card in ids {
                    self.create_hand_card(p, card, ev);
                }
            }
            Lightbomb => {
                let hits: Vec<_> = self
                    .all_bodies()
                    .into_iter()
                    .map(|id| (Body(id), self.attack_value(Body(id)).saturating_add(spell)))
                    .collect();
                let landed: Vec<_> = hits
                    .into_iter()
                    .map(|(t, n)| (t, self.damage_raw(t, n, origin, ev)))
                    .collect();
                self.minion_damage_triggers(&landed, ev);
            }
            Blessing | Shrink | Repair | RepairHealth | Cloak | Demonheart | Recombine | Hemet
            | Crush | Recycle | SwapHealth => {
                let Some((id, o, i)) = target else { return };
                match a {
                    Blessing => {
                        self.grow_body(id, 2, 4);
                        self.pm(o).board[i].spell_damage_bonus += 1;
                    }
                    Shrink => {
                        *self.state.shrink.entry(id).or_default() += 2;
                    }
                    Repair | RepairHealth => {
                        if o == p && self.race_of(id) == Some(Race::Mech) {
                            if a == Repair {
                                self.grow_body(id, 2, 2)
                            } else {
                                self.grow_body(id, 0, 4)
                            }
                        }
                    }
                    Cloak => {
                        let m = &mut self.pm(o).board[i];
                        if !m.stealth {
                            m.stealth = true;
                            m.concealed_until = Some(p);
                        }
                    }
                    Demonheart => {
                        if o == p && self.race_of(id) == Some(Race::Demon) {
                            self.grow_body(id, 5, 5)
                        } else {
                            self.damage(Body(id), 5 + spell, origin, ev);
                        }
                    }
                    Recombine => {
                        let cost = self.def(&self.p(o).board[i].card.card).cost;
                        if let Some(card) =
                            self.random_definition(|c| c.kind == CardKind::Minion && c.cost == cost)
                        {
                            self.transform_minion(Body(id), &card, ev);
                        }
                    }
                    Hemet | Crush => self.checkpoint_with_destroyed(ev, &[id]),
                    Recycle => {
                        let mut card = self.pm(o).board.remove(i).card;
                        card.cost_reduction = 0;
                        card.cost_increase = 0;
                        self.shuffle_in(q, card);
                    }
                    SwapHealth => {
                        if let Some((s, j)) = source.and_then(|id| self.locate(id)) {
                            let h1 = self
                                .minion_max_health(&self.p(s).board[j])
                                .saturating_sub(self.p(s).board[j].damage);
                            let h2 = self
                                .minion_max_health(&self.p(o).board[i])
                                .saturating_sub(self.p(o).board[i].damage);
                            for (owner, k, h) in [(s, j, h2), (o, i, h1)] {
                                let m = &mut self.pm(owner).board[k];
                                m.damage = 0;
                                m.set_max_health =
                                    Some(h.saturating_sub(m.aura_health_bonus).max(1));
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
            Naaru => {
                if let Some(target) = t {
                    self.heal(target, 3, origin, ev);
                    let wounded = match target {
                        Hero(o) => self.p(o).health < i32::from(self.hero_max_health(o)),
                        Body(id) => self
                            .locate(id)
                            .is_some_and(|(o, i)| self.p(o).board[i].damage > 0),
                    };
                    if wounded {
                        self.append_token(p, "EX1_001", ev);
                    }
                }
            }
            CallPet | Experiment => {
                let before = self.p(p).hand.len();
                self.draw(p, ev);
                if let Some(c) = self.p(p).hand.get(before) {
                    let d = self.def(&c.card);
                    if a == CallPet && d.race == Some(Race::Beast) {
                        self.pm(p).hand[before].cost_reduction = 4;
                    } else if a == Experiment && d.kind == CardKind::Minion {
                        self.pm(p).hand[before].card = "GVG_092t".into();
                    }
                }
            }
            Oil | Barber => {
                if let Some(weapon) = &mut self.pm(p).weapon {
                    weapon.upgrades += if a == Oil { 3 } else { 1 };
                    ev.push(Event::WeaponUpgraded(p));
                }
                if a == Oil && self.p(p).cards_played_this_turn > 1 {
                    if let Some(id) = self.random_living_friend(p) {
                        self.grow_body(id, 3, 0);
                    }
                }
            }
            FeignDeath => {
                let mut bodies = self.p(p).board.clone();
                bodies.sort_by_key(|m| m.play_order);
                for m in bodies {
                    let Some((_, i)) = self.locate(m.card.id) else {
                        continue;
                    };
                    let mut effects = if m.silenced {
                        vec![]
                    } else {
                        self.def(&m.card.card).deathrattle.clone()
                    };
                    for _ in 0..m.forest_deathrattles {
                        effects.push(EffectOp::SummonToken {
                            card: "EX1_158t".into(),
                            count: 1,
                        });
                    }
                    for _ in 0..m.ancestral_spirits {
                        effects.push(EffectOp::SummonToken {
                            card: m.card.card.clone(),
                            count: 1,
                        });
                    }
                    let src = LogSource::Card {
                        owner: p,
                        card: m.card.card.clone(),
                    };
                    for _ in 0..if self.has_double_rattles(p) { 2 } else { 1 } {
                        self.run_deathrattle(p, &effects, i + 1, Some(&src), ev);
                    }
                }
            }
            Ancestors => {
                for o in [p, q] {
                    if self.p(o).board.len() >= 7 {
                        continue;
                    }
                    let pool: Vec<_> = self
                        .p(o)
                        .hand
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| self.def(&c.card).kind == CardKind::Minion)
                        .map(|(i, _)| i)
                        .collect();
                    if let Some(i) = self.pick(&pool) {
                        let c = self.pm(o).hand.remove(i);
                        self.summon_instance(o, c, self.p(o).board.len(), ev);
                    }
                }
            }
            ManaBoth => {
                for o in [p, q] {
                    let s = self.pm(o);
                    if s.max_mana < 10 {
                        s.max_mana += 1;
                        s.mana = (s.mana + 1).min(10);
                    }
                }
            }
            TreeLife => {
                let mut targets = vec![Hero(p), Hero(q)];
                targets.extend(self.all_bodies().into_iter().map(Body));
                for target in targets {
                    let missing = match target {
                        Hero(o) => {
                            (i32::from(self.hero_max_health(o)) - self.p(o).health).max(0) as u32
                        }
                        Body(id) => self
                            .locate(id)
                            .map_or(0, |(o, i)| self.p(o).board[i].damage),
                    };
                    if missing > 0 {
                        self.priest_heal(target, missing, origin, ev);
                    }
                }
            }
            Malorne => {
                let c = self.manufactured("GVG_035".into());
                self.shuffle_in(p, c);
            }
            Powermace => self.buff_mech(p, None),
            Crackle | Implosion => {
                if let Some(target) = t {
                    let n = spell
                        + if a == Crackle {
                            3 + self.state.rng.below(4) as u32
                        } else {
                            2 + self.state.rng.below(3) as u32
                        };
                    if self.damage(target, n, origin, ev) && a == Implosion {
                        for _ in 0..n
                            .saturating_mul(self.priest_damage_multiplier(origin))
                            .min(7)
                        {
                            self.append_token(p, "GVG_045t", ev);
                        }
                    }
                }
            }
            Neptulon => {
                for _ in 0..4 {
                    if let Some(card) = self.random_definition(|c| c.race == Some(Race::Murloc)) {
                        self.create_hand_card(p, card, ev);
                    }
                }
            }
            Glaive | Coghammer => {
                if let Some(id) = self.random_living_friend(p) {
                    if a == Glaive {
                        self.grow_body(id, 1, 0);
                    } else if let Some((o, i)) = self.locate(id) {
                        let m = &mut self.pm(o).board[i];
                        m.divine_shield = true;
                        m.granted_divine_shield = true;
                        m.granted_taunt = true;
                    }
                }
            }
            BeastKing | Exorcist => {
                if let Some(id) = source {
                    let n = if a == BeastKing {
                        self.bodies(p)
                            .into_iter()
                            .filter(|&x| x != id && self.race_of(x) == Some(Race::Beast))
                            .count()
                    } else {
                        self.p(q).board.iter().filter(|m| self.is_rattle(m)).count()
                    } as u32;
                    self.grow_body(id, n, if a == Exorcist { n } else { 0 });
                }
            }
            Sabotage => {
                if let Some(id) = self.random_living_friend(q) {
                    self.checkpoint_with_destroyed(ev, &[id]);
                }
                if self.p(p).cards_played_this_turn > 1 {
                    self.destroy_weapon(q, ev);
                }
            }
            Leaper | Quartermaster | Enhance => {
                for id in self.bodies(p) {
                    if Some(id) == source {
                        continue;
                    }
                    let Some((_, i)) = self.locate(id) else {
                        continue;
                    };
                    match a {
                        Leaper if self.race_of(id) == Some(Race::Mech) => self.grow_body(id, 2, 0),
                        Quartermaster if self.p(p).board[i].card.card.0 == "CS2_101t" => {
                            self.grow_body(id, 2, 2)
                        }
                        Enhance => match self.state.rng.below(3) {
                            0 => self.pm(p).board[i].granted_windfury = true,
                            1 => self.pm(p).board[i].granted_taunt = true,
                            _ => {
                                let m = &mut self.pm(p).board[i];
                                m.divine_shield = true;
                                m.granted_divine_shield = true;
                            }
                        },
                        _ => {}
                    }
                }
            }
            BouncingBlade => {
                for _ in 0..512 {
                    let pool = self.all_bodies();
                    if pool.iter().all(|id| {
                        self.locate(*id).is_some_and(|(o, i)| {
                            let m = &self.p(o).board[i];
                            m.immune_this_turn || m.minimum_health_one
                        })
                    }) {
                        break;
                    }
                    let Some(id) = self.pick(&pool) else { break };
                    self.damage(Body(id), 1 + spell, origin, ev);
                    if self.all_bodies().len() < pool.len() {
                        break;
                    }
                }
            }
            Mine => {
                let c = self.manufactured("GVG_056t".into());
                self.shuffle_in(q, c);
            }
            StealSecret => {
                let pool: Vec<_> = self
                    .p(q)
                    .secrets
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| !self.p(p).secrets.iter().any(|a| a.card.card == s.card.card))
                    .map(|(i, _)| i)
                    .collect();
                if self.p(p).secrets.len() < 5 {
                    if let Some(i) = self.pick(&pool) {
                        let mut s = self.pm(q).secrets.remove(i);
                        self.state.next_play_order += 1;
                        s.play_order = self.state.next_play_order;
                        self.pm(p).secrets.push(s);
                    }
                }
            }
            PartsBoth => {
                self.spare(p, ev);
                self.spare(q, ev);
            }
            SparePart => self.spare(p, ev),
            Fang => {
                if self
                    .bodies(p)
                    .iter()
                    .any(|&id| Some(id) != source && self.race_of(id) == Some(Race::Beast))
                {
                    if let Some(id) = source {
                        self.transform_minion(Body(id), &"GVG_080t".into(), ev);
                    }
                }
            }
            Purifier => {
                let targets: Vec<_> = self
                    .all_bodies()
                    .into_iter()
                    .filter(|&id| {
                        self.locate(id)
                            .is_some_and(|(o, i)| self.is_rattle(&self.p(o).board[i]))
                    })
                    .map(Body)
                    .collect();
                self.damage_batch(&targets, 2, origin, ev);
            }
            Technician => {
                if self.has_mech(p) {
                    if let Some(id) = source {
                        self.grow_body(id, 1, 1);
                        self.spare(p, ev);
                    }
                }
            }
            Bomb => {
                let n = 1 + self.state.rng.below(4) as u32;
                self.enemy_hit(p, n, origin, ev);
            }
            Blingtron => {
                for o in [p, q] {
                    if let Some(card) = self.random_definition(|c| c.kind == CardKind::Weapon) {
                        let c = self.manufactured(card);
                        self.equip_weapon(o, c, ev);
                    }
                }
            }
            // Passive abilities are dispatched by their own event windows.
            MechDiscount | DrawExplosion | Cogmaster | Mill | Drain | FelCannon | DemonShield
            | Wrench | PirateStealth | IronSensei | Trade | PartsOnHit | MurlocDraw
            | DoubleOnHit | Ogre | MechShield | Bolvar | Trogg | GreaterTrogg | Shadowboxer
            | PirateCannon | Anima | Siege | Sniper | Illuminator | Jeeves | Sapper | Watcher
            | Micro | Hobgoblin | Junkbot | Assemble | Mogor | Reaper | Thermaplugg | Gazlowe
            | Troggzor | Clockwork | Spellstopper | MineDraw | MegaWindfury => {}
        }
    }
    fn buff_mech(&mut self, p: PlayerId, except: Option<EntityId>) {
        let pool: Vec<_> = self
            .bodies(p)
            .into_iter()
            .filter(|&id| Some(id) != except && self.race_of(id) == Some(Race::Mech))
            .collect();
        if let Some(id) = self.pick(&pool) {
            self.grow_body(id, 2, 2);
        }
    }
}

impl Game {
    fn listeners(&self, p: PlayerId) -> Vec<(EntityId, Workshop)> {
        let mut queue = Vec::new();
        for m in &self.p(p).board {
            if m.silenced || m.damage >= self.minion_max_health(m) {
                continue;
            }
            for e in &self.def(&m.card.card).effects {
                if let EffectOp::Workshop { ability } = e {
                    queue.push((m.play_order, m.card.id, *ability));
                }
            }
        }
        queue.sort_by_key(|x| x.0);
        queue.into_iter().map(|(_, id, a)| (id, a)).collect()
    }
    pub(super) fn workshop_play(
        &mut self,
        p: PlayerId,
        d: &CardDef,
        paid: u8,
        ev: &mut Vec<Event>,
    ) {
        let q = p.other();
        for (id, a) in self.listeners(q) {
            if a == Mill {
                for _ in 0..3 {
                    if let Some(c) = self.pm(q).deck.pop() {
                        ev.push(self.burned_event(q, c.card.clone()));
                        self.pm(q).graveyard.push(c);
                    }
                }
            }
            if d.kind != CardKind::Spell {
                continue;
            }
            match a {
                Trogg | GreaterTrogg => self.grow_body(id, if a == Trogg { 1 } else { 2 }, 0),
                Troggzor => self.append_token(q, "GVG_068", ev),
                Trade if d.id.0 != "GVG_028t" => {
                    self.create_hand_card(q, d.id.clone(), ev);
                    self.create_hand_card(p, "GVG_028t".into(), ev);
                }
                _ => {}
            }
        }
        if d.kind == CardKind::Spell && paid == 1 {
            for _ in 0..self.machine_count(p, Gazlowe) {
                if let Some(card) = self.random_definition(|c| c.race == Some(Race::Mech)) {
                    self.create_hand_card(p, card, ev);
                }
            }
        }
    }
    pub(super) fn workshop_enter(&mut self, p: PlayerId, id: EntityId, d: &CardDef) {
        let n = self.state.bolvar.remove(&id).unwrap_or(0);
        let bonus = if d.attack == 1 && n == 0 {
            self.machine_count(p, Hobgoblin) as u32 * 2
        } else {
            0
        };
        if n + bonus > 0 {
            self.grow_body(id, n + bonus, bonus);
        }
    }
    pub(super) fn workshop_summon(&mut self, p: PlayerId, id: EntityId, ev: &mut Vec<Event>) {
        let race = self.race_of(id);
        for (other, a) in self.listeners(p) {
            if other == id {
                continue;
            }
            let Some((_, i)) = self.locate(other) else {
                continue;
            };
            match (a, race) {
                (MechShield, Some(Race::Mech)) => {
                    let m = &mut self.pm(p).board[i];
                    m.divine_shield = true;
                    m.granted_divine_shield = true;
                }
                (PirateStealth, Some(Race::Pirate)) => self.pm(p).board[i].stealth = true,
                (PirateCannon, Some(Race::Pirate)) => {
                    self.enemy_hit(p, 2, self.attack_source(Body(other)).as_ref(), ev)
                }
                _ => {}
            }
        }
    }
    pub(super) fn workshop_death(
        &mut self,
        p: PlayerId,
        c: &CardInstance,
        batch: &[EntityId],
        ev: &mut Vec<Event>,
    ) {
        self.state.shrink.remove(&c.id);
        let race = self.def(&c.card).race;
        let hand: Vec<_> = self
            .p(p)
            .hand
            .iter()
            .filter(|x| has(self.def(&x.card), Bolvar))
            .map(|x| x.id)
            .collect();
        for id in hand {
            *self.state.bolvar.entry(id).or_default() += 1;
        }
        for (id, a) in self.listeners(p) {
            if batch.contains(&id) || id == c.id {
                continue;
            }
            match (a, race) {
                (MurlocDraw, Some(Race::Murloc)) => self.draw(p, ev),
                (Junkbot, Some(Race::Mech)) => self.grow_body(id, 2, 2),
                _ => {}
            }
        }
        for (id, a) in self.listeners(p.other()) {
            if a == Thermaplugg && !batch.contains(&id) {
                self.append_token(p.other(), "EX1_029", ev);
            }
        }
    }
    pub(super) fn workshop_hit(&mut self, hits: &[(InternalTarget, bool)], ev: &mut Vec<Event>) {
        for &(t, landed) in hits {
            if !landed {
                continue;
            }
            match t {
                Hero(p) if p == self.state.active => {
                    for (id, a) in self.listeners(p) {
                        if a == Watcher {
                            self.grow_body(id, 2, 2);
                        }
                    }
                }
                Body(id) => {
                    if let Some((p, i)) = self.locate(id) {
                        let m = &self.p(p).board[i];
                        if m.silenced {
                            continue;
                        }
                        let d = self.def(&m.card.card);
                        if has(d, PartsOnHit) {
                            self.spare(p, ev);
                        } else if has(d, DoubleOnHit) {
                            self.grow_body(id, self.minion_attack(m), 0);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    pub(super) fn workshop_heal(&mut self, ev: &mut Vec<Event>) {
        for p in PlayerId::ALL {
            for (id, a) in self.listeners(p) {
                if a == Shadowboxer {
                    self.enemy_hit(p, 1, self.attack_source(Body(id)).as_ref(), ev);
                }
            }
        }
    }
    pub(super) fn workshop_armor(&mut self, p: PlayerId) {
        if self.workshop() {
            for (id, a) in self.listeners(p) {
                if a == Siege {
                    self.grow_body(id, 1, 0);
                }
            }
        }
    }
    pub(super) fn workshop_end(&mut self, actor: PlayerId, ev: &mut Vec<Event>) {
        for p in [actor, actor.other()] {
            for (id, a) in self.listeners(p) {
                if self.locate(id).is_none() {
                    continue;
                }
                let src = self.attack_source(Body(id));
                match a {
                    Jeeves => {
                        for _ in self.p(actor).hand.len()..3 {
                            self.draw(actor, ev);
                        }
                    }
                    Anima if self.bodies(p).len() == 1 => self.checkpoint_with_destroyed(ev, &[id]),
                    FelCannon if p == actor => {
                        let pool: Vec<_> = self
                            .all_bodies()
                            .into_iter()
                            .filter(|&x| self.race_of(x) != Some(Race::Mech))
                            .collect();
                        if let Some(x) = self.pick(&pool) {
                            self.damage(Body(x), 2, src.as_ref(), ev);
                        }
                    }
                    IronSensei if p == actor => self.buff_mech(p, Some(id)),
                    Illuminator if p == actor && !self.p(p).secrets.is_empty() => {
                        self.priest_heal(Hero(p), 4, src.as_ref(), ev)
                    }
                    _ => continue,
                }
                self.checkpoint(ev);
            }
        }
    }
    pub(super) fn workshop_start(&mut self, actor: PlayerId, ev: &mut Vec<Event>) {
        for p in [actor, actor.other()] {
            for (id, a) in self.listeners(p) {
                if self.locate(id).is_none() {
                    continue;
                }
                match a {
                    Micro => self.grow_body(id, 1, 0),
                    Assemble if actor == p => {
                        let ids: Vec<_> = self
                            .bodies(p)
                            .into_iter()
                            .filter(|&x| self.race_of(x) == Some(Race::Mech))
                            .collect();
                        if ids.len() >= 3 {
                            self.checkpoint_with_destroyed(ev, &ids);
                            self.append_token(p, "GVG_111t", ev);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    pub(super) fn workshop_bonus(&self, m: &Minion) -> u32 {
        if m.silenced || !self.workshop() {
            return 0;
        }
        let d = self.def(&m.card.card);
        if !has(d, Cogmaster) && !has(d, Sapper) {
            return 0;
        }
        let Some((p, _)) = self.locate(m.card.id) else {
            return 0;
        };
        if has(d, Cogmaster) && self.has_mech(p) {
            2
        } else if has(d, Sapper) && self.p(p.other()).hand.len() >= 6 {
            4
        } else {
            0
        }
    }
    pub(super) fn workshop_discount(&self, p: PlayerId, d: &CardDef) -> u8 {
        if !self.workshop() {
            return 0;
        }
        if has(d, Clockwork) {
            self.p(p.other()).hand.len() as u8
        } else if has(d, Crush) && self.p(p).board.iter().any(|m| m.damage > 0) {
            4
        } else if d.race == Some(Race::Mech) {
            self.machine_count(p, MechDiscount) as u8
        } else {
            0
        }
    }
}

impl Game {
    pub(super) fn protected_neighbor(&self, p: PlayerId, i: usize) -> bool {
        self.workshop()
            && self
                .p(p)
                .board
                .iter()
                .enumerate()
                .any(|(j, m)| j.abs_diff(i) == 1 && self.live_ability(m, Spellstopper))
    }
    pub(super) fn workshop_target(&self, p: PlayerId, d: &CardDef, t: Target) -> bool {
        let Target::Minion(h) = t else { return true };
        let Some((o, i)) = self.resolve(p, h).and_then(|id| self.locate(id)) else {
            return false;
        };
        if matches!(d.kind, CardKind::HeroPower | CardKind::Spell) && self.protected_neighbor(o, i)
        {
            return false;
        }
        let race = self.def(&self.p(o).board[i].card.card).race;
        if has(d, Repair) || has(d, RepairHealth) {
            o == p && race == Some(Race::Mech)
        } else if has(d, Cloak) || has(d, Recombine) {
            o == p
        } else if has(d, Recycle) {
            o != p
        } else if has(d, Hemet) {
            race == Some(Race::Beast)
        } else {
            true
        }
    }
    fn body_has(&self, t: InternalTarget, a: Workshop) -> bool {
        match t {
            Hero(p) => self
                .p(p)
                .weapon
                .as_ref()
                .is_some_and(|w| has(self.def(&w.card.card), a)),
            Body(id) => self.locate(id).is_some_and(|(p, i)| {
                let m = &self.p(p).board[i];
                !m.silenced && has(self.def(&m.card.card), a)
            }),
        }
    }
    pub(super) fn misdirect_ogre(
        &mut self,
        p: PlayerId,
        a: InternalTarget,
        d: InternalTarget,
    ) -> InternalTarget {
        if !self.body_has(a, Ogre)
            && !(matches!(a, Body(_))
                && PlayerId::ALL
                    .into_iter()
                    .any(|o| self.machine_count(o, Mogor) > 0))
        {
            return d;
        }
        let mut pool = vec![Hero(p.other())];
        pool.extend(self.bodies(p.other()).into_iter().map(Body));
        pool.retain(|&t| t != d);
        if !pool.is_empty() && self.state.rng.below(2) == 0 {
            self.pick(&pool).unwrap()
        } else {
            d
        }
    }
    pub(super) fn workshop_combat(
        &mut self,
        p: PlayerId,
        attacker: (InternalTarget, u32, bool),
        defender: (InternalTarget, u32, bool),
        ev: &mut Vec<Event>,
    ) {
        let (a, n, hit) = attacker;
        let (d, _, _) = defender;
        if self.body_has(a, Reaper) {
            if let Body(x) = d {
                if let Some((o, i)) = self.locate(x) {
                    let targets: Vec<_> = self
                        .p(o)
                        .board
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| i.abs_diff(*j) == 1)
                        .map(|(_, m)| Body(m.card.id))
                        .collect();
                    self.damage_batch(&targets, n, self.attack_source(a).as_ref(), ev);
                }
            }
        }
        for (o, (t, amount, landed)) in [(p, (a, n, hit)), (p.other(), defender)] {
            if landed && self.body_has(t, Drain) {
                self.priest_heal(Hero(o), amount, self.attack_source(t).as_ref(), ev);
            }
        }
    }
}
