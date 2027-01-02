//! After the round: the fallen and what they pay, a wave broken and its account, the carcasses, the
//! trophies, ruins.

use super::*;

impl Defense {
    /// After the round: the enemy's fallen pay, the player's fallen golems and leaders are hauled back, the fallen
    /// buildings do their last deed, a wave broken pays and brings the trader; the core fallen ends it all.
    pub(super) fn after_round(&mut self) {
        let r = data::defense();
        let round = self.bt.round;
        // the carcasses no chamber can drag in any more: risen, taken off the field, eaten whole, spent bare
        let (units, loot) = (&self.bt.units, &self.loot);
        self.dead.retain(|&k| {
            let v = &units[k];
            !v.alive && v.on_field && v.inside.is_none() && (!v.spent || loot[k] > 0.0)
        });
        for u in 0..self.bt.units.len() {
            let was = self.seen[u];
            let now = self.bt.units[u].present();
            self.seen[u] = now;
            if !was || now {
                continue;
            }
            let (side, alive) = (self.bt.units[u].side, self.bt.units[u].alive);
            // one swallowed whole (the Devourer) is still there to be counted: digested, it pays; out again, it fights
            if alive && self.bt.units[u].inside.is_some() {
                self.seen[u] = true;
                continue;
            }
            if !alive {
                self.dead.push(u);
            }
            if side == 1 {
                if !alive && self.bt.units[u].t.is_army() {
                    // a share of its worth at once, the rest lies on its corpse as trophies; one eaten whole pays all
                    let w = self.worth[u];
                    if self.bt.units[u].on_field {
                        self.pay(w * r.kill_share, Src::Kills);
                        if w > 0.0 {
                            // scrap to the Foundry, a carcass to the swarm: the rest leaves less
                            let whole = r.spoils.get(class_key(self.run.class)).is_some_and(|v| v.contains(&self.bt.units[u].t.armor_type));
                            self.loot[u] = w * (1.0 - r.kill_share) * if whole { 1.0 } else { r.poor };
                            self.fell[u] = round;
                            self.trophies.push(u);
                        }
                    } else {
                        self.pay(w, Src::Kills);
                    }
                    // burnt in the fire: that corpse does not rise (Тлен) — its scrap is still there
                    let burnt = self.bt.units[u].burn > 0 || self.bt.units[u].last_dmg == Some(Dmg::Fire);
                    if burnt {
                        self.bt.units[u].spent = true;
                        self.ash[u] = true;
                    }
                    self.stats.kills += 1;
                    self.run.stats.kills += 1;
                    self.scrap(u);
                }
                continue;
            }
            if let Some(b) = self.buildings.iter().position(|b| b.unit == u) {
                self.ruin(b);
                continue;
            }
            // (one the Hive Mind took is no loss of the swarm's)
            if !alive && self.bt.units[u].t.is_army() && !self.bt.units[u].t.has(Trait::Thrall) {
                self.stats.lost += 1;
            }
            // the swarm's leader's own fallen: the hive lays it again `return_rounds` later
            if !alive && self.run.class == Class::Swarm && self.member_of[u].is_none() && !self.bt.units[u].t.has(Trait::Thrall) {
                if let Some(k) = data::unit_key(&self.bt.units[u].t.name).filter(|k| self.castes.contains_key(*k)) {
                    self.relaying.push((k.to_string(), round + r.return_rounds));
                }
            }
            if let Some(m) = self.member_of[u] {
                // a golem broken, a leader fallen: hauled back, out again later (the repair pit makes it twice as soon)
                let lead = self.run.is_leader(&self.run.army[m]);
                let pits = self.buildings.iter().any(|b| !b.ruined && b.key == "yama" && self.bt.units[b.unit].present());
                let wait = if lead { r.leader_return } else { r.return_rounds };
                // the repair pit hauls the golems back twice as fast, the Father's dock the Colossus
                let wait = if (pits && !lead) || (lead && self.standing("dok").is_some()) { wait / 2 } else { wait };
                // Запасные части: broken beside a Mechanic with spare parts — out again twice as soon
                let side = self.bt.units[u].side;
                let spares = self.bt.live().any(|k| {
                    k != u && self.bt.units[k].side == side && self.bt.units[k].present() && self.bt.units[k].t.has(Trait::Spares) && self.bt.dist(u, k) <= 1
                });
                let wait = if spares && !lead { wait / 2 } else { wait };
                // Запчасти (a repair pit's fork): twice as soon again
                let wait = if !lead && self.any_fork("zapchasti") { wait / 2 } else { wait };
                // Без техники безопасности: a new barrel rolls out of the pit a whole wave later, whatever hauls the others
                let wait = if self.bt.units[u].t.has(Trait::Bomber) { r.wave_rounds } else { wait };
                if lead && self.bt.units[u].t.has(Trait::Grows) {
                    self.kept = Some((m, self.bt.units[u].growth, self.bt.units[u].meals));
                }
                self.member_of[u] = None;
                // Матка не умирает: once a battle she comes out again at once — out of the chamber of the hive nearest
                // where she fell, with half her health
                if lead && !self.reborn && self.grown("matka_reborn") {
                    let near = self.buildings.iter().filter(|b| !b.ruined && self.bt.units[b.unit].present()).map(|b| b.unit).min_by_key(|&k| (self.bt.dist(k, u), k));
                    if let Some(v) = near.and_then(|at| self.come_out_at(m, at)) {
                        self.reborn = true;
                        let hp = self.bt.units[v].t.hp;
                        self.bt.units[v].hp = (hp / 2).max(1);
                        continue;
                    }
                }
                self.run.army[m].broken = true;
                if lead {
                    self.deeds.fell = true;
                }
                // Последний из рода: no spare body for the Colossus — the fallen is cast anew a whole wave longer
                let wait = if lead && self.way("w_last") { wait + r.wave_rounds } else { wait };
                self.returning.push((m, round + wait.max(1)));
            }
        }
        self.count_deeds();
        // the trophies not taken: lost as they lie too long, or with the corpse risen, eaten, taken off
        let lr = r.loot_rounds;
        self.trophies.retain(|&k| {
            let v = &self.bt.units[k];
            let keep = self.loot[k] > 0.0 && round < self.fell[k] + lr && v.on_field && v.inside.is_none() && (!v.spent || self.ash[k]);
            if !keep {
                self.loot[k] = 0.0;
            }
            keep
        });
        if self.over {
            return;
        }
        // the waves broken: none of a wave's bodies still to come, no more than `rout` of them standing (the rest run;
        // a boss's wave not while the boss stands)
        let mut done = vec![];
        let mut run = vec![];
        let fled = &mut self.fled;
        for (n, ids) in &mut self.waves {
            ids.retain(|&u| {
                let v = &self.bt.units[u];
                if v.alive && v.on_field && v.fleeing {
                    fled.push((u, *n));
                }
                v.alive && (v.on_field || v.inside.is_some()) && !v.fleeing
            });
            let total = self.came_with.iter().find(|c| c.0 == *n).map_or(0, |c| c.1);
            let boss = ids.iter().any(|&u| self.bt.units[u].t.has(Trait::Boss));
            if !self.pending.iter().any(|p| p.0 == *n) && (ids.is_empty() || (!boss && ids.len() as f32 <= total as f32 * r.rout)) {
                done.push(*n);
                run.extend(ids.iter().map(|&u| (u, *n)));
                ids.clear();
            }
        }
        for (u, n) in run {
            if self.bt.units[u].on_field {
                self.bt.units[u].fleeing = true;
                self.fled.push((u, n));
            }
        }
        // those that ran off the field alive got away: they come back in their faction's next wave (Выслуга, Матёрость)
        let mut away = vec![];
        self.fled.retain(|&(u, n)| {
            let v = &self.bt.units[u];
            if v.alive && !v.on_field && v.inside.is_none() {
                away.push(n);
            }
            v.alive && v.on_field
        });
        self.stats.escaped += away.len() as u32;
        for n in away {
            let act = ((n - 1) / BOSS_EVERY) as usize;
            if let Some(k) = self.run.acts.get(act) {
                *self.veterans.entry(k.clone()).or_default() += 1;
            }
        }
        self.waves.retain(|(n, _)| !done.contains(n));
        self.came_with.retain(|c| !done.contains(&c.0));
        self.bands.retain(|b| !done.contains(&b.0));
        self.ranks.retain(|b| !done.contains(&b.0));
        self.bosses();
        let broke = !done.is_empty();
        if broke {
            self.pause = true;
        }
        if broke {
            // Запас яиц: a wave broken, the clutches' stores fill again
            for b in &mut self.buildings {
                b.laid = 0;
            }
        }
        for n in done {
            let boss = n.is_multiple_of(BOSS_EVERY);
            self.broken += 1;
            // Сход broken: the defense is won
            if n == HOLD {
                self.won = true;
            }
            self.run.fight = self.broken;
            let elite = n % BOSS_EVERY == ELITE_AT;
            // Запас: the metal unspent pays a little
            let interest = (self.run.money / r.interest_per.max(1)).clamp(0, r.interest_cap);
            self.pay(interest as f32, Src::Interest);
            // a road scouted away from the one planned: its waves pay `rich` times
            let act = ((n - 1) / BOSS_EVERY) as usize;
            let rich = if self.rich.contains(&act) { r.lull.rich } else { 1 };
            self.pay(((r.wave_bonus + if boss { r.boss_bonus } else if elite { r.boss_bonus / 2 } else { 0 }) * rich) as f32, Src::Waves);
            if boss {
                // the lull after a boss (as the field is clear): the leader grows on top of its shifts (a growth not
                // chosen yet — an earlier boss's — first, this one after it)
                if self.growth.is_empty() {
                    self.growth = self.run.growth_offer();
                } else {
                    self.grow_more += 1;
                }
                self.lull_due = true;
            }
            if self.broken.is_multiple_of(r.trader_every) {
                let mut shop = self.run.shop();
                // Heat: scarce — the trader brings one good less
                if self.run.burdened(Burden::Scarce) {
                    shop.offers.pop();
                }
                self.shop = Some(shop);
                self.trader_until = round + r.trader_rounds;
            }
            // no wave left on the field: the next after a breather (a longer one after a boss), if not sooner
            if self.waves.is_empty() {
                self.next_wave = self.next_wave.min(round + 1 + if boss { 3 * r.breather } else { r.breather });
            }
            self.battle_over(n);
        }
        // the field clear: the mirage melts with the battle (the next wave brings ghosts of its own)
        if broke && self.waves.is_empty() {
            self.bt.melt_ghosts();
        }
        // those that left the field alive this round are counted (the away, the golems hauled back): let go
        self.bt.let_go();
        if self.lull_due && self.waves.is_empty() && self.pending.is_empty() {
            self.begin_lull();
        }
    }

