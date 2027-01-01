//! The round of the defense and its waves: their budget, faction, design and bosses, as they come on.

use super::*;

impl Defense {
    // ---------------------------------------------------------------- the round

    /// One round of the defense: a wave if it is due, the base makes the army and does its deeds, the battle's round,
    /// then the fallen are counted. False once the core has fallen.
    pub fn step(&mut self) -> bool {
        if self.over {
            return false;
        }
        // the lull is over as the rounds go on again (its shifts not taken are lost)
        if self.lull.is_some() {
            self.dawn();
        }
        let round = self.bt.round + 1;
        // a wave still waiting to come on holds the next back; a boss broken — every next till the lull (those on the
        // field are broken first)
        if round >= self.next_wave && self.pending.is_empty() && !self.lull_due {
            self.send_wave();
            // the forks once a wave ready again: Подкоп, Засада, Аккумулятор, the spare parts' mechanic
            for b in 1..self.buildings.len() {
                if matches!(self.fork_of(b), "podkop" | "zasada" | "akkum" | "zapchasti") {
                    self.buildings[b].fired = false;
                }
            }
        }
        // Завал: the rubble crumbles away
        let gone: Vec<usize> = self.rubble.iter().filter(|r| r.1 <= round).map(|r| r.0).collect();
        self.rubble.retain(|r| r.1 > round);
        for k in gone {
            self.bt.withdraw(k);
        }
        if self.shop.is_some() && round > self.trader_until {
            self.shop = None;
        }
        self.bring_on();
        self.produce();
        self.deeds();
        // the army waits at its line while a wave comes on and when there is no one to fight; a wave that stands
        // off (shooters, a leader behind his men) it goes out after — and with an older wave still on the field it
        // does not go back to its line for the new one
        self.bt.charge = self.charging();
        self.bt.holding = !self.bt.charge && (self.waves.is_empty() || (self.waves.len() == 1 && round < self.wave_at + data::defense().hold_rounds));
        // the swarm's limit holds the larvae out of the enemy's bodies too
        self.bt.cap[0] = (self.run.class == Class::Swarm).then(|| self.run.limit());
        // with no wave on the field there is nothing to eat: the Devourer does not starve between battles
        if self.waves.is_empty() {
            self.feed();
        }
        self.bt.step();
        self.track();
        self.after_round();
        !self.over
    }

