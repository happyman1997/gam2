//! The lull after a boss (DEFENSE.md, «Затишье»): its shifts, the dawn, the roads of the next act, the
//! rest, the demolishing back, the digesting, a find taken.

use super::*;

impl Defense {
    // ---------------------------------------------------------------- the lull

    /// The lull begins (a boss broken, the field clear): its shifts till dawn, the next act's sky drawn (the scouting
    /// shows it), the next wave a long breather after its dawn — the rounds wait for it.
    pub(super) fn begin_lull(&mut self) {
        let r = data::defense();
        self.lull_due = false;
        self.pause = true;
        self.next_wave = self.bt.round + 1 + 3 * r.breather;
        let w = self.draw_weather();
        self.act_weather = Some(w);
        self.lull = Some(Lull { left: r.lull.shifts, ..Default::default() });
    }

    /// Dawn: the lull over, its finds not taken let go.
    pub(super) fn dawn(&mut self) {
        self.lull = None;
        self.finds.clear();
        self.pause = false;
    }

    /// A faction's sky: Heat's storms — a thunderstorm, an earthquake or the night; else clear.
    pub(super) fn draw_weather(&mut self) -> Weather {
        // a frontier's own sky, the whole defense long
        if let Some(w) = self.frontier().and_then(|f| f.sky) {
            return w;
        }
        if self.run.burdened(Burden::Storms) {
            [Weather::Storm, Weather::Quake, Weather::Night][self.rng.die(3) as usize - 1]
        } else {
            Weather::Clear
        }
    }

    /// Whether the lull's building shift is on: buildings pulled down for what they cost, levels up for half, ruins
    /// for nothing.
    pub fn building_works(&self) -> bool {
        self.lull.as_ref().is_some_and(|l| l.has(Shift::Build))
    }

    /// Whether the lull's workshop is open (the Foundry's: modules moved and melted, cores swapped).
    pub fn workshop_open(&self) -> bool {
        self.run.class == Class::Foundry && self.lull.as_ref().is_some_and(|l| l.has(Shift::Workshop))
    }

    /// Whether shift `s` can be taken now: the lull, a shift left, the deed not done yet — and something to do it with
    /// (a squad and an event for a sortie, a second road for the scouting, golems with modules or mutations for the
    /// workshop).
    pub fn can_shift(&self, s: Shift) -> bool {
        let Some(l) = &self.lull else { return false };
        if l.left == 0 || l.has(s) {
            return false;
        }
        match s {
            Shift::Sortie => self.squad_free() && !self.run.events_fit().is_empty(),
            Shift::Scout => self.second_road().is_some(),
            Shift::Workshop => match self.run.class {
                Class::Foundry => self.run.army.iter().any(|m| !m.mods.is_empty()) || self.run.army.iter().filter(|m| m.t.golem).count() >= 2,
                Class::Swarm => !self.run.mutations.is_empty() || !self.run.mutations_open().is_empty(),
            },
            _ => true,
        }
    }

    pub(super) fn take_shift(&mut self, s: Shift) -> bool {
        if !self.can_shift(s) {
            return false;
        }
        let r = data::defense();
        match s {
            Shift::Sortie => {
                // the event the squad goes into: one of those that fit, a chain's next link weighing three
                let fit = self.run.events_fit();
                let total: usize = fit.iter().map(|&(_, w)| w).sum();
                let mut k = self.run.roll(total);
                let mut id = fit[0].0;
                for (i, w) in fit {
                    if k < w {
                        id = i;
                        break;
                    }
                    k -= w;
                }
                if let Some(l) = &mut self.lull {
                    l.sortie = Some(id);
                }
            }
            Shift::Scout => {
                let k = self.next_act();
                let planned = self.act_at(k);
                let alt = self.second_road().expect("can_shift: a second road");
                let near = self.act_weather.unwrap_or(Weather::Clear);
                let skies: Vec<Weather> = [Weather::Storm, Weather::Quake, Weather::Night].into_iter().filter(|w| *w != near).collect();
                let far = skies[self.rng.die(skies.len() as u32) as usize - 1];
                if let Some(l) = &mut self.lull {
                    l.roads = vec![Road { faction: planned, weather: near, rich: false }, Road { faction: alt, weather: far, rich: true }];
                    l.road = 0;
                }
            }
            Shift::Workshop => {
                // the molt: three of the leader's pool to take one of
                if self.run.class == Class::Swarm {
                    self.finds = self.run.find(3, false);
                }
            }
            Shift::Night => {
                let mut shop = self.run.night_shop(r.lull.night_arts);
                if self.run.burdened(Burden::Scarce) {
                    shop.offers.pop();
                }
                self.shop = Some(shop);
                self.trader_until = self.bt.round + r.trader_rounds;
            }
            Shift::Rest => self.rest(),
            Shift::Build => {}
        }
        if let Some(l) = &mut self.lull {
            l.left -= 1;
            l.taken.push(s);
        }
        true
    }

    /// The next act (five waves each): the first no wave of which has come yet (a boss held the next wave back not
    /// long enough — the act after it has begun before the lull: the scouting looks one act on).
    pub(super) fn next_act(&self) -> usize {
        (self.wave as usize).div_ceil(BOSS_EVERY as usize)
    }