    /// Wave `n` broken: a battle is over (a wave is a battle). The run learns from it as from a battle won; the army's
    /// bodies are made again as the run has them now (what the battle bolted on, grew, wore off is gone: the Maniac's
    /// trophies, the Devourer's growth, the Colossus's plates); what a battle allows once is allowed again.
    pub(super) fn battle_over(&mut self, n: u32) {
        let mut foe_kills: Vec<(u8, u32)> = vec![];
        for u in self.bt.units[self.battle_from..].iter().filter(|u| u.side == 1 && u.kills > 0) {
            if let Some(k) = u.kind {
                match foe_kills.iter_mut().find(|e| e.0 == k) {
                    Some(e) => e.1 += u.kills,
                    None => foe_kills.push((k, u.kills)),
                }
            }
        }
        let eaten = self.bt.eaten[0][self.eaten_from.min(self.bt.eaten[0].len())..].iter().filter_map(|&t| self.bt.units[t].kind).collect();
        let marks = self.bt.marks[0].to_vec();
        self.bt.marks[0] = [0; crate::model::Artifact::ALL.len()];
        let res = BattleResult { won: true, dead: vec![], kills: 0, foe_kills, eaten, marks };
        self.run.after_wave(&res);
        // Пир: what the swarm ate on the field is digested with its wave (the body made again as it hatches is not
        // every body: the larvae, the big ones keep theirs)
        for u in 0..self.fed.len() {
            let g = std::mem::take(&mut self.fed[u]);
            let v = &mut self.bt.units[u];
            if g > 0 && v.alive {
                v.t.hp -= g;
                v.hp = (v.hp - g).max(1);
            }
        }
        self.experiment();
        self.refit_all();
        for k in self.bt.live().collect::<Vec<_>>() {
            let u = &mut self.bt.units[k];
            if u.side != 0 || !u.present() || u.t.has(Trait::Building) {
                continue;
            }
            u.growth = 0;
            u.meals = 0;
            u.kills = 0;
            u.trophies = 0;
            u.laid = 0;
            u.charged = false;
            u.defied = false;
            u.rewound = false;
            u.hearted = false;
            u.heart_quake = false;
            u.shed = 0;
            u.zeal = 0;
            u.plates = u.t.abilities.iter().find_map(|a| if let crate::model::Ability::Plates(n) = a { Some(*n) } else { None }).unwrap_or(0);
        }
        self.kept = None;
        self.reborn = false;
        // the trials: the waves broken with the leader never fallen one after another, the third-level modules
        if self.deeds.fell {
            self.deeds.streak = 0;
        } else {
            self.deeds.streak += 1;
        }
        self.deeds.fell = false;
        self.deeds.best_streak = self.deeds.best_streak.max(self.deeds.streak);
        if data::way("w_dome").is_some_and(|w| self.broken == w.n.max(1)) && self.deeds.spires > 0 && self.deeds.spires_lost == 0 {
            self.deeds.dome = true;
        }
        // Тигель (a forge's fork): a wave broken, it melts the scrap into a module of I for a golem beside it (one that
        // fits, or one it has a level up); none beside — the scrap is paid
        for b in 1..self.buildings.len() {
            if !self.forked(b, "tigel") || !self.bt.units[self.buildings[b].unit].present() {
                continue;
            }
            let u = self.buildings[b].unit;
            let golems: Vec<usize> = self.bt.live().filter(|&k| k != u && self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.dist(u, k) <= 1).filter_map(|k| self.member_of[k]).collect();
            let mut fit: Vec<(usize, String)> = vec![];
            for &m in &golems {
                for f in &data::finds().modules {
                    if !f.core && !self.run.is_locked(&f.key) && (self.run.fits(m, &f.key) || self.run.raises(m, &f.key)) {
                        fit.push((m, f.key.clone()));
                    }
                }
            }
            let mut done = false;
            if !fit.is_empty() {
                let (m, k) = fit[self.rng.die(fit.len() as u32) as usize - 1].clone();
                let o = Offer { key: k.clone(), units: vec![], price: 0, find: Find::Module(k) };
                done = self.run.take_find(&o, Some(&Target::Member(m)));
            }
            if done {
                self.refit_all();
            } else {
                self.pay(TIGEL_SCRAP * self.buildings[b].level as f32, Src::Loot);
            }
        }
        // Артель мастеров (the Architect's summit): his masons standing build the ruins of the base again, one each
        if self.grown("builder_guild") {
            let masons = self.bt.live().filter(|&k| self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.units[k].t.name == "Каменщик").count();
            let ruins: Vec<usize> = (1..self.buildings.len()).filter(|&b| self.buildings[b].ruined && self.restorable(b)).take(masons).collect();
            for b in ruins {
                self.restore_with(b, true);
            }
        }
        self.battle_from = self.bt.units.len();
        self.eaten_from = self.bt.eaten[0].len();
        self.tell(n);
    }

