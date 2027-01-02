//! A body's act: its turrets, its abilities in order (raising, hurling, the harpoon, capture, swallowing,
//! laying walls, the blueprints, the trophies, bolting on and taking apart, the web), its attack.

use super::*;

impl Battle {
    // ---------------------------------------------------------------- attacks
    pub(super) fn attacks(&mut self) {
        for u in &mut self.units {
            u.intercept_used = false;
        }
        // Стрекот: who the chirr shakes this round, worked out before anyone strikes (its second level makes them take
        // blows harder all round long)
        let round = self.round;
        let shaken: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && self.resonates(i)).collect();
        for i in shaken {
            if !self.steady(i) {
                self.units[i].shaken = round;
            }
        }
        self.turrets();
        let mut order: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && !self.units[i].fleeing).collect();
        // Маслёнка: the oiled one acts first of all
        // Мясорубка: the Maniac after his kill too
        let init = |b: &Battle, i: usize| if b.units[i].greased == round || b.units[i].frenzy == round { u32::MAX } else { b.units[i].t.init };
        order.sort_by_key(|&i| (Reverse(init(self, i)), i));
        let mut k = 0;
        while k < order.len() {
            let first = init(self, order[k]);
            let group: Vec<usize> = order[k..].iter().copied().take_while(|&i| init(self, i) == first).collect();
            let mut hits = vec![];
            for &i in &group {
                let u = &self.units[i];
                if !u.present() || u.fleeing {
                    continue;
                }
                if u.stunned {
                    self.units[i].stunned = false;
                    continue;
                }
                if (u.born == self.round && self.round > 0) || u.blind_until >= self.round || u.curled {
                    continue;
                }
                let other = 1 - self.units[i].side % 2;
                if self.units[i].shaken == self.round {
                    // the swarm's chirr shakes it: no blow this round — at the chirr's third level (Сводит с ума) it
                    // strikes its own instead
                    if self.side_level_any(other, Trait::Chirr) < 3 || self.units[i].t.has(Trait::Undead) {
                        continue;
                    }
                    self.units[i].muddled = self.round;
                }
                if self.units[i].muddled >= self.round {
                    // Помутнение: it strikes one of its own beside it — or, none beside, stands lost; at the muddle's third
                    // level (Смута) the one it strikes is muddled too
                    let own = self.live.iter().copied().find(|&k| k != i && self.units[k].side == self.units[i].side && self.units[k].present() && !self.is_wall(k) && self.dist(i, k) <= 1);
                    self.ev(Event::Muddled { t: i });
                    if let (Some(k), true) = (own.filter(|&k| self.clear_headed(k)), self.side_level_any(other, Trait::Muddle) >= 3) {
                        if !self.steady(k) {
                            self.befuddle(k);
                        }
                    }
                    if let Some(k) = own {
                        let (die, bonus, dmg) = (self.units[i].t.die, self.units[i].t.bonus, self.units[i].t.dmg);
                        let raw = self.rng.damage(die, bonus);
                        hits.push(Hit { attacker: i, target: k, raw, dmg, melee: true, ..Default::default() });
                    }
                    continue;
                }
                if self.on_enemy(i, &self.web) {
                    // stuck in the enemy's web: two actions go on tearing free
                    if !self.units[i].struggling {
                        self.units[i].struggling = true;
                        continue;
                    }
                    self.units[i].struggling = false;
                    let side = self.units[i].side as i8;
                    let cells: Vec<usize> = self.cells_of(i).collect();
                    for c in cells {
                        if self.web[c] != side {
                            self.web[c] = -1;
                        }
                    }
                    continue;
                }
                self.act(i, &mut hits);
                // Мясорубка: and again
                if self.units[i].frenzy == round && self.units[i].present() {
                    self.normal_attack(i, &mut hits);
                }
            }
            // Напор (the defense's waves): a wave's body that fells one of the defense close steps into its place — the
            // front gives way to the waves (the swarm's clutches hatched as fast as a wave felled, at the nest nearest it:
            // the front stood for hundreds of rounds, the waves piling up behind it, none of them reaching the base)
            let mut press: Vec<(usize, usize)> = vec![];
            if self.endless {
                for h in &hits {
                    if h.melee && self.units[h.attacker].side == 1 && self.units[h.target].side != 1 && !press.iter().any(|p| p.0 == h.attacker) {
                        press.push((h.attacker, h.target));
                    }
                }
            }
            for h in hits {
                self.apply(h);
            }
            for (a, t) in press {
                self.press_on(a, t);
            }
            k += group.len();
        }
    }

    /// Напор: `a`, a wave's body, has felled `t` close — it steps into its place, if it may move and fits there.
    pub(super) fn press_on(&mut self, a: usize, t: usize) {
        let round = self.round;
        let u = &self.units[a];
        let v = &self.units[t];
        if v.alive || !u.present() || u.fleeing || u.stuck_until >= round || u.glued_until >= round || u.t.has(Trait::Anchor) || u.t.has(Trait::Building) || u.t.speed == 0 {
            return;
        }
        let (side, size, ax, ay, tx, ty) = (u.side, u.t.size, u.x, u.y, v.x, v.y);
        self.grid.sub(size, ax, ay);
        if self.grid.can_place(side, size, tx, ty) {
            self.move_to(a, tx, ty);
        } else {
            self.grid.add(side, size, ax, ay);
        }
    }

    /// Плечевая турель: the shoulder guns are weapons of their own, quick ones — they fire before anyone strikes in the
    /// round, all at once, besides the golems' own blows; at close ones too. A golem that cannot act this round (stunned,
    /// blinded, shorted, curled, gone mad, running) has its turret silent too.
    pub(super) fn turrets(&mut self) {
        let round = self.round;
        let mut hits = vec![];
        let guns: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && !self.units[i].fleeing).collect();
        for i in guns {
            let Some((die, range)) = self.units[i].t.abilities.iter().find_map(|a| if let Ability::Turret { die, range } = a { Some((*die, *range)) } else { None }) else {
                continue;
            };
            let u = &self.units[i];
            if u.stunned || u.blind_until >= round || u.silenced_until >= round || u.curled || u.muddled >= round || (u.born == round && round > 0) {
                continue;
            }
            // the nearest, whatever the golem's own sight prefers
            let Some(j) = self
                .enemies_of(i)
                .filter(|&j| !self.is_wall(j) && self.dist(i, j) <= range as i32 && !self.covered(i, j))
                .filter(|&j| self.weather != Weather::Night || self.dist(i, j) <= NIGHT_SIGHT || self.lit(j) || self.units[i].t.has(Trait::Flare))
                .min_by_key(|&j| (self.dist(i, j), self.units[j].hp, j))
            else {
                continue;
            };
            if self.enemies_of(i).any(|k| self.units[k].t.has(Trait::Cloud) && self.dist(i, k) <= 1) {
                continue; // a midge cloud on it: the turret sees nothing
            }
            self.ev(Event::Cast { u: i, kind: Cast::Turret, t: j });
            let raw = self.rng.damage(die, 0);
            hits.push(Hit { attacker: i, target: j, raw, dmg: Dmg::Pierce, ..Default::default() });
        }
        for h in hits {
            self.apply(h);
        }
    }

    /// An adjacent ally with Питание: fire and lightning modules recharge a round sooner.
    pub(super) fn powered(&self, i: usize) -> bool {
        let side = self.units[i].side;
        self.live.iter().copied().any(|k| {
            k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Pitanie) && self.dist(i, k) <= 1
        })
    }

    pub(super) fn act(&mut self, i: usize, hits: &mut Vec<Hit>) {
        let round = self.round;
        if self.units[i].silenced_until >= round {
            return; // Замыкание: the windings are shorted
        }
        // Смертник: two enemies beside it, or one and itself below half its health — it blows up
        if self.units[i].t.has(Trait::Bomber) {
            let adj = self.adjacent_enemies(i).len();
            if adj >= 2 || (adj >= 1 && self.units[i].hp * 2 < self.units[i].t.hp) {
                self.blow_up(i);
                return;
            }
        }
        // a spinner spins every fourth round: to catch an enemy beside it not in the web yet, or when it has nothing to
        // strike at anyway (a shooter with a target in range shoots, one beside webbed enemies strikes them)
        if self.units[i].t.has(Trait::Spinner) && round % 4 == 1 {
            let adj = self.adjacent_enemies(i);
            let fresh = adj.iter().any(|&j| !self.on_enemy(j, &self.web));
            let idle = adj.is_empty() && (self.units[i].t.range <= 1 || self.ranged_target(i, self.units[i].t.range).is_none());
            if fresh || idle {
                self.spin(i);
                return;
            }
        }
        // Эпидемия: every fourth round the Plague spits spores at the nearest enemy not sick yet, wherever it is
        if self.units[i].t.has(Trait::Contagion) && round.is_multiple_of(4) {
            let near = self
                .enemies_of(i)
                .filter(|&j| self.units[j].t.is_army() && self.units[j].infected.is_none())
                .min_by_key(|&j| (self.dist(i, j), j));
            if let Some(j) = near {
                if self.infect(j, self.units[i].side) {
                    self.ev(Event::Cast { u: i, kind: Cast::Contagion, t: j });
                }
            }
        }
        let powered = self.powered(i);
        // Гаснет: the firebox out — the fire modules silent
        let doused = self.units[i].doused_until >= round;
        let every_of = |every: u32, dmg: Dmg| if powered && matches!(dmg, Dmg::Fire | Dmg::Shock) { (every - 1).max(1) } else { every };
        // the Foundry's limb mounts work besides the blow, whatever else the golem does this round: an ability that takes
        // the blow's place (a throw, a quake) must not take theirs too
        for ab in self.units[i].t.abilities.clone() {
            match ab {
                Ability::Claw { every } => {
                    // every few rounds it grabs the one beside it that strikes hardest, if it is smaller, and holds it
                    // till the next grab: while it is in the claw (beside it, alive) it strikes no blow and walks nowhere
                    let me = self.units[i].t.size;
                    let held = self.units[i].grip.filter(|&j| self.units[j].present() && self.dist(i, j) <= 1);
                    let grab = if round.is_multiple_of(every) {
                        self.adjacent_enemies(i)
                            .into_iter()
                            .filter(|&j| self.units[j].t.size < me && !self.units[j].t.has(Trait::Unstoppable) && !self.is_wall(j) && !self.units[j].t.has(Trait::Building))
                            .max_by_key(|&j| (self.units[j].t.die as i32 + 2 * self.units[j].t.bonus, Reverse(j)))
                    } else {
                        None
                    };
                    if let Some(j) = grab.filter(|&j| held != Some(j)) {
                        self.ev(Event::Cast { u: i, kind: Cast::Claw, t: j });
                    }
                    self.units[i].grip = grab.or(held);
                    if let Some(j) = self.units[i].grip {
                        self.stun(j);
                        self.units[j].stuck_until = self.units[j].stuck_until.max(round + 1);
                        // and it squeezes: 1–6 crushing a round
                        hits.push(Hit { attacker: i, target: j, raw: self.rng.damage(6, 0), dmg: Dmg::Blunt, ..Default::default() });
                    }
                }
                Ability::Rockets { every, die, bonus, range } if round.is_multiple_of(every_of(every, Dmg::Fire)) && !doused => {
                    // into the thickest of them: the enemy with the most of its own round it
                    let crowd = |b: &Battle, c: usize| b.enemies_of(i).filter(|&k| b.dist(k, c) <= 1).count();
                    let aim = self
                        .enemies_of(i)
                        .filter(|&c| !self.is_wall(c) && (2..=range as i32).contains(&self.dist(i, c)))
                        .max_by_key(|&c| (crowd(self, c), Reverse(self.dist(i, c)), Reverse(c)));
                    if let Some(tj) = aim {
                        self.ev(Event::Cast { u: i, kind: Cast::Rockets, t: tj });
                        let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(v, tj) <= 1).collect();
                        for v in victims {
                            let raw = self.rng.damage(die, bonus);
                            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
                        }
                    }
                }
                Ability::Harpoon { every, range } if round.is_multiple_of(every) => self.harpoon(i, range, hits),
                Ability::Magnet { every, repel } => {
                    if repel {
                        self.repel(i);
                    }
                    if round.is_multiple_of(every) {
                        self.magnet(i);
                    }
                }
                Ability::Blades { every } if round.is_multiple_of(every_of(every, Dmg::Fire)) => {
                    let side = self.units[i].side;
                    let ally = self.live.iter().copied()
                        .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
                        .filter(|&k| !self.units[k].t.has(Trait::NoAttack) && self.dist(i, k) <= 1)
                        .max_by_key(|&k| (self.units[k].t.die as i32 + 2 * self.units[k].t.bonus, Reverse(k)));
                    if let Some(k) = ally {
                        self.units[k].blazing = round;
                        self.ev(Event::Cast { u: i, kind: Cast::Blades, t: k });
                    }
                }
                Ability::Whistle { every, die, radius } if round.is_multiple_of(every) => {
                    let near: Vec<usize> = self.enemies_of(i).filter(|&j| !self.is_wall(j) && self.dist(i, j) <= radius as i32).collect();
                    if !near.is_empty() {
                        self.ev(Event::Cast { u: i, kind: Cast::Whistle, t: i });
                        for j in near {
                            self.fear_check(j, die);
                        }
                    }
                }
                Ability::Grease { every } if round.is_multiple_of(every) => {
                    let side = self.units[i].side;
                    let ally = self.live.iter().copied()
                        .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
                        .filter(|&k| !self.units[k].t.has(Trait::NoAttack) && self.dist(i, k) <= 1)
                        .max_by_key(|&k| (self.units[k].t.die as i32 + 2 * self.units[k].t.bonus, Reverse(k)));
                    if let Some(k) = ally {
                        self.units[k].greased = round + 1;
                        self.ev(Event::Cast { u: i, kind: Cast::Grease, t: k });
                    }
                }
                Ability::OilTank { every } if round.is_multiple_of(every) => {
                    let near = self
                        .enemies_of(i)
                        .filter(|&j| !self.units[j].soaked && !self.is_wall(j) && !self.units[j].t.has(Trait::Building) && self.dist(i, j) <= 4)
                        .min_by_key(|&j| (self.dist(i, j), j));
                    if let Some(j) = near {
                        self.units[j].soaked = true;
                        self.ev(Event::Cast { u: i, kind: Cast::Oil, t: j });
                        let cells: Vec<usize> = self.cells_of(j).filter(|&c| self.ground[c] != CRUST && self.flames[c] == 0).collect();
                        for c in cells {
                            self.ground[c] = OIL;
                        }
                    }
                }
                _ => {}
            }
        }
        // Жадная топка: fed three burning ones, the firebox spits a fireball, besides its blow
        if self.units[i].t.has(Trait::Greedy) && self.units[i].furnace >= 3 && !doused {
            if let Some(tj) = self.ranged_target(i, 5) {
                self.units[i].furnace -= 3;
                self.ev(Event::Cast { u: i, kind: Cast::Fireball, t: tj });
                let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(v, tj) <= 1).collect();
                for v in victims {
                    let raw = self.rng.damage(6, 2);
                    hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
                }
            }
        }
        // a deployed golem works as its build does, besides its blow
        if self.units[i].deployed {
            if let Some(b) = self.units[i].t.build() {
                self.built(i, b, hits);
            }
        }
        let abilities = self.units[i].t.abilities.clone();
        for ab in abilities {
            match ab {
                Ability::Discharge { every, radius } if round.is_multiple_of(every_of(every, Dmg::Shock)) => {
                    // through the ground: those in the air feel nothing
                    let near: Vec<usize> =
                        self.enemies_of(i).filter(|&j| !self.is_wall(j) && !self.units[j].t.has(Trait::Flyer) && self.dist(i, j) <= radius as i32).collect();
                    if !near.is_empty() {
                        self.ev(Event::Cast { u: i, kind: Cast::Discharge, t: i });
                        for j in near {
                            let raw = self.rng.damage(4, 0);
                            hits.push(Hit { attacker: i, target: j, raw, dmg: Dmg::Shock, stun: true, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Firewall { cells } if self.units[i].once & ONCE_FIREWALL == 0 => {
                    if let Some(tj) = self.ranged_target(i, self.units[i].t.range) {
                        self.units[i].once |= ONCE_FIREWALL;
                        self.ev(Event::Cast { u: i, kind: Cast::Firewall, t: tj });
                        self.fire_wall(i, tj, cells);
                        return;
                    }
                }
                Ability::Breath { every, die } if round.is_multiple_of(every_of(every, Dmg::Fire)) && !doused => {
                    if let Some((tj, _)) = self.nearest_enemy(i).filter(|&(_, d)| d <= 2) {
                        // ahead: toward the nearest one, two cells out
                        let c = |b: &Battle, k: usize| (2 * b.units[k].x + b.units[k].fp(), 2 * b.units[k].y + b.units[k].fp());
                        let ((ix, iy), (tx, ty)) = (c(self, i), c(self, tj));
                        let victims: Vec<usize> = self
                            .enemies_of(i)
                            .filter(|&v| !self.is_wall(v) && self.dist(i, v) <= 2)
                            .filter(|&v| {
                                let (vx, vy) = c(self, v);
                                (vx - ix) * (tx - ix) + (vy - iy) * (ty - iy) > 0
                            })
                            .collect();
                        self.ev(Event::Cast { u: i, kind: Cast::Breath, t: tj });
                        for v in victims {
                            let raw = self.rng.damage(die, 0);
                            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Bomb { every, die, bonus } if round.is_multiple_of(every_of(every, Dmg::Fire)) && !doused => {
                    if let Some(tj) = self.ranged_target(i, self.units[i].t.range) {
                        let (x, y, side) = (self.units[tj].x, self.units[tj].y, self.units[i].side);
                        self.ev(Event::Cast { u: i, kind: Cast::Bomb, t: tj });
                        self.bombs.push(Bomb { x, y, at: round + FUSE, by: i, side, die, bonus });
                        return;
                    }
                }
                Ability::Weld { every, amount } if round.is_multiple_of(every) => {
                    if self.weld(i, amount, hits) {
                        return;
                    }
                }
                Ability::Overload { every } if round.is_multiple_of(every) => {
                    let side = self.units[i].side;
                    let ally = self.live.iter().copied()
                        .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
                        .filter(|&k| !self.units[k].t.has(Trait::NoAttack) && self.dist(i, k) <= 1)
                        .max_by_key(|&k| (self.units[k].t.die as i32 + 2 * self.units[k].t.bonus, Reverse(k)));
                    if let Some(k) = ally {
                        self.units[k].overloaded = round;
                        self.ev(Event::Cast { u: i, kind: Cast::Overload, t: k });
                        return;
                    }
                }
                Ability::Fireball { every, die, bonus, range } if round.is_multiple_of(every_of(every, Dmg::Fire)) && !doused => {
                    if let Some(tj) = self.ranged_target(i, range) {
                        self.ev(Event::Cast { u: i, kind: Cast::Fireball, t: tj });
                        let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(v, tj) <= 1).collect();
                        for v in victims {
                            let raw = self.rng.damage(die, bonus);
                            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Repair { every, amount } if round.is_multiple_of(every) => {
                    if self.repair(i, amount) {
                        return;
                    }
                }
                // Ярость машины: below half his health, every 2 rounds and a cell wider; Второе сердце: owed at once
                Ability::Quake { every, die, bonus, radius }
                    if round.is_multiple_of(if self.furious(i) { every.min(2) } else { every }) || self.units[i].heart_quake =>
                {
                    let radius = radius + u32::from(self.furious(i));
                    // the ground shakes: those in the air feel nothing
                    let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(i, v) <= radius as i32 && !self.units[v].t.has(Trait::Flyer)).collect();
                    if !victims.is_empty() {
                        // the second heart's blow: spent when it shakes someone
                        self.units[i].heart_quake = false;
                        self.ev(Event::Cast { u: i, kind: Cast::Quake, t: i });
                        for v in victims {
                            let raw = self.rng.damage(die, bonus);
                            let stun = self.units[v].t.size <= 2;
                            let knock = self.units[i].t.has(Trait::Shockwave);
                            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Blunt, melee: true, stun, knock, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Tinker { every } if round.is_multiple_of(every) => {
                    let side = self.units[i].side;
                    let near: Vec<usize> =
                        self.live.iter().copied().filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem && self.dist(i, k) <= 2).collect();
                    if !near.is_empty() {
                        let k = near[self.rng.die(near.len() as u32) as usize - 1];
                        self.ev(Event::Cast { u: i, kind: Cast::Tinker, t: k });
                        match self.rng.die(4) {
                            1 => self.units[k].t.abilities.push(Ability::Flail),
                            2 => self.units[k].t.abilities.push(Ability::Bolt { every: 2, die: 6, bonus: 2, dmg: Dmg::Blunt, range: 3 }),
                            3 => self.units[k].plates += 2,
                            _ => self.units[k].t.abilities.push(Ability::Repair { every: 2, amount: 3 }),
                        }
                    }
                }
                Ability::Volley { every, die, bonus, dmg } if round.is_multiple_of(every_of(every, dmg)) && !(doused && dmg == Dmg::Fire) => {
                    // Требушет: not within two cells; beside a wall of its side +2
                    let treb = self.units[i].t.has(Trait::Trebuchet);
                    let bonus = bonus + if treb && self.beside_wall(i) { 2 } else { 0 };
                    if let Some(tj) = self.ranged_target(i, self.units[i].t.range).filter(|&tj| !treb || self.dist(i, tj) > 2) {
                        self.ev(Event::Cast { u: i, kind: Cast::Volley, t: tj });
                        let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(v, tj) <= 1).collect();
                        for v in victims {
                            let raw = self.rng.damage(die, bonus);
                            hits.push(Hit { attacker: i, target: v, raw, dmg, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Flash { every } if round.is_multiple_of(every) => {
                    let adj = self.adjacent_enemies(i);
                    if !adj.is_empty() {
                        self.ev(Event::Cast { u: i, kind: Cast::Flash, t: i });
                        // eyes dazzled once see again for a while: no one stays blind all battle under a cloud of
                        // fireflies
                        for j in adj {
                            if self.units[j].blind_until + 2 < round {
                                self.units[j].blind_until = round + 1;
                                self.ev(Event::Blind { t: j });
                            }
                        }
                        return;
                    }
                }
                Ability::Spit { every, die } if round.is_multiple_of(every) => {
                    if let Some(tj) = self.ranged_target(i, self.units[i].t.range) {
                        self.ev(Event::Cast { u: i, kind: Cast::Spit, t: tj });
                        self.units[tj].glued_until = round + 1;
                        if !self.units[tj].t.has(Trait::PoisonImmune) {
                            self.units[tj].poison += self.rng.die(die) as i32;
                        }
                        self.ev(Event::Glue { t: tj });
                        return;
                    }
                }
                Ability::Brood { every, n } if round.is_multiple_of(every) => {
                    // Засада: out of the ground beside the nearest enemy
                    let near = self.units[i].t.has(Trait::Ambush).then(|| self.nearest_enemy(i)).flatten();
                    let (side, x, y) = match near {
                        Some((j, _)) => (self.units[i].side, self.units[j].x, self.units[j].y),
                        None => (self.units[i].side, self.units[i].x, self.units[i].y),
                    };
                    // a caste's brood (Кормилица) is of the caste too: over the limit
                    let caste = self.units[i].t.has(Trait::Kept);
                    for _ in 0..n {
                        if !caste && !self.room(side) {
                            break;
                        }
                        let mut larva = self.larva(side);
                        if caste {
                            larva.traits.push(Trait::Kept);
                        }
                        self.spawn(side, larva, x, y);
                    }
                }
                Ability::Mark { every } if round.is_multiple_of(every) => {
                    let side = self.units[i].side as usize;
                    let target = self.enemies_of(i).max_by_key(|&j| {
                        let t = &self.units[j].t;
                        (t.die as i32 + 2 * t.bonus, Reverse(j))
                    });
                    self.mark[side] = target;
                    if let Some(t) = target {
                        self.ev(Event::Mark { t });
                    }
                }
                Ability::Bolt { every, die, bonus, dmg, range } if round.is_multiple_of(every_of(every, dmg)) => {
                    // Немота (the psi bolt's graft): the thought goes at the one within reach that strikes hardest
                    let hush = range > 1 && self.units[i].t.has(Trait::Hush) && self.units[i].t.level(Trait::PsiBolt) > 0;
                    let normal = if range <= 1 { self.melee_target(i) } else { self.ranged_target(i, range) };
                    let target = if hush && normal.is_some() {
                        let night = self.weather == Weather::Night && !self.units[i].t.has(Trait::Flare);
                        self.enemies_of(i)
                            .filter(|&j| !self.is_wall(j) && !self.units[j].t.has(Trait::Ghost) && !self.covered(i, j))
                            .map(|j| (j, self.dist(i, j)))
                            .filter(|&(j, d)| d <= range as i32 && (!night || d <= NIGHT_SIGHT || self.lit(j)))
                            .max_by_key(|&(j, d)| (self.units[j].t.die as i32 + 2 * self.units[j].t.bonus, Reverse(d), Reverse(j)))
                            .map(|(j, _)| j)
                            .or(normal)
                    } else {
                        normal
                    };
                    if let Some(tj) = target {
                        if range > 1 && self.smoke_miss(i, tj) {
                            return;
                        }
                        self.ev(Event::Cast { u: i, kind: Cast::Bolt, t: tj });
                        let raw = self.rng.damage(die, bonus);
                        // Пси-стрела: at its second level (Эхо) the thought leaps on to one beside the target, at its
                        // third (Оглушение) it stuns
                        let psi = self.units[i].t.level(Trait::PsiBolt);
                        hits.push(Hit { attacker: i, target: tj, raw, dmg, stun: psi >= 3, ..Default::default() });
                        // Немота (the bolt's graft): the one struck loses its next action
                        if psi > 0 && self.units[i].t.has(Trait::Hush) && !self.units[tj].t.has(Trait::Unstoppable) {
                            self.units[tj].silenced_until = self.units[tj].silenced_until.max(round + 1);
                            self.ev(Event::Stun { t: tj });
                        }
                        if psi >= 2 {
                            for v in self.beside(i, tj, 1) {
                                hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, stun: psi >= 3, ..Default::default() });
                            }
                        }
                        return;
                    }
                }
                Ability::Hurl { every, range } if round.is_multiple_of(every) => {
                    if self.hurl(i, range, hits) {
                        return;
                    }
                }
                Ability::Capture { every } if round.is_multiple_of(every) => {
                    if self.capture(i) {
                        return;
                    }
                }
                Ability::Plating { every } if round.is_multiple_of(every) => {
                    if let Some(l) = self.leader_on(self.units[i].side).filter(|&l| self.dist(i, l) <= RETINUE && self.units[l].plates < PLATED_MOST) {
                        self.units[l].plates += 1;
                        self.ev(Event::Cast { u: i, kind: Cast::Weld, t: l });
                        return;
                    }
                }
                Ability::Muddle { every, range } if round.is_multiple_of(every) => {
                    let near = self
                        .enemies_of(i)
                        .filter(|&j| self.units[j].t.is_army() && self.clear_headed(j) && self.dist(i, j) <= range)
                        .min_by_key(|&j| (self.dist(i, j), j));
                    if let Some(j) = near {
                        self.ev(Event::Cast { u: i, kind: Cast::Poker, t: j });
                        self.muddle(j);
                        return;
                    }
                }
                Ability::Swallow { every } if round.is_multiple_of(every) => {
                    if self.swallow(i) {
                        return;
                    }
                }
                Ability::Lay { every } if round.is_multiple_of(every) => {
                    if self.lay(i) {
                        return;
                    }
                }
                Ability::Raise { every, n } if round.is_multiple_of(every) => {
                    // the defense: the Necromancer's call reaches the whole field
                    if self.raise(i, n, if self.endless { W } else { 4 }) > 0 {
                        return;
                    }
                }
                Ability::Call { every, n } if round.is_multiple_of(every) => {
                    self.call(i, n);
                }
                // in the dark minds are easier to turn: a round sooner at night
                Ability::Swap { every } if round.is_multiple_of(if self.weather == Weather::Night { (every - 1).max(1) } else { every }) => {
                    self.swap(i);
                }
                Ability::Piledriver { every } if round.is_multiple_of(every) => {
                    if let Some(j) = self.melee_target(i).filter(|&j| !self.is_wall(j)) {
                        self.ev(Event::Cast { u: i, kind: Cast::Piledriver, t: j });
                        let (die, bonus, dmg) = (self.units[i].t.die, self.units[i].t.bonus, self.units[i].t.dmg);
                        // three times as hard; what the fallen one did not need goes on into the enemy behind it, three
                        // at most (the soak reckoned by health and armor, before the blows of the round land)
                        let mut raw = self.roll(i, die, bonus) * 3;
                        let mut struck = vec![j];
                        loop {
                            let t = *struck.last().unwrap();
                            hits.push(Hit { attacker: i, target: t, raw, dmg, melee: true, stun: true, knock: true, ..Default::default() });
                            // the soak in the blow's own terms: armor that holds the blow takes twice its share, armor it
                            // breaks half
                            let at = self.units[t].t.armor_type;
                            let soak = self.units[t].hp + self.units[t].armor.max(0);
                            let soak = if at.resists(dmg) { soak * 2 } else if at.weak_to(dmg) { (soak + 1) / 2 } else { soak };
                            let left = raw - soak;
                            if left <= 0 || struck.len() >= 3 {
                                break;
                            }
                            let dt = self.dist(i, t);
                            let next = self
                                .enemies_of(i)
                                .filter(|&v| !struck.contains(&v) && !self.is_wall(v) && self.dist(v, t) <= 1 && self.dist(i, v) >= dt)
                                .max_by_key(|&v| (self.dist(i, v), Reverse(v)));
                            let Some(v) = next else { break };
                            raw = left;
                            struck.push(v);
                        }
                        return;
                    }
                }
                _ => {}
            }
        }
        // Долгая стройка: a construction golem strikes nothing till it has deployed
        if self.units[i].t.has(Trait::NoAttack) || (self.units[i].t.build().is_some() && !self.units[i].deployed) {
            return;
        }
        self.normal_attack(i, hits);
    }

    /// Подъём мёртвых: up to `n` of the fallen within `reach` cells of the Necromancer — of either side, not leaders,
    /// not eaten, not raised already — rise as his skeletons (no army: they fall when he falls). How many rose.
    /// The Lord of the Thicket's roots (the defense): they break up under `t` — `raw`, a blunt blow by `by` — and hold
    /// the enemies of `by` beside it for a round.
    pub fn roots_under(&mut self, by: usize, t: usize, raw: i32) {
        self.ev(Event::Cast { u: by, kind: Cast::Roots, t });
        self.hurt_by(by, t, raw, Dmg::Blunt);
        let held: Vec<usize> = self.enemies_of(by).filter(|&j| j != t && self.dist(j, t) <= 1 && !self.units[j].t.has(Trait::Building)).collect();
        for j in held {
            self.units[j].glued_until = self.units[j].glued_until.max(self.round + 1);
        }
    }

    /// Тлен (the defense): corpse `k` rises where it lies as `body`, of `side`'s; None if there is no room near it.
    pub fn rise(&mut self, k: usize, side: u8, body: Template) -> Option<usize> {
        let (x, y) = (self.units[k].x, self.units[k].y);
        self.units[k].spent = true;
        let b = self.spawn(side, body, x, y)?;
        self.ev(Event::Cast { u: b, kind: Cast::Raise, t: b });
        Some(b)
    }

    /// Whether `k` lies on the field as a corpse that can still rise or be taken: fallen, not used up, not swallowed,
    /// of an army, not a leader, not one that has risen already.
    pub fn corpse(&self, k: usize) -> bool {
        let u = &self.units[k];
        !u.alive && !u.spent && u.on_field && u.inside.is_none() && u.t.is_army() && !u.t.has(Trait::Leader) && !u.t.has(Trait::Husk)
    }

    pub(super) fn raise(&mut self, i: usize, n: u32, reach: i32) -> u32 {
        let (side, ix, iy, f) = (self.units[i].side, self.units[i].x, self.units[i].y, self.units[i].fp());
        let mut dead: Vec<usize> = (0..self.units.len())
            .filter(|&k| self.corpse(k))
            .filter(|&k| rect_dist(ix, iy, f, self.units[k].x, self.units[k].y, self.units[k].fp()) <= reach)
            .collect();
        dead.sort_by_key(|&k| (rect_dist(ix, iy, f, self.units[k].x, self.units[k].y, self.units[k].fp()), k));
        let mut up = 0;
        for k in dead.into_iter().take(n as usize) {
            let mut bones = crate::data::unit("skelet");
            bones.traits.retain(|x| *x != Trait::Reassemble);
            bones.traits.push(Trait::Raised);
            let (x, y) = (self.units[k].x, self.units[k].y);
            self.units[k].spent = true;
            if let Some(b) = self.spawn(side, bones, x, y) {
                self.ev(Event::Cast { u: i, kind: Cast::Raise, t: b });
                up += 1;
            }
        }
        up
    }

    /// Зов чащи: `n` wolves come out of the woods behind the enemy — beside its rearmost body.
    pub(super) fn call(&mut self, i: usize, n: u32) {
        let side = self.units[i].side;
        let rear = self.enemies_of(i).filter(|&j| !self.is_wall(j)).max_by_key(|&j| if side == 0 { self.units[j].x } else { -self.units[j].x });
        let Some(j) = rear else { return };
        let (x, y) = (self.units[j].x, self.units[j].y);
        // its pack: `CALLED` alive at most — the rest come as those fall
        let alive = self.live.iter().filter(|&&k| self.units[k].called_by == Some(i) && self.units[k].alive).count();
        for _ in 0..(n as usize).min(CALLED.saturating_sub(alive)) {
            if let Some(w) = self.spawn(side, crate::data::unit("volk"), x, y) {
                self.units[w].called_by = Some(i);
                self.ev(Event::Cast { u: i, kind: Cast::Call, t: w });
            }
        }
    }

    /// Бросок титана: grab the biggest enemy beside (up to size 5, not the unstoppable, not a wall) and hurl it into the
    /// thickest of its own within `range`. False if there is no one to grab or nowhere to throw it.
    pub(super) fn hurl(&mut self, i: usize, range: u32, hits: &mut Vec<Hit>) -> bool {
        let Some(t) = self
            .adjacent_enemies(i)
            .into_iter()
            .filter(|&j| self.units[j].t.size <= 5 && !self.rooted(j) && !self.is_wall(j))
            .max_by_key(|&j| (self.units[j].t.size, self.units[j].hp, Reverse(j)))
        else {
            return false;
        };
        let side = self.units[t].side;
        // where its own stand thickest: the one of them with the most of its side round it, within range
        // (the living only, gathered once: round every aim, every body ever made was a slow throw late in a defense)
        let theirs: Vec<usize> = self.live.iter().copied().filter(|&k| k != t && self.units[k].side == side && self.units[k].present()).collect();
        let crowd = |b: &Battle, c: usize| theirs.iter().filter(|&&k| b.dist(k, c) <= 1).count();
        let Some(aim) = self
            .enemies_of(i)
            .filter(|&c| c != t && !self.is_wall(c) && self.dist(i, c) <= range as i32 && self.dist(i, c) >= 2)
            .max_by_key(|&c| (crowd(self, c), self.dist(i, c), Reverse(c)))
        else {
            return false;
        };
        let (size, ox, oy) = (self.units[t].t.size, self.units[t].x, self.units[t].y);
        let (ax, ay) = (self.units[aim].x, self.units[aim].y);
        self.grid.sub(size, ox, oy);
        let Some((lx, ly)) = self.free_spot_near(side, size, ax, ay, 2) else {
            self.grid.add(side, size, ox, oy);
            return false;
        };
        self.units[t].x = lx;
        self.units[t].y = ly;
        self.grid.add(side, size, lx, ly);
        self.ev(Event::Thrown { u: i, t, fx: ox, fy: oy, x: lx, y: ly });
        // it comes down on spilt oil with the mace's sparks still on it: the oil catches
        if self.on_ground(t, OIL) {
            self.ignite(t);
        }
        self.ev(Event::Cast { u: i, kind: Cast::Hurl, t });
        hits.push(Hit { attacker: i, target: t, raw: self.rng.damage(10, 2), dmg: Dmg::Blunt, ..Default::default() });
        let under: Vec<usize> = theirs.into_iter().filter(|&k| self.units[k].present() && !self.units[k].t.has(Trait::Flyer) && self.dist(k, t) <= 1).collect();
        for k in under {
            let stun = self.units[k].t.size <= 2;
            // knocked away from where it came down — and they bowl over the ones behind them
            hits.push(Hit { attacker: i, target: k, raw: self.rng.damage(6, 0), dmg: Dmg::Blunt, stun, knock: true, from: Some(t), ..Default::default() });
        }
        true
    }

    /// Гарпун: the enemy within `range` (two cells off at least, not bigger than the golem) that strikes hardest,
    /// harpooned and dragged to a cell beside it — onto the golem, off the frail ones — dazed, and struck there by its
    /// blow, besides the golem's own blow that round. Nothing if none fits or there is no room beside it.
    pub(super) fn harpoon(&mut self, i: usize, range: u32, hits: &mut Vec<Hit>) {
        let me = self.units[i].t.size;
        let Some(t) = self
            .enemies_of(i)
            .filter(|&j| (2..=range as i32).contains(&self.dist(i, j)))
            .filter(|&j| {
                let u = &self.units[j];
                !self.is_wall(j) && u.t.size <= me && !self.rooted(j) && !u.t.has(Trait::Building) && !u.t.has(Trait::Boss) && !u.t.has(Trait::Ghost)
            })
            .max_by_key(|&j| (self.units[j].t.die as i32 + 2 * self.units[j].t.bonus, Reverse(self.dist(i, j)), Reverse(j)))
        else {
            return;
        };
        let (side, size, ox, oy) = (self.units[t].side, self.units[t].t.size, self.units[t].x, self.units[t].y);
        let (gx, gy, gf) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        let f = footprint(size);
        self.grid.sub(size, ox, oy);
        // a cell beside the golem, the nearest to where it stood
        let mut best: Option<(i32, i32, i32)> = None;
        for y in gy - f..=gy + gf {
            for x in gx - f..=gx + gf {
                if rect_dist(gx, gy, gf, x, y, f) == 1 && self.grid.can_place(side, size, x, y) {
                    let d = (x - ox).pow(2) + (y - oy).pow(2);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, x, y));
                    }
                }
            }
        }
        let Some((_, lx, ly)) = best else {
            self.grid.add(side, size, ox, oy);
            return;
        };
        self.units[t].x = lx;
        self.units[t].y = ly;
        self.grid.add(side, size, lx, ly);
        self.ev(Event::Thrown { u: i, t, fx: ox, fy: oy, x: lx, y: ly });
        self.ev(Event::Cast { u: i, kind: Cast::Harpoon, t });
        self.stun(t);
        // and the golem strikes it at once, as it hangs on the line
        self.melee_blow(i, t, hits);
    }

    /// Глотает целиком: swallow the biggest enemy beside smaller than itself (its growth makes it bigger) — whole, off
    /// the field into the belly. False if the belly is full or no one fits.
    /// Ярость машины: the Colossus with it, below half his health.
    pub(super) fn furious(&self, i: usize) -> bool {
        self.units[i].t.has(Trait::Fury) && self.units[i].hp * 2 < self.units[i].t.hp
    }

    /// Захват: `i` takes the strongest enemy within `CAPTURE_REACH` cells — not a boss, not a leader, not the dead,
    /// not a building, not one that cannot be moved. It leaves its side as if it fell, with no corpse (its wave counts
    /// it gone, it pays as one eaten whole), and the same body stands where it stood, its wounds on it, for `i`'s side
    /// till the battle is over (`melt_ghosts`).
    pub(super) fn capture(&mut self, i: usize) -> bool {
        let side = self.units[i].side;
        let Some(j) = self
            .enemies_of(i)
            .filter(|&j| {
                let t = &self.units[j].t;
                self.dist(i, j) <= CAPTURE_REACH
                    && t.is_army()
                    && !t.has(Trait::Boss)
                    && !t.has(Trait::Leader)
                    && !t.has(Trait::Undead)
                    && !t.has(Trait::Unstoppable)
                    && !t.has(Trait::Thrall)
                    && self.units[j].inside.is_none()
            })
            .max_by_key(|&j| (self.units[j].t.die as i32 + 2 * self.units[j].t.bonus, self.units[j].hp, Reverse(j)))
        else {
            return false;
        };
        let mut thrall = self.units[j].t.clone();
        thrall.traits.push(Trait::Thrall);
        let (x, y, hp) = (self.units[j].x, self.units[j].y, self.units[j].hp);
        self.lift(j);
        self.units[j].on_field = false;
        self.units[j].alive = false;
        self.ev(Event::Left { t: j });
        let id = self.place(side, thrall, x, y);
        self.units[id].hp = hp;
        self.ev(Event::Summon { u: id });
        self.ev(Event::Cast { u: i, kind: Cast::Capture, t: id });
        true
    }

    /// The leaders' paths at a death of `t` (of `side`, at `x`, `y`): the Maniac's kill (Мясорубка), the Mother's carrion
    /// brood (Кладка в падали), the Plague's pestilence (Мор).
    pub(super) fn leaders_paths_on_a_death(&mut self, t: usize, side: u8, x: i32, y: i32) {
        if let Some(k) = self.units[t].slain_by.filter(|&k| self.units[k].side != side && self.units[k].t.has(Trait::Frenzy)) {
            self.units[k].frenzy = self.round + 1;
        }
        let mother = self
            .live
            .iter()
            .copied()
            .find(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::CarrionBrood) && self.dist(k, t) <= 2);
        if let Some(m) = mother {
            let ms = self.units[m].side;
            if self.room(ms) {
                let larva = self.larva(ms);
                self.spawn(ms, larva, x, y);
            }
        }
        if let Some(by) = self.units[t].infected {
            let plague = self.live.iter().copied().any(|k| self.units[k].side == by && self.units[k].present() && self.units[k].t.has(Trait::Pestilence));
            if plague {
                let near: Vec<usize> = self
                    .live
                    .iter()
                    .copied()
                    .filter(|&v| v != t && self.units[v].side == side && self.units[v].present() && self.units[v].t.is_army() && self.units[v].infected.is_none())
                    .filter(|&v| rect_dist(x, y, self.units[t].fp(), self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                    .collect();
                for v in near {
                    if self.infect(v, by) {
                        self.ev(Event::Cast { u: t, kind: Cast::Contagion, t: v });
                    }
                }
            }
        }
    }

    pub(super) fn swallow(&mut self, i: usize) -> bool {
        if self.units[i].belly.is_some() {
            return false;
        }
        let me = self.units[i].t.size + self.units[i].growth;
        // Бездна: anyone, however big, but a boss
        let abyss = self.units[i].t.has(Trait::Abyss);
        let Some(t) = self
            .adjacent_enemies(i)
            .into_iter()
            .filter(|&j| {
                let u = &self.units[j];
                (u.t.size < me || abyss) && u.t.is_army() && !u.t.has(Trait::Unstoppable) && !u.t.has(Trait::Boss)
            })
            .max_by_key(|&j| (self.units[j].t.size, Reverse(self.units[j].hp), Reverse(j)))
        else {
            return false;
        };
        let (size, x, y) = (self.units[t].t.size, self.units[t].x, self.units[t].y);
        self.grid.sub(size, x, y);
        self.units[t].on_field = false;
        self.units[t].inside = Some(i);
        self.units[i].belly = Some(t);
        self.units[i].last_meal = self.round;
        self.ev(Event::Swallow { u: i, t });
        true
    }

    /// The belly at the end of a round: the swallowed is digested, past its armor, and strikes from within, past the
    /// Devourer's; digested, it is a meal.
    pub(super) fn digest(&mut self, i: usize) {
        let Some(t) = self.units[i].belly else { return };
        if !self.units[i].present() || !self.units[t].alive {
            self.units[i].belly = None;
            return;
        }
        self.units[i].last_meal = self.round;
        let raw = self.rng.damage(6, 2 * self.units[i].growth as i32);
        self.units[t].hp -= raw;
        self.ev(Event::Hit { a: i, t, dmg: raw });
        if self.units[t].hp <= 0 {
            self.units[i].belly = None;
            // what comes out of it (larvae of an infected one) comes out of the Devourer
            self.units[t].x = self.units[i].x;
            self.units[t].y = self.units[i].y;
            self.kill(t);
            self.credit(i);
            self.ev(Event::Cast { u: i, kind: Cast::Devour, t });
            self.eaten[self.units[i].side as usize % 2].push(t);
            self.eat(i);
            // Выводок из брюха: two larvae of his swarm come back up
            if self.units[i].t.has(Trait::BellyBrood) {
                let (side, x, y) = (self.units[i].side, self.units[i].x, self.units[i].y);
                for _ in 0..2 {
                    if self.room(side) {
                        let larva = self.larva(side);
                        self.spawn(side, larva, x, y);
                    }
                }
            }
            // Отрыжка: what is left of it comes back up as acid over the enemies round him
            if self.units[i].t.has(Trait::Belch) {
                self.ev(Event::Cast { u: i, kind: Cast::Spit, t: i });
                let near: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(i, v) <= 2).collect();
                for v in near {
                    let raw = self.rng.damage(6, 0);
                    let dd = self.calc(v, raw, Dmg::Acid, false);
                    self.corrode(v);
                    self.units[v].hp -= dd;
                    self.ev(Event::Hit { a: i, t: v, dmg: dd });
                    if self.units[v].hp <= 0 {
                        self.kill(v);
                    }
                }
            }
            return;
        }
        let u = &self.units[t];
        if u.t.has(Trait::NoAttack) || u.stunned {
            return;
        }
        let back = self.rng.damage(u.t.die, u.t.bonus);
        self.units[i].hp -= back;
        self.ev(Event::Hit { a: t, t: i, dmg: back });
        if self.units[i].hp <= 0 {
            self.kill(i);
        }
    }

    /// Кладка стены: a wall on a free cell beside the mason, the enemy's side first — under the enemy's nose too. False
    /// if no enemy is near enough to build against, it has laid its share, or there is no room.
    pub(super) fn lay(&mut self, i: usize) -> bool {
        if self.units[i].laid >= LAY_MAX || (self.endless && self.laid_walls(self.units[i].side) >= WALLS_STANDING) {
            return false;
        }
        let Some((e, d)) = self.nearest_enemy(i) else { return false };
        if d > 8 {
            return false;
        }
        let (side, x, y, f) = (self.units[i].side, self.units[i].x, self.units[i].y, self.units[i].fp());
        let (ex, ey, ef) = (self.units[e].x, self.units[e].y, self.units[e].fp());
        let ahead = if side == 0 { 1 } else { -1 };
        let wall = self.side_wall(side);
        let mut spots = vec![];
        for dy in -1..=f {
            for dx in -1..=f {
                let (nx, ny) = (x + dx, y + dy);
                // only between it and the nearest enemy — a wall behind or beside it walled in its own (the mason and
                // the Mechanic boxed in, shot to pieces by the mourners from four cells)
                let toward = center_d2(nx, ny, 1, ex, ey, ef) < center_d2(x, y, f, ex, ey, ef);
                if toward && rect_dist(nx, ny, 1, x, y, f) == 1 && self.grid.can_place(side, wall.size, nx, ny) {
                    // the enemy's side first, then straight in front of it
                    spots.push((-(dx * ahead), (2 * (ny - y) - f + 1).abs(), nx, ny));
                }
            }
        }
        let Some(&(_, _, nx, ny)) = spots.iter().min() else { return false };
        let w = self.place(side, wall, nx, ny);
        self.units[i].laid += 1;
        self.ev(Event::Summon { u: w });
        self.ev(Event::Cast { u: i, kind: Cast::Lay, t: w });
        true
    }

    /// A side's laid and risen walls standing (not the buildings).
    pub(super) fn laid_walls(&self, side: u8) -> usize {
        self.live.iter().filter(|&&k| {
            let u = &self.units[k];
            u.side == side && u.present() && u.t.has(Trait::Wall) && !u.t.has(Trait::Building)
        }).count()
    }

    /// Чертёж: `n` wall segments rise in front of the army — a column two cells before its front, two walls and a gap of
    /// two, from the middle of the army out. The defense: as each wave comes, those of the `n` fallen rise again.
    pub(super) fn blueprint(&mut self, i: usize, n: u32) {
        let side = self.units[i].side;
        let n = if self.endless { n.min(WALLS_STANDING.saturating_sub(self.laid_walls(side)) as u32) } else { n };
        let mine: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].side == side && self.units[k].present()).collect();
        if mine.is_empty() {
            return;
        }
        let x = if side == 0 {
            mine.iter().map(|&k| self.units[k].x + self.units[k].fp()).max().unwrap() + 1
        } else {
            mine.iter().map(|&k| self.units[k].x).min().unwrap() - 2
        };
        // the defense: his walls go up in his own zone, however far his army has gone (not across the field, where
        // the waves come in)
        let x = if !self.endless {
            x
        } else if side == 0 {
            x.min(ZONE)
        } else {
            x.max(W - ZONE - 1)
        };
        let (top, bottom) = (mine.iter().map(|&k| self.units[k].y).min().unwrap(), mine.iter().map(|&k| self.units[k].y + self.units[k].fp()).max().unwrap());
        let mid = (top + bottom) / 2;
        let wall = self.side_wall(side);
        // rows by distance from the middle; in a pattern of four a row: walls on 0 and 1, a gap on 2 and 3
        let mut rows: Vec<i32> = (0..H).filter(|y| (y - mid).rem_euclid(4) < 2).collect();
        rows.sort_by_key(|y| ((y - mid).abs(), *y));
        let mut built = 0;
        for y in rows {
            if built >= n {
                break;
            }
            if self.grid.can_place(side, wall.size, x, y) {
                let w = self.place(side, wall.clone(), x, y);
                self.ev(Event::Summon { u: w });
                self.ev(Event::Cast { u: i, kind: Cast::Lay, t: w });
                built += 1;
            }
        }
    }

    /// Подмена: the enemy's shooter or leader safest behind its line and a body of the swarm's in the thick of the fight
    /// swap places; the shooter is dazed.
    pub(super) fn swap(&mut self, i: usize) {
        let side = self.units[i].side;
        let mine = |b: &Battle, k: usize| {
            let u = &b.units[k];
            u.side == side && u.present() && !u.t.has(Trait::Leader) && u.t.is_army() && !u.t.has(Trait::Flyer)
        };
        // the swarm's bodies, once: the reckonings below go over them, not over everyone ever on the field
        let ours: Vec<usize> = self.live.iter().copied().filter(|&k| mine(self, k)).collect();
        // how far an enemy is from the nearest of the swarm
        let safety = |b: &Battle, j: usize| ours.iter().map(|&k| b.dist(j, k)).min().unwrap_or(0);
        let Some(e) = self
            .enemies_of(i)
            .filter(|&j| {
                let t = &self.units[j].t;
                (t.range > 1 || t.has(Trait::Caster) || t.has(Trait::Leader)) && !t.has(Trait::Unstoppable) && !t.has(Trait::Anchor) && !t.has(Trait::Wall) && t.is_army()
            })
            .max_by_key(|&j| (safety(self, j), Reverse(j)))
        else {
            return;
        };
        if safety(self, e) < 3 {
            return; // it stands among the swarm already
        }
        // the body of the swarm with the most of its own round it, close to the enemy
        let crowd = |b: &Battle, k: usize| ours.iter().filter(|&&o| o != k && b.dist(o, k) <= 2).count();
        let Some(p) = ours.iter().copied().max_by_key(|&k| (crowd(self, k), Reverse(self.nearest_enemy(k).map(|n| n.1).unwrap_or(99)), Reverse(k))) else {
            return;
        };
        let (es, ex, ey) = (self.units[e].t.size, self.units[e].x, self.units[e].y);
        let (ps, px, py) = (self.units[p].t.size, self.units[p].x, self.units[p].y);
        let eside = self.units[e].side;
        self.grid.sub(es, ex, ey);
        self.grid.sub(ps, px, py);
        let to_e = self.free_spot_near(eside, es, px, py, 3);
        if let Some((nx, ny)) = to_e {
            self.grid.add(eside, es, nx, ny);
            if let Some((qx, qy)) = self.free_spot_near(side, ps, ex, ey, 3) {
                self.grid.add(side, ps, qx, qy);
                self.units[e].x = nx;
                self.units[e].y = ny;
                self.units[p].x = qx;
                self.units[p].y = qy;
                self.units[e].stunned = true;
                self.ev(Event::Swap { a: p, b: e, ax: px, ay: py, bx: ex, by: ey });
                self.ev(Event::Stun { t: e });
                return;
            }
            self.grid.sub(es, nx, ny);
        }
        self.grid.add(eside, es, ex, ey);
        self.grid.add(side, ps, px, py);
    }

    /// Трофеи: an enemy fell near the Maniac — a part of it on the golem of his nearest to it (within 3 of him); none
    /// with room, on himself (two at most, as on a golem).
    /// Смертник blows up: 2–12 fire to everyone within a cell of it — its own too, not the walls, not its side's
    /// buildings — set alight; it is gone.
    pub(super) fn blow_up(&mut self, i: usize) {
        let side = self.units[i].side;
        self.ev(Event::Cast { u: i, kind: Cast::CoreBlast, t: i });
        let near: Vec<usize> = self
            .live
            .iter()
            .copied()
            .filter(|&v| v != i && self.units[v].present() && !self.is_wall(v) && !(self.units[v].side == side && self.units[v].t.has(Trait::Building)))
            .filter(|&v| self.dist(i, v) <= 1)
            .collect();
        for v in near {
            let raw = self.rng.damage(6, 0) + self.rng.damage(6, 0);
            self.apply(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
        }
        self.kill(i);
    }

    /// Whether a wall of `i`'s side stands beside it.
    pub(super) fn beside_wall(&self, i: usize) -> bool {
        let side = self.units[i].side;
        self.live.iter().copied().any(|k| k != i && self.units[k].side == side && self.units[k].present() && self.is_wall(k) && self.dist(i, k) <= 1)
    }

    pub(super) fn trophy(&mut self, fallen: usize) {
        let fside = self.units[fallen].side;
        let Some(m) = self.live.iter().copied().find(|&k| {
            let u = &self.units[k];
            u.side != fside && u.present() && u.t.has(Trait::Trophies) && self.dist(k, fallen) <= 3
        }) else {
            return;
        };
        let side = self.units[m].side;
        let Some(g) = self.live.iter().copied()
            .filter(|&k| {
                let u = &self.units[k];
                u.side == side && u.present() && u.t.golem && !u.t.has(Trait::Puppet) && u.trophies < if u.t.has(Trait::Hoard) { HOARD } else { 2 }
            })
            .filter(|&k| self.dist(k, m) <= 3)
            .min_by_key(|&k| (self.dist(k, fallen), k))
            .or(Some(m).filter(|&m| self.units[m].trophies < 2))
        else {
            return;
        };
        self.bolt_on(g, fallen, m);
    }

    /// Трофеи: a part torn off the fallen `fallen` bolted on `g` (by `m`, the Maniac or his scrap heap) — its wings, its
    /// venom, its blades, a golem's module, something sharp.
    pub fn bolt_on(&mut self, g: usize, fallen: usize, m: usize) {
        let f = self.units[fallen].t.clone();
        let mut got = true;
        {
            let t = &mut self.units[g].t;
            let has = |t: &Template, x: Trait| t.traits.contains(&x);
            if f.has(Trait::Leader) && t.fear().is_none() {
                t.traits.push(Trait::Fear { die: 6, radius: 2 }); // its head on a pike
            } else if f.has(Trait::Flyer) && !has(t, Trait::Flyer) && !has(t, Trait::Building) {
                t.traits.push(Trait::Flyer); // a wasp's wings: the golem flies (a building stays where it stands)
            } else if let Some(die) = f.traits.iter().find_map(|x| if let Trait::Venom { die } = x { Some(*die) } else { None }).filter(|_| !t.traits.iter().any(|x| matches!(x, Trait::Venom { .. }))) {
                t.traits.push(Trait::Venom { die });
            } else if f.has(Trait::TwinBlades) && !has(t, Trait::TwinBlades) && t.range <= 1 {
                t.traits.push(Trait::TwinBlades);
            } else if f.has(Trait::Charge) && !has(t, Trait::Charge) {
                t.traits.push(Trait::Charge);
            } else if let Some(die) = f.traits.iter().find_map(|x| if let Trait::Thorns { die } = x { Some(*die) } else { None }).filter(|_| !t.traits.iter().any(|x| matches!(x, Trait::Thorns { .. }))) {
                t.traits.push(Trait::Thorns { die });
            } else if let Some(die) = f.traits.iter().find_map(|x| if let Trait::BurstAcid { die } = x { Some(*die) } else { None }).filter(|_| !t.traits.iter().any(|x| matches!(x, Trait::BurstAcid { .. }))) {
                t.traits.push(Trait::BurstAcid { die });
            } else if f.has(Trait::Glow) && !t.has_ability(|a| matches!(a, Ability::Flash { .. })) {
                t.abilities.push(Ability::Flash { every: 3 });
            } else if f.has(Trait::Spitter) && !t.has_ability(|a| matches!(a, Ability::Spit { .. })) {
                t.abilities.push(Ability::Spit { every: 3, die: 4 });
            } else if f.has(Trait::TowerShield) && !has(t, Trait::TowerShield) {
                t.traits.push(Trait::TowerShield); // a shieldman's shield: those behind it are hidden from the shooters
            } else if f.has(Trait::Reach) && !has(t, Trait::Reach) && t.range <= 1 {
                t.traits.push(Trait::Reach); // a pike: the blow goes on into the one behind
            } else if f.has(Trait::Hunt) && !has(t, Trait::Leap) && t.speed > 0 {
                got = false; // a wolf's legs: it leaps at once (below)
            } else if let Some(a) = f.abilities.first().copied().filter(|_| f.golem && t.abilities.len() < 4) {
                t.abilities.push(a);
            } else if f.has(Trait::Leap) {
                got = false; // the legs: it leaps at once (below)
            } else {
                t.bonus += 1; // jaws, a spike, a blade: something sharp
            }
        }
        self.units[g].trophies += 1;
        if f.has(Trait::Charge) {
            self.units[g].charged = false;
        }
        self.ev(Event::Cast { u: m, kind: Cast::Trophy, t: g });
        if !got && self.units[g].t.speed > 0 {
            self.leap(g);
        }
    }

    /// Мимикрия: a machine broken below half its health or fallen — its enemy's mimics take up its weapon, in place of
    /// the one they had.
    pub(super) fn take_apart(&mut self, t: usize) {
        let u = &self.units[t];
        if !(u.t.golem || matches!(u.t.name.as_ref(), "Изобретатель" | "Маньяк" | "Зодчий" | "Отец колосса")) || u.t.has(Trait::Puppet) {
            return;
        }
        let took = match crate::data::unit_key(&u.t.name) {
            Some("mudrets" | "izobretatel") => MIMIC_SHOCK,
            Some("gorn") => MIMIC_FIRE,
            Some("strazh" | "kamenshchik" | "zodchiy") => MIMIC_SHELL,
            Some("orudie" | "otets_kolossa") => MIMIC_BLUNT,
            Some("mekhanik") => MIMIC_MEND,
            Some("manyak") => MIMIC_EDGE,
            _ => 0,
        };
        // one weapon at a time: the last machine broken (a mimic copies, it does not hoard)
        if took != 0 {
            self.mimicry[1 - u.side as usize % 2] = took;
        }
    }

    /// Стрекот: every second round an enemy with four or more chirring bodies beside it shakes with their chirr (metal
    /// rings with it) and loses its blow.
    pub(super) fn resonates(&self, i: usize) -> bool {
        if !self.round.is_multiple_of(2) || self.units[i].t.has(Trait::Wall) {
            return false;
        }
        let side = self.units[i].side;
        self.live.iter().copied().filter(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Chirr) && self.dist(i, k) <= 1).count() >= 4
    }

    /// Паутина: a web on the unit's cells and every cell round them, the enemy's too (who stands there is stuck); at the
    /// mutation's third level (Ловчая нить) a thread flies on to the nearest enemy shooter within 4 cells and holds it.
    pub(super) fn spin(&mut self, i: usize) {
        let (x, y, f, side) = (self.units[i].x, self.units[i].y, self.units[i].fp(), self.units[i].side as i8);
        for yy in (y - 1).max(0)..(y + f + 1).min(H) {
            for xx in (x - 1).max(0)..(x + f + 1).min(W) {
                self.web[Grid::idx(xx, yy)] = side;
            }
        }
        if self.units[i].t.level(Trait::Spinner) >= 3 {
            let shooter = self
                .enemies_of(i)
                .filter(|&j| self.units[j].t.range > 1 && self.dist(i, j) <= 4 && !self.on_enemy(j, &self.web))
                .min_by_key(|&j| (self.dist(i, j), j));
            if let Some(j) = shooter {
                let cells: Vec<usize> = self.cells_of(j).collect();
                for c in cells {
                    self.web[c] = side;
                }
                self.ev(Event::Glue { t: j });
            }
        }
    }

    /// Fire on a unit standing in a web: the web flares up and the fire runs along it, two cells at most, setting
    /// alight everyone on the burning threads, the spinners too.
    pub(super) fn web_fire(&mut self, t: usize) {
        let seeds: Vec<usize> = self.cells_of(t).filter(|&c| self.web[c] != -1).collect();
        if seeds.is_empty() {
            return;
        }
        let mut burnt = vec![false; self.web.len()];
        let mut queue: VecDeque<(usize, u32)> = VecDeque::new();
        for c in seeds {
            burnt[c] = true;
            self.web[c] = -1;
            queue.push_back((c, 0));
        }
        while let Some((c, depth)) = queue.pop_front() {
            if depth >= 2 {
                continue;
            }
            let (cx, cy) = ((c as i32) % W, (c as i32) / W);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= W || ny >= H {
                    continue;
                }
                let k = Grid::idx(nx, ny);
                if self.web[k] != -1 && !burnt[k] {
                    burnt[k] = true;
                    self.web[k] = -1;
                    queue.push_back((k, depth + 1));
                }
            }
        }
        for k in self.live.clone() {
            if self.units[k].present() && !self.units[k].t.armor_type.immune(Dmg::Fire) && self.cells_of(k).any(|c| burnt[c]) {
                self.units[k].burn = self.units[k].burn.max(3);
            }
        }
    }
}
