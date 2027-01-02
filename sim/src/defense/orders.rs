//! The player's orders: building, the frontier and the legacy, the ways and the trials, upgrades and forks,
//! restoring, buying; the army coming out of the core, the swarm's hatching.

use super::*;

impl Defense {
    // ---------------------------------------------------------------- orders

    /// An order given before the next round; false (and nothing done) if it cannot be.
    pub fn order(&mut self, o: Order) -> bool {
        let ok = match &o {
            Order::Build { key, x, y } => self.build(key, *x, *y),
            Order::Upgrade { b } => self.upgrade(*b),
            Order::Fork { b, f } => self.take_fork(*b, *f),
            Order::Cast { key } => {
                if self.can_cast(key) {
                    self.run.money -= self.cast_price(key);
                    self.queue.push(key.clone());
                    true
                } else {
                    false
                }
            }
            Order::Buy { i, to } => self.buy(*i, to.as_ref()),
            Order::BuyArtifact { i } => {
                let Some(mut shop) = self.shop.take() else { return false };
                let ok = self.run.buy_artifact(&mut shop, *i);
                self.shop = Some(shop);
                if ok {
                    self.refit_all();
                }
                ok
            }
            Order::Reroll => {
                let Some(mut shop) = self.shop.take() else { return false };
                let ok = self.run.reroll(&mut shop);
                self.shop = Some(shop);
                ok
            }
            Order::Grow { key } => {
                if !self.growth.contains(key) {
                    return false;
                }
                let before = self.run.army.len();
                self.run.grow(key);
                self.growth.clear();
                // Пси-купол: the spires standing take it up at once
                if key == "mind_dome" {
                    for b in 0..self.buildings.len() {
                        let u = self.buildings[b].unit;
                        if self.buildings[b].key == "psi" && !self.buildings[b].ruined && !self.bt.units[u].t.has(Trait::Dome) {
                            self.bt.units[u].t.traits.push(Trait::Dome);
                        }
                    }
                }
                // a sortie's growth on top of the boss's: offered next
                if self.grow_more > 0 {
                    self.grow_more -= 1;
                    self.growth = self.run.growth_offer();
                }
                self.refit_all();
                let core = self.core();
                for m in before..self.run.army.len() {
                    self.come_out_or_wait(m, core);
                }
                true
            }
            Order::Charge => {
                if self.can_charge() {
                    let r = data::defense();
                    self.charge_until = self.bt.round + r.charge_rounds;
                    self.charge_ready = self.bt.round + r.charge_every;
                    true
                } else {
                    false
                }
            }
            Order::Call => {
                let gain = self.call_gain();
                if gain > 0 {
                    self.next_wave = self.bt.round + 1;
                    let pay = self.greed(gain as f32 * data::defense().call_pay);
                    self.pay(pay, Src::Call);
                    self.stats.called += 1;
                    true
                } else {
                    false
                }
            }
            Order::Restore { b } => self.restore(*b),
            Order::Shift { s } => self.take_shift(*s),
            Order::Road { i } => self.take_road(*i),
            Order::Sortie { option, golems, brood } => self.sortie(*option, golems, *brood),
            Order::Take { i, to } => self.take(*i, to.as_ref()),
            Order::Demolish { b } => self.demolish(*b),
            Order::MoveModule { from, j, to } => {
                let ok = self.workshop_open() && self.run.move_module(*from, *j, *to);
                if ok {
                    self.refit_all();
                }
                ok
            }
            Order::Melt { from, j, to, k } => {
                let ok = self.workshop_open() && self.run.melt(*from, *j, *to, *k);
                if ok {
                    self.refit_all();
                }
                ok
            }
            Order::SwapCores { a, b } => {
                let ok = self.workshop_open() && self.run.swap_cores(*a, *b);
                if ok {
                    self.refit_all();
                }
                ok
            }
            Order::Digest { key } => self.digest(key),
            Order::Dawn => {
                let ok = self.lull.is_some();
                if ok {
                    self.dawn();
                }
                ok
            }
        };
        if ok {
            self.orders.push((self.bt.round, o));
        }
        ok
    }

    pub(super) fn build(&mut self, key: &str, x: i32, y: i32) -> bool {
        if !self.can_build(key, x, y) {
            return false;
        }
        let price = self.price(key);
        if !self.put(key, x, y, price) {
            return false;
        }
        self.run.money -= price;
        self.stats.built += 1;
        true
    }

