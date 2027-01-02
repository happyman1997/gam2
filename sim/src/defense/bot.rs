//! The defense's bot (the measuring tools and the tests): what it builds, raises, forks, where it puts it.

use super::*;

/// The bot's swarm orders its leader's own once its base has this many buildings (the core counted), one each
/// `OWN_EVERY` waves broken: its purse is thin (10–20 a wave in the middle of a defense), and with one a wave from
/// eight buildings its base stood at eight for ten waves.
const OWN_BASE: usize = 12;
const OWN_EVERY: usize = 2;

impl Defense {
    // ---------------------------------------------------------------- the bot

    /// A simple player for the tools: grows its leader, buys at the trader, casts golems, builds a ruin again first,
    /// then after its strategy's plan (`strategy`) — economy near the core, towers and walls toward the line, a pair
    /// beside its partner; raises a level what its strategy wants first.
    /// In the lull it rests, keeps the trader for the night and takes the building shift (its levels for half), shops
    /// and builds as ever, then orders the dawn.
    pub fn bot(&mut self) {
        if self.over {
            return;
        }
        if self.lull.is_some() {
            for s in [Shift::Rest, Shift::Night, Shift::Build] {
                if self.can_shift(s) {
                    self.order(Order::Shift { s });
                }
            }
        }
        self.bot_round();
        if self.lull.is_some() {
            self.order(Order::Dawn);
        }
    }