    /// Act `k`'s faction: the run's order, round and round (as `faction_of` makes it).
    pub(super) fn act_at(&self, k: usize) -> String {
        let a = &self.run.acts;
        if k < a.len() {
            a[k].clone()
        } else if a.len() >= 3 {
            a[a.len() - 3 + (k - a.len()) % 3].clone()
        } else {
            a[k % a.len()].clone()
        }
    }

    /// The road the scouting finds besides the one planned: a faction neither planned nor just fought (the next in the
    /// run's order first) — none if every act is one faction (the tools).
    pub(super) fn second_road(&self) -> Option<String> {
        let k = self.next_act();
        let planned = self.act_at(k);
        let last = k.checked_sub(1).map(|j| self.act_at(j));
        let ok = |f: &String| *f != planned && Some(f) != last.as_ref();
        (k + 1..k + 3).map(|j| self.act_at(j)).find(ok).or_else(|| data::rules().factions.iter().map(|f| f.key.clone()).find(ok))
    }

    /// The scouting's road `i` taken: the next act its faction (swapped with its place in the run's order), its sky,
    /// its pay; the next wave's plan drawn again for it.
    pub(super) fn take_road(&mut self, i: usize) -> bool {
        let Some(road) = self.lull.as_ref().and_then(|l| l.roads.get(i)).cloned() else { return false };
        let k = self.next_act();
        self.faction_of((k as u32 + 3) * BOSS_EVERY);
        if self.run.acts[k] != road.faction {
            match (k + 1..self.run.acts.len()).find(|&j| self.run.acts[j] == road.faction) {
                Some(j) => self.run.acts.swap(k, j),
                None => self.run.acts[k] = road.faction.clone(),
            }
        }
        self.act_weather = Some(road.weather);
        self.rich.retain(|&a| a != k);
        if road.rich {
            self.rich.push(k);
        }
        // the next wave's plan drawn again for its road, if it opens the act
        if self.wave as usize == k * BOSS_EVERY as usize {
            self.next_design = self.draw_design(self.wave + 1);
        }
        if let Some(l) = &mut self.lull {
            l.road = i;
        }
        true
    }

    /// Отдых: the base mended whole, the army's wounded whole; the broken out, the swarm hatched to its limit.
    pub(super) fn rest(&mut self) {
        for u in 0..self.bt.units.len() {
            let v = &self.bt.units[u];
            if v.side == 0 && v.present() {
                let hp = v.t.hp;
                self.bt.mend(u, u, hp);
            }
        }
        self.rest_army();
    }

    /// The broken golems and a fallen leader out now; the swarm hatched to its limit.
    pub(super) fn rest_army(&mut self) {
        let due: Vec<usize> = std::mem::take(&mut self.returning).into_iter().map(|r| r.0).collect();
        let round = self.bt.round;
        for m in due {
            if self.come_out(m).is_none() {
                self.returning.push((m, round + 1));
            }
        }
        if self.run.class == Class::Swarm {
            let limit = self.run.limit();
            for _ in 0..limit {
                if self.swarm_points() >= limit || self.hatch_one().is_none() {
                    break;
                }
            }
        }
    }

    /// Whether building `b` can be pulled down now: the lull's building shift, not the core.
    pub fn can_demolish(&self, b: usize) -> bool {
        self.building_works() && b > 0 && b < self.buildings.len()
    }

    /// What pulling building `b` down gives back: all that was paid for it (a ruin — nothing).
    pub fn demolish_back(&self, b: usize) -> i32 {
        self.buildings.get(b).map_or(0, |bl| if bl.ruined { 0 } else { bl.paid })
    }

    pub(super) fn demolish(&mut self, b: usize) -> bool {
        if !self.can_demolish(b) {
            return false;
        }
        let back = self.demolish_back(b);
        let bl = self.buildings.remove(b);
        self.bt.withdraw(bl.unit);
        self.seen[bl.unit] = false;
        // the golem being cast goes back to the head of the queue
        if let Some((k, _)) = bl.casting {
            self.queue.insert(0, k);
        }
        self.run.money += back;
        if bl.key == "dok" {
            self.refit_all();
        }
        true
    }

    /// The molt (the swarm's workshop): a mutation digested — given back whole, a graft on it too, its biomass back;
    /// one a lull.
    pub(super) fn digest(&mut self, key: &str) -> bool {
        let Some(l) = &self.lull else { return false };
        if self.run.class != Class::Swarm || !l.has(Shift::Workshop) || l.digested {
            return false;
        }
        let back = self.run.digest(key);
        if back == 0 {
            return false;
        }
        self.pay((DIGEST * back) as f32, Src::Lull);
        if let Some(l) = &mut self.lull {
            l.digested = true;
        }
        self.refit_all();
        true
    }

    /// A find of `finds` taken (a golem of it out of the core); an index past them lets them go.
    pub(super) fn take(&mut self, i: usize, to: Option<&Target>) -> bool {
        if self.finds.is_empty() {
            return false;
        }
        let Some(o) = self.finds.get(i).cloned() else {
            self.finds.clear();
            return true;
        };
        let before = self.run.army.len();
        if !self.run.take_find(&o, to) {
            return false;
        }
        self.finds.clear();
        let core = self.core();
        for m in before..self.run.army.len() {
            self.come_out_or_wait(m, core);
        }
        self.refit_all();
        true
    }
}