    /// The next wave: its number's strength on the class's curve, its act's faction, a boss every fifth.
    pub(super) fn send_wave(&mut self) {
        let r = data::defense();
        self.wave += 1;
        let n = self.wave;
        let kind = match n % BOSS_EVERY {
            0 => Kind::Boss,
            ELITE_AT => Kind::Elite,
            _ => Kind::Fight,
        };
        // five waves a faction, round and round the run's order
        let act = ((n - 1) / BOSS_EVERY) as usize;
        while self.run.acts.len() <= act {
            let k = self.run.acts[self.run.acts.len() - 3].clone();
            self.run.acts.push(k);
        }
        let budget = self.budget(n, kind) * r.wave_scale.get(class_key(self.run.class)).and_then(|m| m.get(&self.run.acts[act])).copied().unwrap_or(1.0);
        // Heat: storms — every faction comes under a sky: a thunderstorm, an earthquake or the night
        // (the scouted road's, drawn as the lull began)
        if (n - 1).is_multiple_of(BOSS_EVERY) {
            let w = match self.act_weather.take() {
                Some(w) => w,
                None => self.draw_weather(),
            };
            self.bt.set_weather(w);
        }
        // its plan, drawn ahead; the next one's now
        let key = self.run.acts[act].clone();
        let design: Option<data::WavePlan> =
            self.next_design.take().and_then(|k| r.plans.get(&key).and_then(|v| v.iter().find(|p| p.key == k)).cloned());
        self.design = design.as_ref().map(|p| p.key.clone());
        self.next_design = self.draw_design(n + 1);
        // the faction's later fighters join its waves from their circle on (a circle — the factions once round; the
        // siege's ram from the first)
        let circle = act as u32 / 3 + 1;
        let early = design.as_ref().is_some_and(|p| p.tier);
        let more: Vec<(Template, u32, u32)> = r
            .tiers
            .get(&key)
            .map(|v| v.iter().filter(|t| early || circle >= t.circle).map(|t| (data::unit(&t.unit), t.weight, t.steps)).collect())
            .unwrap_or_default();
        let bias = design.as_ref().map(|p| p.bias.clone()).unwrap_or_default();
        let won = self.run.fight;
        self.run.fight = n - 1;
        let mut army = self.run.wave_army_with(kind, budget, &more, &bias);
        // Сход, the finale: the two other factions' bosses with it, each with its escort and its share of the wave
        let mut whole = 1.0;
        if n == HOLD && kind == Kind::Boss {
            let own = self.run.acts[act].clone();
            let others: Vec<String> = data::rules().factions.iter().map(|f| f.key.clone()).filter(|k| *k != own).collect();
            for f in others {
                let scale = r.wave_scale.get(class_key(self.run.class)).and_then(|m| m.get(&f)).copied().unwrap_or(1.0);
                let b = self.budget(n, kind) * scale * self.final_share;
                let more: Vec<(Template, u32, u32)> =
                    r.tiers.get(&f).map(|v| v.iter().filter(|t| circle >= t.circle).map(|t| (data::unit(&t.unit), t.weight, t.steps)).collect()).unwrap_or_default();
                self.run.acts[act] = f;
                army.extend(self.run.wave_army_with(kind, b, &more, &Default::default()));
                whole += self.final_share;
            }
            self.run.acts[act] = own;
        }
        self.run.fight = won;
        // an elite wave has a face (Heat: twin — two); a tyrant boss's wave one of its own
        let mut faces = vec![];
        if kind == Kind::Elite || (kind == Kind::Boss && self.run.burdened(Burden::Tyrant)) {
            faces.push(Affix::ALL[self.rng.die(Affix::ALL.len() as u32) as usize - 1]);
        }
        if kind == Kind::Elite && self.run.burdened(Burden::Twin) {
            let rest: Vec<Affix> = Affix::ALL.into_iter().filter(|a| !faces.contains(a)).collect();
            faces.push(rest[self.rng.die(rest.len() as u32) as usize - 1]);
        }
        for t in &mut army {
            for a in &faces {
                a.apply(t);
            }
        }
        self.faces = faces;
        // too many for the field: every other body goes, the rest twice as strong — a rank up, as many as it takes
        let mut rank = 0;
        while army.len() > r.wave_cap {
            let mut i = 0;
            army.retain(|t| {
                i += 1;
                t.has(Trait::Boss) || i % 2 == 1
            });
            for t in &mut army {
                rank_up(t);
            }
            rank += 1;
        }
        self.rank = rank;
        self.ranks.push((n, rank));
        if let Some(p) = design.as_ref().filter(|p| p.front > 0) {
            let y0 = self.design_rng.die((H - p.front + 1).max(1) as u32) as i32 - 1;
            // a frontier's rock at the edge: the wedge comes at the nearest band of open rows (it waited for ever)
            let land = self.bt.land();
            let open = |y0: i32| (y0..y0 + p.front).filter(|&y| land[(y * crate::battle::W + crate::battle::W - 1) as usize] != crate::battle::ROCK).count();
            let last = (H - p.front).max(0);
            let y0 = if open(y0) == p.front as usize {
                y0
            } else {
                (0..=last).max_by_key(|&y| (open(y), std::cmp::Reverse((y - y0).abs()))).unwrap_or(y0)
            };
            self.bands.push((n, y0, p.front));
        }
        // Выслуга, Матёрость: those that got away from the faction's last waves come back, each at the head of a
        // squad — spread over the wave, at most a share of it
        let head = match key.as_str() {
            "order" => Some(Trait::Sergeant),
            "thicket" => Some(Trait::Alpha),
            _ => None,
        };
        let vets = self.veterans.remove(&key).unwrap_or(0) as usize;
        if let Some(h) = head {
            let can: Vec<usize> = (0..army.len()).filter(|&i| !army[i].has(Trait::Boss)).collect();
            let planned = design.as_ref().map_or(0, |p| p.heads as usize);
            let k = (vets.min((army.len() as f32 * r.veterans) as usize) + planned).min(can.len());
            for j in 0..k {
                army[can[j * can.len() / k]].traits.push(h);
            }
        }
        // what its fallen pay, shared by their health
        let pool = self.greed((r.bounty + r.bounty_growth * (n - 1) as f32) * whole);
        let hp: f32 = army.iter().map(|t| t.hp.max(1) as f32).sum();
        for t in army {
            let w = pool * t.hp.max(1) as f32 / hp.max(1.0);
            self.pending.push((n, t, w));
        }
        self.waves.push((n, vec![]));
        self.came.push((n, self.bt.round + 1));
        self.came_with.push((n, self.pending.iter().filter(|p| p.0 == n).count()));
        // every wave pays a little as it comes, however the fight goes (Heat: scarce — half of it; nothing at all cost
        // the bot five waves, the most of all the burdens)
        let scarce = if self.run.burdened(Burden::Scarce) { 0.5 } else { 1.0 };
        self.pay(r.stipend as f32 * scarce, Src::Waves);
        // the mines pay as the wave comes: their vein's, half again a level (Плавка: beside a forge, half again)
        let mut mined = 0.0;
        for b in 0..self.buildings.len() {
            let bl = &self.buildings[b];
            if bl.ruined || !data::building(&bl.key).mine || !self.bt.units[bl.unit].present() {
                continue;
            }
            let u = &self.bt.units[bl.unit];
            let Some(v) = self.vein_at(u.x, u.y, u.fp()) else { continue };
            let mut y = self.veins[v].2 as f32 * (1.0 + 0.5 * (bl.level as f32 - 1.0));
            if self.beside(bl.unit, "gorn") > 0 {
                y *= 1.5;
            }
            mined += y;
        }
        self.pay(mined, Src::Mines);
        // Корни: a rampart beside a root-eater grows a tenth of its health a wave, to twice it
        for b in 0..self.buildings.len() {
            let (u, grown) = (self.buildings[b].unit, self.buildings[b].grown);
            if self.buildings[b].ruined || self.buildings[b].key != "val" || grown >= 10 || !self.bt.units[u].present() || self.beside(u, "korneed") == 0 {
                continue;
            }
            self.buildings[b].grown += 1;
            let gain = data::building("val").body.hp / 10;
            self.bt.units[u].t.hp += gain;
            self.bt.units[u].hp += gain;
        }
        self.bring_on();
        // Тлен: as the Graveyard's wave comes, the corpses on the field as big as a man rise as its skeletons — the
        // front first, at most a share of its number; the eaten, the burnt, the taken for scrap do not
        if key == "graveyard" {
            let mut dead: Vec<usize> =
                (0..self.bt.units.len()).filter(|&k| self.bt.corpse(k) && self.bt.units[k].t.size >= 3 && !self.bt.units[k].t.golem).collect();
            dead.sort_by_key(|&k| (std::cmp::Reverse(self.bt.units[k].x), k));
            let came = self.came_with.iter().find(|c| c.0 == n).map_or(0, |c| c.1);
            let rot = r.rot * design.as_ref().map_or(1.0, |p| p.rot);
            let up = dead.len().min((came as f32 * rot) as usize);
            let mut risen = 0;
            for &c in dead.iter().take(up) {
                let mut bones = data::unit("skelet");
                bones.traits.retain(|x| *x != Trait::Reassemble);
                bones.traits.push(Trait::Raised);
                for _ in 0..rank {
                    rank_up(&mut bones);
                }
                if let Some(b) = self.bt.rise(c, 1, bones) {
                    self.track();
                    if let Some(w) = self.waves.iter_mut().find(|(k, _)| *k == n) {
                        w.1.push(b);
                    }
                    risen += 1;
                }
            }
            if let Some(c) = self.came_with.iter_mut().find(|c| c.0 == n) {
                c.1 += risen;
            }
            self.stats.risen += risen as u32;
        }
        // a wave is a battle: what happens as a battle begins happens now for everyone on the field; the Devourer
        // comes to it fed
        self.bt.seep();
        self.bt.wave_begins();
        self.feed();
        self.wave_at = self.bt.round + 1;
        // a boss's wave holds the next back — `boss_hold` rounds at most (broken, the lull follows it)
        self.next_wave = self.wave_at + if kind == Kind::Boss { r.boss_hold } else { r.wave_rounds };
    }