    pub(super) fn bot_round(&mut self) {
        let strat = match self.strategy {
            Strategy::Counter => {
                let f = self.coming().faction;
                Strategy::against(self.run.class, &f)
            }
            s => s,
        };
        let r = data::defense();
        // Скряга: once its base stands, it keeps what pays the most Запас (the swarm, whose purse is thinner, three
        // tens); it calls the next wave as the field clears
        let miser = self.strategy == Strategy::Miser;
        let keep = if self.run.class == Class::Swarm { 3 } else { r.interest_cap };
        let reserve = if miser && self.buildings.len() >= 5 { r.interest_per * keep } else { 0 };
        // once its army is whole again — the swarm hatched to nine tenths of its limit, the Foundry's broken golems
        // back (called as the field cleared, the next wave met the swarm half-grown)
        let ready = match self.run.class {
            Class::Swarm => self.swarm_points() * 10 >= self.run.limit() * 9,
            Class::Foundry => self.returning.is_empty(),
        };
        if miser && ready && self.waves.is_empty() && self.call_gain() > 0 {
            self.order(Order::Call);
        }
        let pick = self.growth.iter().find(|k| data::growth_by_key(k).is_some_and(|g| g.path == self.path)).or(self.growth.first()).cloned();
        if let Some(k) = pick {
            self.order(Order::Grow { key: k });
        }
        // the trader: the finds first (to the first place they go), then bodies, an artifact with money to spare
        if let Some(shop) = self.shop.clone() {
            for (i, (o, sold)) in shop.offers.iter().enumerate() {
                if *sold || self.run.money - o.price < reserve {
                    continue;
                }
                let to = self.run.targets(o).first().cloned();
                if matches!(o.find, Find::Module(_) | Find::Mutation(_)) && to.is_none() {
                    continue;
                }
                self.order(Order::Buy { i, to });
            }
            for i in 0..shop.artifacts.len() {
                if self.run.money >= shop.artifacts[i].1 + 15 + reserve {
                    self.order(Order::BuyArtifact { i });
                }
            }
        }
        // «В атаку!» when a wave stands: it has been on the field well past the army's hold
        if self.can_charge() && !self.waves.is_empty() && self.bt.round >= self.wave_at + r.hold_rounds + 4 {
            self.order(Order::Charge);
        }
        // golems: the Foundry casts what its leadership holds, the kinds in turn (its five frames and its leader's own) —
        // the next in turn that fits (waiting for room for a guard, the bot left its leadership idle and cast one or two
        // golems a defense); the swarm orders its leader's own in turn once its base stands (`OWN_BASE` buildings), one each
        // `OWN_EVERY` waves broken (ordered whenever it had the metal, they took all of it and the base stood at five)
        let kinds = self.castable();
        let owns: usize = kinds.iter().map(|k| self.own_count(k) as usize).sum();
        let swarm_may = self.buildings.len() >= OWN_BASE && owns * OWN_EVERY < self.broken as usize;
        if !kinds.is_empty() && self.queue.is_empty() && (self.run.class == Class::Foundry || swarm_may) {
            let from = match self.run.class {
                Class::Foundry => self.stats.cast as usize,
                Class::Swarm => owns,
            };
            let spare = reserve;
            // the Father keeps his starting leadership welded on the Colossus (his own cast with what it grew by: with half
            // of it cast, the Colossus bare, the core fell before the first boss)
            let weld = if self.welded() > 0 && !self.run.forge_awake { data::rules().lead_start.get(self.leader()).copied().unwrap_or(0) } else { 0 };
            let fits = |d: &Defense, k: &str| d.lead_held() + Run::lead_cost(&data::unit(k)) + weld <= d.run.lead_cap();
            let pick = (0..kinds.len()).map(|i| kinds[(from + i) % kinds.len()].clone()).find(|k| self.can_cast(k) && fits(self, k) && self.run.money - self.cast_price(k) >= spare);
            if let Some(pick) = pick {
                self.order(Order::Cast { key: pick });
            }
        }
        // a ruin built again first — cheaper than anew (the cheapest first); without the money for it, the bot saves up
        if let Some(b) = (1..self.buildings.len()).filter(|&b| self.restorable(b)).min_by_key(|&b| (self.restore_price(b), b)) {
            if self.run.money >= self.restore_price(b) {
                self.order(Order::Restore { b });
            } else {
                return;
            }
        }
        // a third of the base raised a level at least (once it has six, its leader's own standing): the bot never had
        // money to spare for a level while there was room to build, and the levels and their forks went unplayed
        let raised = self.buildings.iter().filter(|b| !b.ruined && b.level > 1).count();
        let own_up = self.buildable().into_iter().filter(|b| b.leader.is_some()).all(|o| self.standing(&o.key).is_some());
        if self.buildings.len() >= 6 && own_up && raised * 3 < self.buildings.len() && self.bot_raise(reserve, strat) {
            return;
        }
        // the plan: what to build next
        let own_plan: Option<Vec<&str>> = self.plan.as_ref().map(|p| p.iter().map(String::as_str).collect());
        let plan: &[&str] = if let Some(p) = &own_plan { p } else { strat.plan(self.run.class) };
        let standing = |k: &str| self.buildings.iter().skip(1).filter(|b| !b.ruined && b.key == k).count();
        // the leader's own building as the third, and again first when it has fallen
        if let Some(own) = self.buildable().into_iter().find(|b| b.leader.is_some()).filter(|_| self.plan.is_none()) {
            if self.buildings.len() >= 3 && standing(&own.key) == 0 && self.run.money - self.price(&own.key) >= reserve {
                // the Mother's incubator beside a clutch: it makes the clutches beside it lay more
                let at = if own.key == "inkubator" { self.spot_beside(&own.key, "kladka").or_else(|| self.spot(&own.key)) } else { self.spot(&own.key) };
                if let Some((x, y)) = at {
                    self.order(Order::Build { key: own.key.clone(), x, y });
                    return;
                }
            }
        }
        // the first the plan (round and round) wants more of than there stand; a mine with no vein free and in reach is
        // passed over — but the swarm's miner chains its chambers toward a free one
        let chain = strat == Strategy::Miner && self.run.class == Class::Swarm;
        let mut wanted: Vec<(&str, usize)> = vec![];
        let (mut key, mut partner) = (plan[0], None);
        for i in 0..plan.len() * 8 {
            let (k, p) = match plan[i % plan.len()].split_once('@') {
                Some((k, p)) => (k, Some(p)),
                // the Mother's clutches go beside her incubator while it stands
                None if plan[i % plan.len()] == "kladka" && standing("inkubator") > 0 => ("kladka", Some("inkubator")),
                None => (plan[i % plan.len()], None),
            };
            let n = match wanted.iter_mut().find(|(w, _)| *w == k) {
                Some(w) => {
                    w.1 += 1;
                    w.1
                }
                None => {
                    wanted.push((k, 1));
                    1
                }
            };
            // (no slipway for a foundry that does not cast: the Father's)
            let casts = k != "stapel" || !data::defense().no_cast.iter().any(|l| l == self.leader()) || self.run.forge_awake;
            if n > standing(k) && casts && self.allowed(k) && (!data::building(k).mine || self.spot(k).is_some() || (chain && !self.free_veins().is_empty())) {
                (key, partner) = (k, p);
                break;
            }
        }
        if !self.allowed(key) {
            return;
        }
        if self.run.class == Class::Foundry && self.power_free() < self.power_of(key) && self.run.money - self.price("generator") >= reserve {
            if let Some((x, y)) = self.spot("generator") {
                self.order(Order::Build { key: "generator".to_string(), x, y });
            }
            return;
        }
        let at = match partner {
            Some(p) => self.spot_beside(key, p).or_else(|| self.spot(key)),
            None => self.spot(key),
        };
        match at {
            Some((x, y)) if self.run.money - self.price(key) >= reserve => {
                self.order(Order::Build { key: key.to_string(), x, y });
            }
            // the chain toward a far vein: a clutch on the way
            None if chain && data::building(key).mine && self.run.money - self.price("kladka") >= reserve => {
                if let Some((x, y)) = self.chain_spot("kladka") {
                    self.order(Order::Build { key: "kladka".to_string(), x, y });
                }
            }
            _ => {}
        }
        // money to spare: the buildings up a level
        if self.run.money - reserve > 40 {
            self.bot_raise(reserve, strat);
        }
    }