    /// Wave `n`'s battle told (`summaries`): how long since it came; what was done since the last one was broken.
    pub(super) fn tell(&mut self, n: u32) {
        let mut dealt: Vec<(String, i32)> = vec![];
        for (k, &d) in self.bt.dealt.iter().enumerate() {
            let d = d - self.from_dealt.get(k).copied().unwrap_or(0);
            if d <= 0 || self.bt.units[k].side != 0 {
                continue;
            }
            let name = self.bt.units[k].t.name.to_string();
            match dealt.iter_mut().find(|e| e.0 == name) {
                Some(e) => e.1 += d,
                None => dealt.push((name, d)),
            }
        }
        dealt.sort_by_key(|e| (std::cmp::Reverse(e.1), e.0.clone()));
        let (s, f) = (&self.stats, &self.from_stats);
        self.summaries.push(Summary {
            wave: n,
            rounds: self.came.iter().find(|c| c.0 == n).map(|c| self.bt.round + 1 - c.1).unwrap_or(0),
            kills: s.kills - f.kills,
            lost: s.lost - f.lost,
            lost_buildings: s.lost_buildings - f.lost_buildings,
            earned: s.earned - f.earned,
            dealt,
        });
        self.came.retain(|c| c.0 != n);
        self.from_stats = self.stats.clone();
        self.from_dealt = self.bt.dealt.clone();
    }