    /// How strong wave `n` is, in the class's reference army: the defense's curve (defense.ron), a boss's and an
    /// elite's more as in the run (curve.ron); Heat: twin — an elite `heat.twin_elite` times, horde — every fight's
    /// wave a tenth more, tyrant — a boss's `heat.tyrant` times more.
    pub fn budget(&self, n: u32, kind: Kind) -> f32 {
        let c = self.curve;
        let mut b = c.first * c.growth.powi(n as i32 - 1);
        b *= match kind {
            Kind::Boss => data::curve().boss,
            Kind::Elite if self.run.burdened(Burden::Twin) => data::defense().heat.twin_elite,
            Kind::Elite => data::curve().elite,
            _ => 1.0,
        };
        // (the fights' waves alone: on the elite and the boss too, it stacked with twin and tyrant — the boss of Heat
        // 6 came 1,8 times a fight, and horde a cliff of 4 waves in the Heat built up)
        if kind == Kind::Fight && self.run.burdened(Burden::Horde) {
            b *= 1.1;
        }
        if kind == Kind::Boss && self.run.burdened(Burden::Tyrant) {
            b *= data::defense().heat.tyrant;
        }
        b
    }

    /// The Devourer has eaten as of now (he starves only rounds without a meal in a battle).
    pub(super) fn feed(&mut self) {
        let round = self.bt.round;
        for k in self.bt.live().collect::<Vec<_>>() {
            let u = &mut self.bt.units[k];
            if u.side == 0 && u.t.has(Trait::Grows) && u.t.has(Trait::Leader) {
                u.last_meal = u.last_meal.max(round);
            }
        }
    }