    /// The bot raises a building a level — what the strategy wants first, then the lowest (the core last) — taking its
    /// fork at II; whether it did (it waits for the money).
    pub(super) fn bot_raise(&mut self, reserve: i32, strat: Strategy) -> bool {
        let first = strat.upgrade_first();
        let pick = (0..self.buildings.len())
            .filter(|&b| !self.buildings[b].ruined && self.buildings[b].level < MAX_LEVEL)
            .min_by_key(|&b| (first.iter().position(|k| *k == self.buildings[b].key).unwrap_or(first.len()), b == 0, self.buildings[b].level, b));
        let Some(b) = pick else { return false };
        if self.run.money - self.upgrade_price(b) < reserve {
            return false;
        }
        if self.buildings[b].level == 1 && data::building(&self.buildings[b].key).forks.len() == 2 {
            let f = self.bot_fork(b);
            self.order(Order::Fork { b, f })
        } else {
            self.order(Order::Upgrade { b })
        }
    }

    /// The fork the bot takes for building `b` at level II: a building's own (`fork_of_key`), `forks` if set, else its
    /// own pick — the second for the pit, the nest and the gland, the first for the rest (the scrap yard: sorting held
    /// more waves than forging, docs/BALANCE.md).
    pub(super) fn bot_fork(&self, b: usize) -> u8 {
        if let Some(&(_, f)) = self.fork_of_key.iter().find(|(k, _)| *k == self.buildings[b].key) {
            return f;
        }
        if self.forks > 0 {
            return self.forks;
        }
        match self.buildings[b].key.as_str() {
            "yama" | "gnezdo" | "zheleza" => 2,
            _ => 1,
        }
    }

    /// The veins no building stands over (a mine to go on them).
    pub fn free_veins(&self) -> Vec<(i32, i32, u32)> {
        let claimed = |vx: i32, vy: i32| {
            self.buildings.iter().any(|b| {
                let u = &self.bt.units[b.unit];
                !b.ruined && vx >= u.x && vx < u.x + u.fp() && vy >= u.y && vy < u.y + u.fp()
            })
        };
        self.veins.iter().copied().filter(|&(vx, vy, _)| !claimed(vx, vy)).collect()
    }