    /// The Maniac's scrap heap: an enemy fallen within 4 of it leaves a part — bolted on a building or golem beside
    /// the heap (two at most a body; the golems' are gone with the battle, the buildings' stay); Куча хлама — no room
    /// beside it, on its pile (`HEAP_MAX` at most): the heap hurls it, a part one more to its throw.
    pub(super) fn scrap(&mut self, fallen: usize) {
        let Some(b) = self.buildings.iter().position(|b| !b.ruined && b.key == "svalka" && self.bt.units[b.unit].present() && self.bt.dist(b.unit, fallen) <= 4) else { return };
        let heap = self.buildings[b].unit;
        let g = self
            .bt
            .live()
            .filter(|&k| {
                let v = &self.bt.units[k];
                v.side == 0 && v.present() && v.trophies < 2 && (v.t.golem || v.t.has(Trait::Building)) && self.bt.dist(heap, k) <= 1
            })
            .min_by_key(|&k| (self.bt.dist(heap, k), k));
        if let Some(g) = g {
            self.bt.bolt_on(g, fallen, heap);
        } else if self.buildings[b].grown < HEAP_MAX {
            self.buildings[b].grown += 1;
        }
    }

    /// Metal / biomass paid from `src`: the whole of it now, a fraction kept for the next.
    pub(super) fn pay(&mut self, amount: f32, src: Src) {
        // Голодный год (the Devourer's way): the corpses eaten and dragged pay twice
        let amount = if src == Src::Loot && self.way("w_famine") { 2.0 * amount } else { amount };
        self.stats.income[src as usize] += amount;
        self.purse += amount;
        let whole = self.purse.floor();
        self.purse -= whole;
        self.run.money += whole as i32;
        self.stats.earned += whole as i32;
    }