    /// A building of `key` put at `(x, y)` (where it fits), `paid` for.
    pub(super) fn put(&mut self, key: &str, x: i32, y: i32, paid: i32) -> bool {
        let def = data::building(key);
        let Some(u) = self.bt.arrive(0, def.body.clone(), x, y, 0) else { return false };
        self.buildings.push(Building { key: key.to_string(), unit: u, level: 1, casting: None, fired: false, ruined: false, grown: 0, paid, laid: 0, fork: 0, fed: 0, forged: 0.0 });
        self.track();
        if key == "psi" {
            self.deeds.spires += 1;
        }
        if key == "dok" {
            self.refit_all();
        }
        true
    }

    /// The frontier defended (none: the open field).
    pub fn frontier(&self) -> Option<&'static Frontier> {
        data::frontier(&self.front)
    }

    /// Наследие (DEFENSE.md, «Наследие»): what this defense leaves to the next of its leader. The swarm — a strain:
    /// the mutation it took first, it lived with it longest (a graft, which needs its mutation under it, never). The
    /// Foundry — a blueprint: its best module (the highest level; of those, the first golem's first), not a core, not
    /// a leader's own.
    pub fn legacy(&self) -> Option<String> {
        match self.run.class {
            Class::Swarm => self.run.mutations.iter().map(|(k, _)| k).find(|k| data::mutation(k).is_some_and(|m| m.on.is_none())).cloned(),
            Class::Foundry => {
                let own = |k: &str| data::finds().modules.iter().any(|f| f.key == k && (f.core || f.leader.is_some()));
                let mut best: Option<(u8, &String)> = None;
                for m in &self.run.army {
                    for (j, k) in m.mods.iter().enumerate() {
                        if !own(k) && best.is_none_or(|(lv, _)| m.level(j) > lv) {
                            best = Some((m.level(j), k));
                        }
                    }
                }
                best.map(|(_, k)| k.clone())
            }
        }
    }

    /// The defense begun with a legacy of its leader's (`legacy` of one before): the swarm born with the strain, the
    /// leader golem — else the first golem it fits — with the blueprint, at the first level. False where it does not
    /// fit (then nothing changes).
    pub fn inherit(&mut self, key: &str) -> bool {
        let find = match self.run.class {
            Class::Swarm => Find::Mutation(key.to_string()),
            Class::Foundry => Find::Module(key.to_string()),
        };
        let o = Offer { key: key.to_string(), units: vec![], price: 0, find };
        let targets = self.run.targets(&o);
        let leader = targets.iter().find(|t| matches!(t, Target::Member(i) if self.run.is_leader(&self.run.army[*i]))).cloned();
        let Some(to) = leader.or_else(|| targets.first().cloned()) else { return false };
        if !self.run.take_find(&o, Some(&to)) {
            return false;
        }
        self.refit_all();
        true
    }

    /// Уклад (ways.ron; docs/DEFENSE.md, «Испытания героев и уклады»): the hero's way taken before the first wave —
    /// the summits it brings, the rules it sets; false if it is not the hero's or the defense has begun.
    pub fn take_way(&mut self, key: &str) -> bool {
        let Some(w) = data::way(key) else { return false };
        if w.leader != self.leader() || self.wave > 0 || !self.run.way.is_empty() {
            return false;
        }
        self.run.way = key.to_string();
        for g in &w.grow {
            self.run.grow(g);
        }
        match key {
            "w_forge" => self.run.forge_awake = true,
            // Последний из рода: the Colossus a rank up
            "w_last" => {
                if let Some(m) = self.run.army.iter().position(|m| self.run.is_leader(m)) {
                    rank_up(&mut self.run.army[m].t);
                }
            }
            "w_sated" => self.bt.stunted[0] = true,
            "w_yard" => self.bt.yard[0] = true,
            _ => {}
        }
        // the bodies the summits bring out (a mason), the leader's body anew
        let (army, idx) = self.run.fighters();
        let have: Vec<usize> = self.member_of.iter().flatten().copied().collect();
        for (j, t) in army.iter().enumerate() {
            if !have.contains(&idx[j]) {
                let at = self.core();
                let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
                if let Some(u) = self.bt.arrive(0, t.clone(), x + f, y + f / 2, 6) {
                    self.track();
                    self.member_of[u] = Some(idx[j]);
                }
            }
        }
        self.refit_all();
        true
    }

    /// Whether a building of `key` may stand in this defense at all: its class's, not shut by the way, opened.
    pub fn allowed(&self, key: &str) -> bool {
        self.buildable().iter().any(|b| b.key == key)
    }

    /// Whether the defense goes by way `key`.
    pub(super) fn way(&self, key: &str) -> bool {
        self.run.way == key
    }

    /// A trial (ways.ron): how much of its deed this defense has done, and how much it needs.
    pub fn trial(&self, w: &data::Way) -> (u32, u32) {
        let t = &self.bt.tally[0];
        // (held: Сход broken)
        let held = self.won;
        match w.deed {
            Deed::LeaderKills => (self.deeds.leader_kills, w.n),
            Deed::LeaderStreak => (self.deeds.best_streak.max(self.deeds.streak), w.n),
            Deed::BuildingKills => (t.building_kills, w.n),
            Deed::Raised => (self.run.raised, w.n),
            // (the buildings lost; Сход broken — or as many as needed are not enough)
            Deed::LostHeld => (if held { self.stats.lost_buildings } else { self.stats.lost_buildings.min(w.n.saturating_sub(1)) }, w.n),
            Deed::WallDamage => (self.deeds.wall_damage, w.n),
            Deed::Restored => (self.stats.restored, w.n),
            Deed::Hatched => (self.stats.hatched, w.n),
            Deed::Muddled => (t.muddled, w.n),
            Deed::SpireHeld => (u32::from(self.deeds.dome), 1),
            Deed::Meals => (t.meals, w.n),
            Deed::ThirdStage => (u32::from(self.deeds.third), 1),
            Deed::Infected => (t.infected, w.n),
            Deed::PlagueLarvae => (t.plague_larvae, w.n),
        }
    }

    /// The hero's ways whose trials this defense has met.
    pub fn trials_met(&self) -> Vec<&'static str> {
        data::ways_of(self.leader()).into_iter().filter(|w| {
            let (have, need) = self.trial(w);
            have >= need
        }).map(|w| w.key.as_str()).collect()
    }

    pub(super) fn upgrade(&mut self, b: usize) -> bool {
        if b >= self.buildings.len() || self.buildings[b].ruined || self.buildings[b].level >= MAX_LEVEL || self.over {
            return false;
        }
        let price = self.upgrade_price(b);
        if self.run.money < price {
            return false;
        }
        self.run.money -= price;
        self.buildings[b].paid += price;
        self.buildings[b].level += 1;
        let body = self.building_body(b);
        let u = self.buildings[b].unit;
        self.bt.refit(u, body);
        if self.buildings[b].key == "dok" {
            self.refit_all();
        }
        true
    }

    /// Развилка: building `b` from I to II, its way `f` taken (for the price of a level).
    pub(super) fn take_fork(&mut self, b: usize, f: u8) -> bool {
        let ok = b < self.buildings.len() && self.buildings[b].level == 1 && (1..=2).contains(&f) && data::building(&self.buildings[b].key).forks.len() == 2;
        if !ok || !self.upgrade(b) {
            return false;
        }
        self.buildings[b].fork = f;
        let body = self.building_body(b);
        let u = self.buildings[b].unit;
        self.bt.refit(u, body);
        true
    }

    /// The way building `b` took at level II (its key in `forks`; empty — none).
    pub fn fork_of(&self, b: usize) -> &'static str {
        let bl = &self.buildings[b];
        match bl.fork {
            0 => "",
            f => data::building(&bl.key).forks.get(f as usize - 1).map_or("", |s| s.as_str()),
        }
    }

    /// Whether a standing building `b` took fork `key`.
    pub(super) fn forked(&self, b: usize, key: &str) -> bool {
        !self.buildings[b].ruined && self.fork_of(b) == key
    }

    /// Whether a building that took fork `key` stands.
    pub(super) fn any_fork(&self, key: &str) -> bool {
        (0..self.buildings.len()).any(|b| self.forked(b, key) && self.bt.units[self.buildings[b].unit].present())
    }

    /// Ruin `b` built again where it stood: at its level, whole, for `restore` of its worth.
    pub(super) fn restore(&mut self, b: usize) -> bool {
        self.restore_with(b, false)
    }

    /// A ruin built again — for nothing (`free`: Артель мастеров) or for its price.
    pub(super) fn restore_with(&mut self, b: usize, free: bool) -> bool {
        if !self.restorable(b) {
            return false;
        }
        let price = if free { 0 } else { self.restore_price(b) };
        if self.run.money < price {
            return false;
        }
        let (x, y) = (self.bt.units[self.buildings[b].unit].x, self.bt.units[self.buildings[b].unit].y);
        let body = self.building_body(b);
        let Some(u) = self.bt.arrive(0, body, x, y, 0) else { return false };
        self.run.money -= price;
        let bl = &mut self.buildings[b];
        bl.paid += price;
        bl.unit = u;
        bl.ruined = false;
        bl.fired = false;
        bl.casting = None;
        self.stats.restored += 1;
        self.track();
        if self.buildings[b].key == "dok" {
            self.refit_all();
        }
        true
    }

    pub(super) fn buy(&mut self, i: usize, to: Option<&Target>) -> bool {
        let Some(mut shop) = self.shop.take() else { return false };
        let Some((o, sold)) = shop.offers.get(i).cloned() else {
            self.shop = Some(shop);
            return false;
        };
        let ok = match (&o.find, self.run.class) {
            // a clutch of the swarm: the bodies hatch at once (past the limit — the hive takes them in later)
            (Find::Units, Class::Swarm) => {
                if sold || self.run.money < o.price {
                    false
                } else {
                    self.run.money -= o.price;
                    shop.offers[i].1 = true;
                    for _ in 0..o.units.len() {
                        if self.hatch_one().is_none() {
                            self.owed += 1;
                        }
                    }
                    true
                }
            }
            (Find::Units, Class::Foundry) => {
                let lead: u32 = o.units.iter().map(Run::lead_cost).sum();
                if self.lead_held() + lead > self.run.lead_cap() {
                    false
                } else {
                    let before = self.run.army.len();
                    let ok = self.run.buy_offer(&mut shop, i, None);
                    let core = self.core();
                    for m in before..self.run.army.len() {
                        self.come_out_or_wait(m, core);
                    }
                    ok
                }
            }
            _ => {
                let ok = self.run.buy_offer(&mut shop, i, to);
                if ok {
                    self.refit_all();
                }
                ok
            }
        };
        self.shop = Some(shop);
        ok
    }

    /// Every body of the player's army made again as the run has it now (a module, a mutation, an artifact, a growth).
    pub(super) fn refit_all(&mut self) {
        self.body = None;
        let body = self.swarm_body();
        let osob = data::osob().name;
        for u in 0..self.bt.units.len() {
            if self.bt.units[u].side != 0 || !self.bt.units[u].present() || self.bt.units[u].t.has(Trait::Building) {
                continue;
            }
            if let Some(m) = self.member_of.get(u).copied().flatten() {
                let t = self.member_body(m);
                self.bt.refit(u, t);
            } else if self.run.class == Class::Swarm && self.bt.units[u].t.name == osob && self.bt.units[u].t.is_army() {
                // a body of the swarm, not a ghost of the mirage in its likeness: made whole, a ghost would be a body
                // for nothing (and with the mirage of its own, twins of twins every wave)
                self.bt.refit(u, body.clone());
            }
        }
    }

    /// The swarm's body as it hatches now.
    pub(super) fn swarm_body(&mut self) -> Template {
        if self.body.is_none() {
            let m = Member { id: u32::MAX, t: data::osob(), broken: false, mods: vec![], levels: vec![], core: String::new() };
            let mut body = self.run.body(&m);
            body.hp += self.feast;
            self.body = Some(body);
        }
        self.body.clone().unwrap()
    }

    /// The bodies put on the field since the last look get their slot in `member_of` and `seen`.
    pub(super) fn track(&mut self) {
        let n = self.bt.units.len();
        self.member_of.resize(n, None);
        self.worth.resize(n, 0.0);
        self.loot.resize(n, 0.0);
        self.fell.resize(n, 0);
        self.ash.resize(n, false);
        self.fed.resize(n, 0);
        while self.seen.len() < n {
            let u = self.seen.len();
            let here = self.bt.units[u].present();
            self.seen.push(here);
            // born and fallen before the defense looked: never seen fall, still a carcass
            if !here && !self.bt.units[u].alive {
                self.dead.push(u);
            }
        }
    }

    /// Member `m` comes out of the core (cast, bought, back from the repair) — or out of `at`.
    pub(super) fn come_out_at(&mut self, m: usize, at: usize) -> Option<usize> {
        let kept = self.kept.filter(|k| k.0 == m);
        if kept.is_some() {
            // the Devourer comes back out of the hive fed
            self.run.fed = true;
        }
        let body = self.member_body(m);
        let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
        let u = self.bt.arrive(0, body, x + f, y + f / 2, 6)?;
        self.track();
        self.member_of[u] = Some(m);
        self.run.army[m].broken = false;
        // …and with the growth of the battle going on
        if let Some((_, growth, meals)) = kept {
            self.kept = None;
            let v = &mut self.bt.units[u];
            for _ in 0..growth {
                let gain = v.t.hp / 2;
                v.t.hp += gain;
                v.hp += gain;
            }
            v.growth = growth;
            v.meals = meals;
        }
        Some(u)
    }

    pub(super) fn come_out(&mut self, m: usize) -> Option<usize> {
        let core = self.core();
        self.come_out_at(m, core)
    }

    /// Member `m` out of `at` now — or, with no room there, it waits and comes out of the core as soon as there is.
    pub(super) fn come_out_or_wait(&mut self, m: usize, at: usize) -> Option<usize> {
        let u = self.come_out_at(m, at);
        if u.is_none() {
            self.run.army[m].broken = true;
            self.returning.push((m, self.bt.round + 1));
        }
        u
    }

    /// What clutch or Mother's incubator `b` lays a round (none for another building, a ruin): a clutch its level,
    /// one more beside a clutch, the incubators' levels beside it, one more beside a root-eater (Сытая кладка); an
    /// incubator its level.
    pub fn lay_rate(&self, b: usize) -> Option<u32> {
        let bl = self.buildings.get(b)?;
        if bl.ruined || !self.bt.units[bl.unit].present() {
            return None;
        }
        match bl.key.as_str() {
            "kladka" => {
                let rate = bl.level as u32 + u32::from(self.beside(bl.unit, "kladka") > 0) + self.beside_levels(bl.unit, "inkubator") + u32::from(self.beside(bl.unit, "korneed") > 0);
                // Скороспелки lay twice as often, Тяжёлая кладка half as often; the Mother's Кладка в падали and the
                // Plague's Чумной двор — half
                let rate = if self.way("w_carrion") || self.way("w_yard") { rate.div_ceil(2) } else { rate };
                Some(match self.fork_of(b) {
                    "skoro" => 2 * rate,
                    "tyazh" => rate.div_ceil(2),
                    _ => rate,
                })
            }
            "inkubator" => Some(bl.level as u32),
            _ => None,
        }
    }

    /// Запас яиц: what clutch `b` has left to lay till a wave is broken — a wave's rounds of its rate, less what it laid.
    pub fn eggs_left(&self, b: usize) -> Option<u32> {
        Some((self.lay_rate(b)? * data::defense().wave_rounds).saturating_sub(self.buildings[b].laid))
    }

    /// One body of the swarm hatched: at the nest nearest the enemy, else at the hive.
    pub(super) fn hatch_one(&mut self) -> Option<usize> {
        let at = self
            .buildings
            .iter()
            .filter(|b| !b.ruined && b.key == "gnezdo" && self.bt.units[b.unit].present())
            .max_by_key(|b| (self.bt.units[b.unit].x, b.unit))
            .map(|b| b.unit)
            .unwrap_or(self.core());
        self.hatch_at(at)
    }

    /// One body of the swarm hatched where `hatch_one` hatches, of kind `kind` (a clutch's fork).
    pub(super) fn hatch_one_as(&mut self, kind: Brood) -> Option<usize> {
        if kind == Brood::Body {
            return self.hatch_one();
        }
        let at = self
            .buildings
            .iter()
            .filter(|b| !b.ruined && b.key == "gnezdo" && self.bt.units[b.unit].present())
            .max_by_key(|b| (self.bt.units[b.unit].x, b.unit))
            .map(|b| b.unit)
            .unwrap_or(self.core());
        let body = self.brood(kind);
        let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
        let u = self.bt.arrive(0, body, x + f, y + f / 2, 5)?;
        self.track();
        self.stats.hatched += 1;
        Some(u)
    }

    /// The swarm leader's own body of `key` hatched (its own body, none of the swarm's mutations; the feast's health
    /// on it too): where the hive hatches — a cuckoo's chick (`Rear`) behind the wave's backs, the hindmost of it.
    pub(super) fn hatch_own(&mut self, key: &str) -> Option<usize> {
        let mut body = data::unit(key);
        body.hp += self.feast;
        let rear = body.has(Trait::Rear).then(|| self.bt.live().filter(|&k| self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.units[k].t.is_army()).max_by_key(|&k| (self.bt.units[k].x, k))).flatten();
        let (x, y) = match rear {
            Some(k) => (self.bt.units[k].x + self.bt.units[k].fp() + 1, self.bt.units[k].y),
            None => {
                let at = self
                    .buildings
                    .iter()
                    .filter(|b| !b.ruined && b.key == "gnezdo" && self.bt.units[b.unit].present())
                    .max_by_key(|b| (self.bt.units[b.unit].x, b.unit))
                    .map(|b| b.unit)
                    .unwrap_or(self.core());
                let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
                (x + f, y + f / 2)
            }
        };
        let u = self.bt.arrive(0, body, x.min(crate::battle::W - 2), y, 5)?;
        self.track();
        self.stats.hatched += 1;
        Some(u)
    }

    /// A golem just cast made what its kind is made: Подопытный — with `SUBJECT_START` of the Inventor's augments drawn at
    /// random; Сборный — bolted out of the fullest scrap heap's pile, `HOARD_PARTS` parts of it at most.
    pub(super) fn outfit(&mut self, m: usize) {
        let t = self.run.army[m].t.clone();
        if t.has(Trait::Subject) {
            for _ in 0..SUBJECT_START {
                self.experiment_on(m);
            }
        }
        if t.has(Trait::Hoard) {
            if let Some(b) = (1..self.buildings.len()).filter(|&b| self.buildings[b].key == "svalka" && !self.buildings[b].ruined).max_by_key(|&b| (self.buildings[b].grown, b)) {
                let n = self.buildings[b].grown.min(HOARD_PARTS);
                self.buildings[b].grown -= n;
                let t = &mut self.run.army[m].t;
                t.bonus += n as i32;
                t.hp += HOARD_HP * n as i32;
            }
        }
    }

    /// Подопытный: one more of the Inventor's augments on it (`SUBJECT_MOST` at most), drawn from those it has not.
    pub(super) fn experiment_on(&mut self, m: usize) {
        let mem = &self.run.army[m];
        if mem.mods.len() >= SUBJECT_MOST {
            return;
        }
        let frame = data::unit_key(&mem.t.name).unwrap_or("");
        let pool: Vec<String> = data::finds()
            .modules
            .iter()
            .filter(|f| !f.core && f.leader.as_deref() == Some(self.leader()) && (f.frames.is_empty() || f.frames.iter().any(|x| x == frame)))
            .filter(|f| !mem.mods.contains(&f.key))
            .map(|f| f.key.clone())
            .collect();
        if pool.is_empty() {
            return;
        }
        let k = pool[(self.rng.next_u64() % pool.len() as u64) as usize].clone();
        let mem = &mut self.run.army[m];
        mem.mods.push(k);
        mem.levels.push(1);
    }

    /// A wave broken: every Подопытный standing (not broken) takes one more augment.
    pub(super) fn experiment(&mut self) {
        for m in 0..self.run.army.len() {
            if !self.run.army[m].broken && self.run.army[m].t.has(Trait::Subject) {
                self.experiment_on(m);
            }
        }
    }

    /// A body of the swarm of kind `kind`: its body, a larva (a worker — none of the swarm's mutations), a rank up.
    pub(super) fn brood(&mut self, kind: Brood) -> Template {
        match kind {
            Brood::Body => self.swarm_body(),
            Brood::Larva => {
                let mut t = data::rabochaya();
                t.name = "Личинка".into();
                t
            }
            Brood::Big => {
                let mut t = self.swarm_body();
                rank_up(&mut t);
                t
            }
        }
    }

    /// Bodies of the swarm hatched round `(x, y)` (a nest's fork: under the ground behind the enemy, round one at it),
    /// under the limit; how many came out.
    pub(super) fn hatch_round(&mut self, n: u32, x: i32, y: i32) -> u32 {
        let mut out = 0;
        for _ in 0..n {
            if self.swarm_points() >= self.run.limit() {
                break;
            }
            let body = self.swarm_body();
            if self.bt.arrive(0, body, x, y, 3).is_none() {
                break;
            }
            out += 1;
        }
        self.track();
        self.stats.hatched += out;
        out
    }

    pub(super) fn hatch_at(&mut self, at: usize) -> Option<usize> {
        let body = self.swarm_body();
        let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
        let u = self.bt.arrive(0, body, x + f, y + f / 2, 5)?;
        self.track();
        self.stats.hatched += 1;
        Some(u)
    }

    /// The swarm's points on the field now (its leader is free).
    pub(super) fn swarm_points(&self) -> u32 {
        self.bt.points_of(0)
    }
}