    /// The faction of wave `n` (five waves a faction, round and round the run's order).
    pub(super) fn faction_of(&mut self, n: u32) -> String {
        // the last frontier: the factions in turn, wave by wave
        if self.frontier().is_some_and(|f| f.rule == FrontRule::Last) && self.run.acts.len() >= 3 {
            return self.run.acts[((n.max(1) - 1) % 3) as usize].clone();
        }
        let act = ((n.max(1) - 1) / BOSS_EVERY) as usize;
        while self.run.acts.len() <= act {
            let k = self.run.acts[self.run.acts.len() - 3].clone();
            self.run.acts.push(k);
        }
        self.run.acts[act].clone()
    }

    /// Wave `n`'s plan, drawn: one of its faction's (a boss's wave has none).
    pub(super) fn draw_design(&mut self, n: u32) -> Option<String> {
        if n.is_multiple_of(BOSS_EVERY) {
            return None;
        }
        let key = self.faction_of(n);
        let plans = data::defense().plans.get(&key).filter(|v| !v.is_empty())?;
        Some(plans[self.design_rng.die(plans.len() as u32) as usize - 1].key.clone())
    }

    /// Every wave from now on of one faction (`order`, `graveyard`, `thicket`) — the tools: what holds against it.
    pub fn only_faction(&mut self, key: &str) {
        self.run.acts = vec![key.to_string(); 3];
        self.next_design = self.draw_design(self.wave + 1);
    }