    /// The swarm's acid eats bone: twice as strong at the undead (the glands, the acid ramparts).
    pub(super) fn bone_eater(&self, k: usize) -> i32 {
        if self.bt.units[k].t.has(Trait::Undead) {
            2
        } else {
            1
        }
    }

    /// The dead within `reach` of chamber `u` it can drag in — the enemy's alone if `enemies` (the swarm's own fallen
    /// pay nothing): not used up (or used up but still holding trophies — burnt), the richest first, then the oldest.
    pub(super) fn carcasses(&self, u: usize, reach: i32, enemies: bool) -> Vec<usize> {
        let (ux, uy, uf) = (self.bt.units[u].x, self.bt.units[u].y, self.bt.units[u].fp());
        // the fallen seen fallen (one fallen in this very pass pays after the round, its trophies with it; one risen
        // and fallen again since is seen again first)
        let mut dead: Vec<usize> = self
            .dead
            .iter()
            .copied()
            .filter(|&k| {
                let v = &self.bt.units[k];
                !v.alive
                    && !self.seen[k]
                    && (!enemies || v.side == 1)
                    && (!v.spent || self.loot[k] > 0.0)
                    && v.on_field
                    && v.inside.is_none()
                    && v.t.is_army()
                    && rect_dist(v.x, v.y, v.fp(), ux, uy, uf) <= reach
            })
            .collect();
        dead.sort_by(|&a, &b| self.loot[b].total_cmp(&self.loot[a]).then(a.cmp(&b)));
        dead
    }