    /// The swarm's chain toward a far vein: where a chamber of `key` goes nearest a free vein.
    pub(super) fn chain_spot(&self, key: &str) -> Option<(i32, i32)> {
        let f = footprint(data::building(key).body.size);
        let veins = self.free_veins();
        let mut best: Option<(i32, i32, i32)> = None;
        for x in 0..=ZONE - f {
            for y in 0..=H - f {
                // not over a vein: the chain's own would cover the vein it goes for
                if !self.fits(key, x, y) || self.vein_at(x, y, f).is_some() {
                    continue;
                }
                let d = veins.iter().map(|&(vx, vy, _)| rect_dist(x, y, f, vx, vy, 1)).min()?;
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, x, y));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Where the bot puts a building of `key` beside a standing `partner` (a pair): beside the partner with the
    /// fewest of `key` beside it yet; a wall or a rampart on its front side, the rest by its middle.
    pub(super) fn spot_beside(&self, key: &str, partner: &str) -> Option<(i32, i32)> {
        let f = footprint(data::building(key).body.size);
        let wall = data::building(key).body.has(Trait::Wall);
        let mut partners: Vec<usize> = self.buildings.iter().filter(|b| !b.ruined && b.key == partner && self.bt.units[b.unit].present()).map(|b| b.unit).collect();
        partners.sort_by_key(|&p| (self.beside(p, key), p));
        for p in partners {
            let (px, py, pf) = (self.bt.units[p].x, self.bt.units[p].y, self.bt.units[p].fp());
            let mut at: Vec<(i32, i32)> = (px - f - 1..=px + pf + 1)
                .flat_map(|x| (py - f - 1..=py + pf + 1).map(move |y| (x, y)))
                .filter(|&(x, y)| rect_dist(x, y, f, px, py, pf) <= 1 && self.fits(key, x, y))
                .collect();
            at.sort_by_key(|&(x, y)| (self.vein_at(x, y, f).is_some(), if wall { -x } else { 0 }, (y - py).abs(), x, y));
            if let Some(&s) = at.first() {
                return Some(s);
            }
        }
        None
    }

    /// Where the bot puts a building of `key`: walls and ramparts at the front of the zone, towers, forges and
    /// glands a little behind, the rest by the core; rows from the middle out.
    pub(super) fn spot(&self, key: &str) -> Option<(i32, i32)> {
        let f = footprint(data::building(key).body.size);
        // a mine: over the vein nearest the core (the safest) it fits on
        if data::building(key).mine {
            let mut veins = self.veins.clone();
            veins.sort_by_key(|&(x, y, _)| (x, (y - H / 2).abs(), y));
            return veins.iter().find_map(|&(vx, vy, _)| {
                (vy - f + 1..=vy).flat_map(|y| (vx - f + 1..=vx).map(move |x| (x, y))).find(|&(x, y)| self.fits(key, x, y))
            });
        }
        let col = match key {
            "stena" | "val" | "gnezdo" => ZONE - f,
            "bashnya" | "gorn" | "zheleza" | "tesla" | "svalka" | "bastion" | "psi" | "zheludok" | "sporovnik" => ZONE - f - 3,
            // the trophies' takers near the fight: its corpses lie at the zone's edge and past it
            "sklad" | "kormovaya" => ZONE - f - 1,
            _ => 5,
        };
        let mid = (H - f) / 2;
        let mut rows = vec![mid];
        for k in 1..H {
            for y in [mid - k, mid + k] {
                if y >= 0 && y + f <= H {
                    rows.push(y);
                }
            }
        }
        let cols: Vec<i32> = (0..ZONE).flat_map(|d| [col - d, col + d]).filter(|&x| x >= 0 && x + f <= ZONE).collect();
        // off the veins (they are for the mines) if there is room, on them if not
        let off = |x: i32, y: i32| self.fits(key, x, y) && self.vein_at(x, y, f).is_none();
        for &y in &rows {
            for &x in cols.iter().take(6) {
                if off(x, y) {
                    return Some((x, y));
                }
            }
        }
        cols.iter()
            .find_map(|&x| rows.iter().find(|&&y| off(x, y)).map(|&y| (x, y)))
            .or_else(|| cols.iter().find_map(|&x| rows.iter().find(|&&y| self.fits(key, x, y)).map(|&y| (x, y))))
    }

    /// Plays the defense with the bot to its end, to `waves` waves broken, or to `max_rounds`; the waves broken.
    pub fn play_bot(&mut self, waves: u32, max_rounds: u32) -> u32 {
        while !self.over && self.bt.round < max_rounds && self.broken < waves {
            self.bot();
            self.step();
        }
        self.broken
    }

    /// As `play_bot`, stopping once the defense is won (Сход broken) — what the balance is measured by; the waves
    /// after it, the record's, are the dearest to play (three times the time of the fifteen before).
    pub fn play_bot_to_win(&mut self, waves: u32, max_rounds: u32) -> u32 {
        while !self.over && !self.won && self.bt.round < max_rounds && self.broken < waves {
            self.bot();
            self.step();
        }
        self.broken
    }
}