    /// The wave to come, as the game shows it ahead.
    pub fn coming(&mut self) -> Coming {
        let n = self.wave + 1;
        let kind = match n % BOSS_EVERY {
            0 => Kind::Boss,
            ELITE_AT => Kind::Elite,
            _ => Kind::Fight,
        };
        Coming { wave: n, faction: self.faction_of(n), kind, design: self.next_design.clone() }
    }

    /// The bosses' ways in the defense (defense.ron), while a boss stands: the Master musters a squad at the edge; the
    /// Lord of the Thicket's roots break up under one of the buildings.
    pub(super) fn bosses(&mut self) {
        let r = data::defense();
        let round = self.bt.round;
        // (Сход: three bosses in one wave, each by his own faction's way)
        let standing: Vec<(u32, usize, String)> = self
            .waves
            .iter()
            .filter(|(n, _)| n.is_multiple_of(BOSS_EVERY))
            .flat_map(|(n, ids)| ids.iter().copied().filter(|&u| self.bt.units[u].present() && self.bt.units[u].t.has(Trait::Boss)).map(|u| (*n, u)))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(n, u)| {
                let name = &self.bt.units[u].t.name;
                let f = data::rules().factions.iter().find(|f| data::unit(&f.boss).name == *name).map(|f| f.key.clone());
                (n, u, f.unwrap_or_else(|| self.faction_of(n)))
            })
            .collect();
        for (n, boss, faction) in standing {
            let rank = self.ranks.iter().find(|k| k.0 == n).map_or(0, |k| k.1);
            match faction.as_str() {
                "order" if round.is_multiple_of(r.muster_every) => {
                    for k in &r.muster {
                        let mut t = data::unit(k);
                        for _ in 0..rank {
                            rank_up(&mut t);
                        }
                        self.pending.push((n, t, 0.0));
                    }
                    if let Some(c) = self.came_with.iter_mut().find(|c| c.0 == n) {
                        c.1 += r.muster.len();
                    }
                    self.stats.mustered += r.muster.len() as u32;
                    self.bring_on();
                }
                "thicket" if round.is_multiple_of(r.roots_every) => {
                    let under: Vec<usize> = self.buildings.iter().filter(|b| !b.ruined && self.bt.units[b.unit].present()).map(|b| b.unit).collect();
                    if !under.is_empty() {
                        let t = under[self.design_rng.die(under.len() as u32) as usize - 1];
                        let raw = self.design_rng.damage(r.roots_die, r.roots_bonus);
                        self.bt.roots_under(boss, t, raw);
                        self.stats.rooted += 1;
                    }
                }
                _ => {}
            }
        }
    }

    /// The waves' bodies still waiting come on at the right edge, as many as find room — `BATCH` at a time, the next
    /// batch only while the last one all found room (a wave of thousands is not tried body by body every round).
    pub(super) fn bring_on(&mut self) {
        const BATCH: usize = 200;
        while !self.pending.is_empty() {
            // a wave at a time, in its band of rows if it has one (a wedge)
            let first = self.pending[0].0;
            let to = self.pending.iter().take(BATCH).take_while(|p| p.0 == first).count();
            let band = self.bands.iter().find(|b| b.0 == first).map(|b| (b.1, b.2));
            let bodies: Vec<Template> = self.pending[..to].iter().map(|p| p.1.clone()).collect();
            let ids = self.bt.enter_in(1, &bodies, band);
            self.track();
            let mut placed = vec![false; bodies.len()];
            for &u in &ids {
                let i = self.bt.units[u].src.expect("entered from the list");
                placed[i] = true;
                let (n, _, w) = self.pending[i];
                self.worth[u] = w;
                if let Some(wave) = self.waves.iter_mut().find(|(k, _)| *k == n) {
                    wave.1.push(u);
                }
            }
            let mut i = 0;
            self.pending.retain(|_| {
                i += 1;
                !(i <= to && placed[i - 1])
            });
            if ids.len() < bodies.len() {
                break;
            }
        }
    }
}