    /// The deeds of the round for the trials: the damage the walls took, the Devourer's third stage; Сытый рой — his
    /// meals turned into bodies beside him (two a meal, under the limit).
    pub(super) fn count_deeds(&mut self) {
        let seen = &mut self.deeds.wall_seen;
        if seen.len() < self.bt.units.len() {
            seen.resize(self.bt.units.len(), i32::MIN);
        }
        for k in self.bt.live() {
            let v = &self.bt.units[k];
            if v.side != 0 || !v.t.has(Trait::Wall) {
                continue;
            }
            let hp = if v.alive { v.hp } else { 0 };
            if seen[k] != i32::MIN && hp < seen[k] {
                self.deeds.wall_damage += (seen[k] - hp) as u32;
            }
            seen[k] = hp;
        }
        let lead = self.leader_unit();
        if let Some(l) = lead {
            if self.bt.units[l].growth >= 3 {
                self.deeds.third = true;
            }
            // the leader's kills (a body's own are counted anew each wave, and a leader come back is a new body)
            let k = self.bt.units[l].kills;
            let (pu, pk) = self.deeds.leader_seen;
            self.deeds.leader_kills += if pu == l && k >= pk { k - pk } else { k };
            self.deeds.leader_seen = (l, k);
        }
        if self.way("w_sated") {
            let meals = self.bt.tally[0].meals;
            let due = meals.saturating_sub(self.deeds.sated_meals);
            self.deeds.sated_meals = meals;
            if let Some(l) = lead {
                let (x, y, f) = (self.bt.units[l].x, self.bt.units[l].y, self.bt.units[l].fp());
                self.hatch_round(2 * due, x + f, y);
            }
        }
    }

    /// The trophies off the corpses within `reach` of `u`, `n` at most, `mult` times their worth: what those in metal
    /// (plate, mail, iron, cast) are worth and what the rest are (the caller pays it — the scrap yard's forks part them).
    pub(super) fn take_trophies(&mut self, u: usize, reach: i32, n: i32, mult: f32) -> (f32, f32) {
        let (ux, uy, uf) = (self.bt.units[u].x, self.bt.units[u].y, self.bt.units[u].fp());
        let mut took = 0;
        let (mut metal, mut rest) = (0.0, 0.0);
        for &k in &self.trophies {
            if took >= n {
                break;
            }
            let v = &self.bt.units[k];
            if self.loot[k] > 0.0 && rect_dist(v.x, v.y, v.fp(), ux, uy, uf) <= reach {
                let worth = self.loot[k] * mult;
                if matches!(v.t.armor_type, ArmorType::Plate | ArmorType::Chain | ArmorType::Iron | ArmorType::Cast) {
                    metal += worth;
                } else {
                    rest += worth;
                }
                self.loot[k] = 0.0;
                self.bt.units[k].spent = true;
                took += 1;
            }
        }
        (metal, rest)
    }

    /// Откорм: the whole swarm a health more, for good — the bodies on the field and every one to hatch.
    pub(super) fn fatten(&mut self) {
        self.feast += 1;
        self.body = None;
        for k in self.bt.live().collect::<Vec<_>>() {
            let v = &mut self.bt.units[k];
            if v.side == 0 && v.present() && !v.t.has(Trait::Building) && !v.t.has(Trait::Leader) && v.t.is_army() {
                v.t.hp += 1;
                v.hp += 1;
            }
        }
    }

    /// A building fallen: its last deed; the core's fall ends the defense; a Foundry's leaves scrap.
    pub(super) fn ruin(&mut self, b: usize) {
        self.buildings[b].ruined = true;
        self.stats.lost_buildings += 1;
        if b == 0 {
            self.over = true;
            return;
        }
        if self.buildings[b].key == "psi" {
            self.deeds.spires_lost += 1;
        }
        // Всё на запчасти (the Maniac's way): a building fallen gives back half it was paid
        if self.way("w_scrap") {
            self.run.money += self.buildings[b].paid / 2;
        }
        // a Foundry's building leaves scrap where it stood: trophies for a scrap yard
        if self.run.class == Class::Foundry {
            let u = self.buildings[b].unit;
            self.loot[u] = self.worth_of(b) as f32 * data::defense().scrap;
            self.fell[u] = self.bt.round;
            self.trophies.push(u);
        }
        if self.buildings[b].key == "dok" {
            self.refit_all();
        }
        // Это должно работать! (the Maniac's summit): the building bursts into parts over the enemies round it
        if self.run.class == Class::Foundry && self.grown("maniac_junk") {
            let u = self.buildings[b].unit;
            let near: Vec<usize> = self.bt.live().filter(|&k| self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.dist(u, k) <= JUNK_REACH).collect();
            for k in near {
                let raw = self.rng.damage(8, 0);
                self.bt.hurt_by(u, k, raw, Dmg::Pierce);
            }
        }
        let (key, u, lv) = (self.buildings[b].key.clone(), self.buildings[b].unit, self.buildings[b].level as i32);
        let foes = |d: &Defense, r: i32| -> Vec<usize> {
            d.bt.live().filter(|&k| d.bt.units[k].side == 1 && d.bt.units[k].present() && d.bt.dist(u, k) <= r).collect()
        };
        match key.as_str() {
            // a slipway: the golem it was casting comes out as it is — half made
            "stapel" => {
                if let Some((k, _)) = self.buildings[b].casting.take() {
                    self.run.add(data::unit(&k));
                    let m = self.run.army.len() - 1;
                    if let Some(g) = self.come_out_or_wait(m, u) {
                        let hp = self.bt.units[g].hp;
                        self.bt.units[g].hp = (hp / 2).max(1);
                    }
                }
            }
            // the forge spills its melt: fire round it
            "gorn" => {
                for k in foes(self, 2) {
                    let raw = self.rng.damage(6, 2 * lv);
                    self.bt.hurt_by(u, k, raw, Dmg::Fire);
                    self.bt.set_burning(k, 2);
                }
            }
            // a wall falls on those at it: they are stunned under the rubble. Завал: those within 2, and the rubble
            // stands `RUBBLE_ROUNDS` more, a wall still
            "stena" => {
                let zaval = self.fork_of(b) == "zaval";
                for k in foes(self, if zaval { 2 } else { 1 }) {
                    self.bt.stun(k);
                }
                if zaval {
                    let mut t = data::building("stena").body.clone();
                    t.name = "Завал".into();
                    t.hp /= 2;
                    let (x, y) = (self.bt.units[u].x, self.bt.units[u].y);
                    if let Some(k) = self.bt.arrive(0, t, x, y, 0) {
                        self.track();
                        self.rubble.push((k, self.bt.round + 1 + RUBBLE_ROUNDS));
                    }
                }
            }
            // Полый: the bodies sitting in the rampart come out as it falls
            "val" if self.fork_of(b) == "polyy" => {
                for _ in 0..2 * lv {
                    if self.swarm_points() >= self.run.limit() || self.hatch_at(u).is_none() {
                        break;
                    }
                }
            }
            // the scrap yard caves in: the scrap knocks those at it down
            "sklad" => {
                for k in foes(self, 1) {
                    let raw = self.rng.damage(6, 0);
                    self.bt.hurt_by(u, k, raw, Dmg::Blunt);
                    self.bt.stun(k);
                }
            }
            // a generator bursts: lightning into everyone within 2 — its own too: metal carries it
            "generator" => {
                let all: Vec<usize> = self.bt.live().filter(|&k| k != u && self.bt.units[k].present() && self.bt.dist(u, k) <= 2).collect();
                for k in all {
                    let raw = self.rng.damage(8, 2);
                    self.bt.hurt_by(u, k, raw, Dmg::Shock);
                }
            }
            // a clutch bursts: its bodies come out at once
            "kladka" => {
                for _ in 0..4 * lv {
                    self.hatch_at(u);
                }
            }
            // the feeding chamber and the gland burst with acid
            "kormovaya" | "zheleza" => {
                for k in foes(self, 2) {
                    let raw = self.rng.damage(6, lv);
                    self.bt.hurt_by(u, k, raw, Dmg::Acid);
                }
            }
            _ => {}
        }
        self.track();
    }
}
