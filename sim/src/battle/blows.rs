//! Blows: whom a body strikes (in melee, from afar), the attack itself, what a blow carries on to, and its
//! numbers on the one struck (`apply`).

use super::*;

impl Battle {
    pub(super) fn adjacent_enemies(&self, i: usize) -> Vec<usize> {
        let mut v: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= 1).collect();
        v.sort_by_key(|&j| (self.units[j].hp, j));
        v
    }

    pub(super) fn melee_target(&self, i: usize) -> Option<usize> {
        let all = self.adjacent_enemies(i);
        if self.besieges(i) {
            if let Some(&j) = all.iter().find(|&&j| self.stone(j)) {
                return Some(j);
            }
        }
        // Сержант, Вожак: those of his beside him strike whom he strikes
        if let Some(f) = self.squad_head(i).and_then(|h| self.units[h].focus) {
            if all.contains(&f) && self.units[f].present() {
                return Some(f);
            }
        }
        let adj: Vec<usize> = all.iter().copied().filter(|&j| !self.is_wall(j)).collect();
        if adj.is_empty() {
            return all.first().copied(); // nothing but a wall beside: break it
        }
        let mark = self.mark[self.units[i].side as usize];
        let flyer = self.units[i].t.has(Trait::Flyer);
        let known = &self.memory[self.units[i].side as usize % 2];
        // Загон (the tribute's second level): the swarm strikes first at the enemies within two cells of its Devourer —
        // there they are his meal
        let side = self.units[i].side;
        let maw = if self.units[i].t.level(Trait::Tribute) >= 2 {
            self.live.iter().copied().find(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader))
        } else {
            None
        };
        adj.iter()
            .copied()
            .find(|&j| self.units[j].t.has(Trait::Zaslon) || (self.units[j].t.has(Trait::Bulwark) && self.units[j].curled))
            .or_else(|| adj.iter().copied().find(|&j| self.units[j].kind.is_some_and(|k| known.contains(&k))))
            .or_else(|| adj.iter().copied().find(|&j| Some(j) == mark))
            .or_else(|| maw.and_then(|d| adj.iter().copied().find(|&j| self.dist(d, j) <= 2)))
            .or_else(|| if flyer { adj.iter().copied().find(|&j| self.units[j].t.range > 1 || self.units[j].t.has(Trait::Leader)) } else { None })
            .or(adj.first().copied())
    }

    pub(super) fn ranged_target(&self, i: usize, range: u32) -> Option<usize> {
        // a midge cloud on the shooter: it sees nothing to aim at
        if self.enemies_of(i).any(|j| self.units[j].t.has(Trait::Cloud) && self.dist(i, j) <= 1) {
            return None;
        }
        let far = self.units[i].t.has(Trait::Navodka);
        let night = self.weather == Weather::Night && !self.units[i].t.has(Trait::Flare);
        // Приманка (the mirage's second level): the ghosts draw the shots first
        let decoy = self.side_level_any(1 - self.units[i].side % 2, Trait::Mirage) >= 2;
        // Подзорная труба: the enemy's shooters and casters first
        let spy = self.units[i].t.has(Trait::Spyglass);
        // the defense: the waves' shooters aim at the towers first — the buildings that shoot back
        let towers = self.endless && self.units[i].side == 1;
        let tower = |j: usize| self.units[j].t.has(Trait::Building) && self.units[j].t.range > 1 && !self.units[j].t.has(Trait::NoAttack);
        self.enemies_of(i)
            .filter(|&j| !self.is_wall(j))
            .map(|j| (j, self.dist(i, j)))
            .filter(|&(j, d)| d <= range as i32 && (!night || d <= NIGHT_SIGHT || self.lit(j)) && !self.covered(i, j))
            // at night what burns or glows draws every eye
            .min_by_key(|&(j, d)| (!(decoy && self.units[j].t.has(Trait::Ghost)), !(spy && self.shooter(j)), !(towers && tower(j)), !self.units[j].t.has(Trait::Glow), night && !self.lit(j), if far { -d } else { d }, self.units[j].hp, j))
            .map(|(j, _)| j)
    }

    pub(super) fn normal_attack(&mut self, i: usize, hits: &mut Vec<Hit>) {
        let (die, bonus, dmg, range) = {
            let t = &self.units[i].t;
            (t.die, t.bonus, t.dmg, t.range + u32::from(t.range > 1 && self.units[i].aura & AURA_REACH != 0))
        };
        let dmg = self.mimic_dmg(i, dmg);
        // Гаснет: with the firebox out a fire blow is only a blow
        let dmg = if dmg == Dmg::Fire && self.units[i].doused_until >= self.round { Dmg::Blunt } else { dmg };
        let probivnoy = self.units[i].t.has(Trait::Probivnoy);
        if self.units[i].t.has(Trait::Caster) {
            // a spell: no secondary weapon; in melee it goes off one time in four; full power at any range
            if !self.adjacent_enemies(i).is_empty() && self.rng.die(4) != 1 {
                return;
            }
            let Some(j) = self.ranged_target(i, range) else { return };
            let raw = self.roll(i, die, bonus);
            hits.push(Hit { attacker: i, target: j, raw, dmg, ..Default::default() });
            // lightning leaps on to two more enemies beside the target, at half its power (CONCEPT.md, «Молния»);
            // Цепная молния: on as a chain — from the one struck to the nearest within 2 cells of it, and on
            if dmg == Dmg::Shock {
                let chain = self.units[i].t.abilities.iter().find_map(|a| if let Ability::Lightning { n } = *a { Some(n) } else { None });
                if let Some(n) = chain {
                    let mut struck = vec![j];
                    for _ in 0..n {
                        let last = *struck.last().unwrap();
                        let next = self
                            .enemies_of(i)
                            .filter(|&v| !struck.contains(&v) && !self.is_wall(v) && self.dist(v, last) <= 2)
                            .min_by_key(|&v| (self.dist(v, last), v));
                        let Some(v) = next else { break };
                        self.ev(Event::Arc { a: last, b: v });
                        hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, ..Default::default() });
                        struck.push(v);
                    }
                } else {
                    for v in self.beside(i, j, 2) {
                        hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, ..Default::default() });
                    }
                }
            }
            return;
        }
        if range > 1 {
            let adj = self.adjacent_enemies(i);
            if !adj.is_empty() {
                if self.units[i].t.has_ability(|a| *a == Ability::PointBlank) {
                    self.ev(Event::Cast { u: i, kind: Cast::PointBlank, t: adj[0] });
                    for &j in adj.iter().take(3) {
                        let raw = self.rng.damage(die, bonus);
                        hits.push(Hit { attacker: i, target: j, raw, dmg, probivnoy, melee: true, ..Default::default() });
                    }
                } else {
                    // secondary weapon: half power, blunt
                    let raw = (self.rng.damage(die, bonus) + 1) / 2;
                    hits.push(Hit { attacker: i, target: adj[0], raw, dmg: Dmg::Blunt, probivnoy, melee: true, ..Default::default() });
                }
                return;
            }
            if self.units[i].t.has(Trait::Spitter) {
                return; // between its spits the spider does not shoot
            }
            if self.units[i].t.has(Trait::Reload) && self.round.is_multiple_of(2) {
                return; // Перезарядка: it winds its crossbow
            }
            let Some(j) = self.ranged_target(i, range) else { return };
            // Дымовая труба: a shot into the smoke or out of it is lost one time in two
            if self.smoke_miss(i, j) || self.dome_block(i, j) {
                return;
            }
            let mut raw = self.roll(i, die, bonus + self.units[i].zeal);
            let far_half = self.dist(i, j) > (range as i32 + 1) / 2;
            // Подзорная труба: a shot at the enemy's shooters counts; awoken, the far half no longer halves it
            if self.units[i].t.has(Trait::Spyglass) && self.shooter(j) {
                self.note(self.units[i].side, Artifact::Truba, 1);
            }
            if far_half && !self.units[i].t.has(Trait::Navodka) && !self.units[i].t.has(Trait::Awake { a: Artifact::Truba }) {
                raw = (raw + 1) / 2;
            }
            let (venom, infect) = self.blow_effects(i);
            let ignite = self.units[i].t.has(Trait::Flare) || self.fire_core(i) || self.units[i].t.has(Trait::Bounce);
            let stun = self.volt_stun(i, j);
            // Многоствольник: the barrels spin up round after round of fire — one, two, three shots; every round without
            // fire they run down a barrel
            let barrels = if self.units[i].t.has(Trait::Gatling) {
                let round = self.round;
                let u = &mut self.units[i];
                let idle = round.saturating_sub(u.spun + 1).min(3) as u8;
                u.spin = (u.spin.saturating_sub(idle) + 1).clamp(1, 3);
                u.spun = round;
                u.spin
            } else {
                1
            };
            let breaker = self.units[i].t.has(Trait::Breaker);
            hits.push(Hit { attacker: i, target: j, raw, dmg, probivnoy, venom, infect, ignite, breaker, stun, ..Default::default() });
            self.carry_on(i, j, raw, dmg, false, hits);
            for _ in 1..barrels {
                let mut r = self.roll(i, die, bonus + self.units[i].zeal);
                if far_half && !self.units[i].t.has(Trait::Navodka) && !self.units[i].t.has(Trait::Awake { a: Artifact::Truba }) {
                    r = (r + 1) / 2;
                }
                hits.push(Hit { attacker: i, target: j, raw: r, dmg, probivnoy, venom, infect, ignite, ..Default::default() });
            }
            // Длинный ствол: the shot goes on into the enemy right behind the target
            if self.units[i].t.has(Trait::Pierce) {
                let dj = self.dist(i, j);
                if let Some(v) =
                    self.enemies_of(i).filter(|&v| v != j && self.dist(v, j) <= 1 && self.dist(i, v) > dj).min_by_key(|&v| (self.dist(i, v), v))
                {
                    hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, probivnoy, ignite, ..Default::default() });
                }
            }
            // Калёное ядро: the ball rolls on past the one it hit, a burning trail behind it
            if self.units[i].t.has(Trait::Hotshot) {
                self.hot_roll(i, j, raw, hits);
            }
            // Скачущее ядро: the ball bounces on from enemy to enemy
            if self.units[i].t.has(Trait::Bounce) {
                self.bounce(i, j, raw, hits);
            }
            // Грозовое ядро: the shot's lightning leaps to two beside the target
            self.volt_leap(i, j, raw, hits);
            // Дальний плевок: the acid splashes the target's neighbours
            if self.units[i].t.has(Trait::Splash) {
                for v in self.beside(i, j, 8) {
                    hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, ..Default::default() });
                }
            }
            // Кирпичи навесом: the throw lands on the whole cell, the small ones there stunned one time in two
            if self.units[i].t.has(Trait::Lob) {
                let (cx, cy) = (self.units[j].x, self.units[j].y);
                let cell: Vec<usize> =
                    self.enemies_of(i).filter(|&v| v != j && self.units[v].fp() == 1 && (self.units[v].x, self.units[v].y) == (cx, cy)).collect();
                for v in cell {
                    let stun = self.units[v].t.size <= 2 && self.rng.die(2) == 1;
                    hits.push(Hit { attacker: i, target: v, raw, dmg, stun, ..Default::default() });
                }
            }
            // a heavy shot (blunt, from one bigger by 2+) lands on the whole cell of small ones, as a trampling does
            if dmg == Dmg::Blunt && self.units[i].t.size >= self.units[j].t.size + 2 && self.units[j].fp() == 1 {
                let (cx, cy) = (self.units[j].x, self.units[j].y);
                let more: Vec<usize> = self
                    .enemies_of(i)
                    .filter(|&v| v != j && self.units[v].fp() == 1 && self.units[v].x == cx && self.units[v].y == cy && !self.units[v].t.has(Trait::Flyer))
                    .collect();
                for v in more {
                    hits.push(Hit { attacker: i, target: v, raw, dmg, probivnoy, ..Default::default() });
                }
            }
            return;
        }
        let Some(j) = self.melee_target(i) else { return };
        if self.units[i].t.has(Trait::Sergeant) || self.units[i].t.has(Trait::Alpha) {
            self.units[i].focus = Some(j);
        }
        // Свора: the Devourer's prey is his whole swarm's
        if self.units[i].t.has(Trait::Grows) && self.units[i].t.has(Trait::Leader) && self.side_level(self.units[i].side, Trait::Pack) > 0 {
            self.mark[self.units[i].side as usize] = Some(j);
        }
        // Цепная пила: it bites from the first blow, at the same one again deeper; a new one, and it starts again
        if self.units[i].t.has(Trait::Saw) {
            let u = &mut self.units[i];
            if u.bite_on == Some(j) {
                u.bite = (u.bite + SAW_BITE).min(SAW_DEEP);
            } else {
                u.bite_on = Some(j);
                u.bite = SAW_BITE;
            }
        }
        self.melee_blow(i, j, hits);
        // Коса-маятник: the swing goes on in an arc — through the enemies beside it nearest its target, two at most, each
        // a point weaker (round the whole body it cut a ring of wolves at a blow on the Colossus's size)
        if self.units[i].t.has(Trait::Sweep) {
            let mut rest: Vec<usize> = self.adjacent_enemies(i).into_iter().filter(|&w| w != j && !self.is_wall(w)).collect();
            rest.sort_by_key(|&w| (self.dist(w, j), w));
            rest.truncate(SWEEP_ARC);
            for (k, w) in rest.into_iter().enumerate() {
                self.melee_blow_less(i, w, hits, k as i32 + 1);
            }
        }
        // Пила-вихрь: the saw goes round — every enemy beside him
        if self.units[i].t.has(Trait::Whirl) {
            for w in self.adjacent_enemies(i).into_iter().filter(|&w| w != j) {
                self.melee_blow(i, w, hits);
            }
        }
        if self.units[i].t.has(Trait::TwinBlades) {
            let j2 = self.adjacent_enemies(i).into_iter().find(|&x| x != j).unwrap_or(j);
            self.melee_blow(i, j2, hits);
        }
        if self.units[i].t.has_ability(|a| *a == Ability::Flail) {
            if let Some(&j2) = self.adjacent_enemies(i).iter().find(|&&x| x != j) {
                self.melee_blow(i, j2, hits);
            }
        }
    }

    /// Up to `n` enemies of `i` standing right beside `j` (not `j`): where a leaping bolt goes on to.
    /// Матёрый (a wave's body a rank up, once for each rank): what its blow did not need to fell the one struck goes on
    /// into the enemies beside that one — one at the first rank, three at the second, seven at the third and on: as many
    /// bodies as it stands for, each soaking its share. A rank halves a wave's bodies and doubles each: without it a
    /// ranked wave's might was lost on a swarm's small bodies (a rank-6 bite of 250 felled one body of 6 health). The
    /// soak is reckoned by health and armor before the round's blows land, as the Piledriver's.
    pub(super) fn carry_on(&self, i: usize, first: usize, raw: i32, dmg: Dmg, melee: bool, hits: &mut Vec<Hit>) {
        let lv = self.units[i].t.level(Trait::Seasoned).min(SEASONED_MOST);
        let n = (1usize << lv) - 1;
        if n == 0 || self.units[first].side == self.units[i].side {
            return;
        }
        let soak = |t: usize| {
            let at = self.units[t].t.armor_type;
            let soak = self.units[t].hp.max(0) + self.units[t].armor.max(0);
            if at.resists(dmg) {
                soak * 2
            } else if at.weak_to(dmg) {
                (soak + 1) / 2
            } else {
                soak
            }
        };
        let mut left = raw - soak(first);
        if left <= 0 {
            return;
        }
        for v in self.beside(i, first, n) {
            if self.is_wall(v) || self.stone(v) {
                continue;
            }
            hits.push(Hit { attacker: i, target: v, raw: left, dmg, melee, ..Default::default() });
            left -= soak(v);
            if left <= 0 {
                break;
            }
        }
    }

    pub(super) fn beside(&self, i: usize, j: usize, n: usize) -> Vec<usize> {
        let (jx, jy, jf) = (self.units[j].x, self.units[j].y, self.units[j].fp());
        self.enemies_of(i)
            .filter(|&v| v != j && rect_dist(jx, jy, jf, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
            .take(n)
            .collect()
    }

    /// A melee blow; trampling (size bigger by 2+) hits everyone in the target's cell.
    pub(super) fn melee_blow(&mut self, i: usize, j: usize, hits: &mut Vec<Hit>) {
        self.melee_blow_less(i, j, hits, 0);
    }

    /// The same, `less` weaker (a sweep's later ones).
    pub(super) fn melee_blow_less(&mut self, i: usize, j: usize, hits: &mut Vec<Hit>, less: i32) {
        let (die, bonus, dmg, size) = {
            let t = &self.units[i].t;
            (t.die, t.bonus, t.dmg, t.size)
        };
        let dmg = self.mimic_dmg(i, dmg);
        let mimic = if self.units[i].t.has(Trait::Mimic) { self.mimicry[self.units[i].side as usize % 2] } else { 0 };
        // Метка under the Hive Mind: the swarm strikes the marked one where its armor parts — the armor holds nothing
        let gaps = Some(j) == self.mark[self.units[i].side as usize] && self.hive(self.units[i].side);
        let probivnoy = self.units[i].t.has(Trait::Probivnoy);
        let tj = &self.units[j];
        // the Devourer at its third stage, the Colossus's size: the blow tramples every enemy of size 5 or less beside it
        let colossal = (self.units[i].t.has(Trait::ThirdStage) || (self.units[i].t.has(Trait::Grows) && self.side_level(self.units[i].side, Trait::ThirdStage) > 0)) && self.units[i].growth >= 3;
        // a flyer is not trampled: it is over the blow, not under the foot
        let victims: Vec<usize> = if colossal {
            let mut v = vec![j];
            v.extend(self.adjacent_enemies(i).into_iter().filter(|&k| k != j && self.units[k].t.size <= 5));
            if v.len() > 1 {
                self.ev(Event::Cast { u: i, kind: Cast::Trample, t: i });
            }
            v
        } else if size >= tj.t.size + 2 && tj.fp() == 1 {
            let (cx, cy) = (tj.x, tj.y);
            self.enemies_of(i)
                .filter(|&v| v == j || (self.units[v].fp() == 1 && self.units[v].x == cx && self.units[v].y == cy && !self.units[v].t.has(Trait::Flyer)))
                .collect()
        } else {
            vec![j]
        };
        let mut extra = -less;
        // Цепная пила: as deep as it has bitten into this one
        if self.units[i].t.has(Trait::Saw) && self.units[i].bite_on == Some(j) {
            extra += self.units[i].bite;
        }
        if self.units[i].t.has(Trait::Stroy) && self.allies_adjacent(i) >= 3 {
            extra += 1;
        }
        // Свора: the Devourer's prey, +1 (the Hive Mind's mark parts the armor instead — above)
        if Some(j) == self.mark[self.units[i].side as usize] && !gaps {
            extra += 1;
        }
        extra += 2 * self.units[i].growth as i32;
        // Охота стаей: every other wolf beside the prey, +1
        if self.units[i].t.has(Trait::Hunt) {
            let side = self.units[i].side;
            let pack = self.live.iter().copied()
                .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Hunt) && self.dist(k, j) <= 1)
                .count();
            extra += pack.min(3) as i32;
        }
        let (me, prey) = (&self.units[i], &self.units[j]);
        // Против великанов: the pike at a big one +2; Рыцарский вызов: the Master at a leader or a boss +2;
        // Жажда крови: the ghoul at one below half its health +2; Ярость: a beast below half its own health +2
        if me.t.has(Trait::GiantBane) && prey.t.size >= 5 {
            extra += 2;
        }
        if me.t.has(Trait::Duel) && (prey.t.has(Trait::Leader) || prey.t.has(Trait::Boss)) {
            extra += 2;
        }
        if me.t.has(Trait::Bloodlust) && prey.hp * 2 < prey.t.hp {
            extra += 2;
        }
        if me.t.has(Trait::Rage) && me.hp * 2 < me.t.hp {
            extra += 2;
        }
        extra += me.zeal;
        // the Maniac's edge +2; a Forge's fire: it sets alight and +1
        if mimic & MIMIC_EDGE != 0 {
            extra += 2;
        }
        if mimic & MIMIC_FIRE != 0 {
            extra += 1;
        }
        let charge = self.units[i].t.has(Trait::Charge) && !self.units[i].charged;
        self.units[i].charged = true;
        let me = self.units[i].side;
        if charge {
            self.note(me, Artifact::Sapogi, victims.len() as u32);
        }
        // Загонная охота (the boots and the trap): a blow from the run-up holds the struck one where it stands a round
        let drive = charge && self.bond(me, Pair::Okhota);
        let (venom, infect) = self.blow_effects(i);
        for v in victims {
            let mut raw = self.roll(i, die, bonus + extra);
            if charge {
                raw = raw * 3 / 2;
            }
            if drive && !self.units[v].t.has(Trait::Unstoppable) {
                self.units[v].stuck_until = self.units[v].stuck_until.max(self.round + 1);
            }
            // a blow at one caught in its web: half as hard again
            if self.on_enemy(v, &self.web) && self.units[v].side != self.units[i].side {
                raw = raw * 3 / 2;
            }
            let torch = self.units[i].t.has(Trait::Torch) && self.units[i].doused_until < self.round;
            let ignite = mimic & MIMIC_FIRE != 0 || self.units[i].t.has(Trait::Blazing) || torch || self.fire_core(i);
            let knock = charge || self.has_set(self.units[i].side, Element::Impact);
            let stun = self.volt_stun(i, v);
            hits.push(Hit { attacker: i, target: v, raw, dmg, probivnoy, gaps: gaps && v == j, melee: true, knock, venom, infect, ignite, stun, ..Default::default() });
            self.carry_on(i, v, raw, dmg, true, hits);
            self.volt_leap(i, v, raw, hits);
            // Длинные лапы: the sting goes on into the one right behind
            if self.units[i].t.has(Trait::Reach) {
                let dv = self.dist(i, v);
                if let Some(w) =
                    self.enemies_of(i).filter(|&w| w != v && self.dist(w, v) <= 1 && self.dist(i, w) > dv).min_by_key(|&w| (self.dist(i, w), w))
                {
                    hits.push(Hit { attacker: i, target: w, raw, dmg, venom, melee: true, ..Default::default() });
                }
            }
            // Брызги (Кислотные жвалы, the second level; a spitter's far spit in the shot above): the bite splashes one
            // enemy beside the target, half
            if self.units[i].t.has(Trait::Splash) {
                for w in self.beside(i, v, 1) {
                    hits.push(Hit { attacker: i, target: w, raw: (raw + 1) / 2, dmg, melee: true, ..Default::default() });
                }
            }
            // Цепной шокер: the blow leaps to two beside the target
            if self.units[i].t.has(Trait::Chain) {
                for w in self.beside(i, v, 2) {
                    hits.push(Hit { attacker: i, target: w, raw: (raw + 1) / 2, dmg: Dmg::Shock, ..Default::default() });
                }
            }
        }
        // Искрящий молот: a spark off the blow — an enemy beside the target catches fire
        if self.units[i].t.has(Trait::Sparks) {
            if let Some(w) = self.beside(i, j, 1).first().copied() {
                if !self.units[w].t.armor_type.immune(Dmg::Fire) {
                    self.units[w].burn = self.units[w].burn.max(2);
                    self.ev(Event::Cast { u: i, kind: Cast::Kindle, t: w });
                    if self.on_ground(w, OIL) {
                        self.ignite(w);
                    }
                }
            }
        }
        // Кочерга: the blow throws the enemy into the fire
        if self.units[i].t.has(Trait::Poker) && self.units[j].present() {
            self.poke(i, j);
        }
    }

    pub(super) fn blow_effects(&self, i: usize) -> (u32, bool) {
        let t = &self.units[i].t;
        let venom = t.traits.iter().find_map(|x| if let Trait::Venom { die } = x { Some(*die) } else { None }).unwrap_or(0);
        // Заразный укус (the carriers' second level): their bite infects too; Чумной костяк (the risen's graft): a body
        // risen again
        (venom, t.has(Trait::Infects) || t.level(Trait::Carriers) >= 2 || (t.has(Trait::Husk) && t.has(Trait::PlagueMarrow)))
    }

    pub(super) fn repair(&mut self, i: usize, amount: i32) -> bool {
        let side = self.units[i].side;
        let best = self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
            .filter(|&k| self.dist(i, k) <= 1 && self.units[k].hp < self.units[k].t.hp && self.mendable(k))
            .max_by_key(|&k| (self.units[k].t.hp - self.units[k].hp, Reverse(k)));
        let Some(k) = best else { return false };
        let heal = amount.min(self.units[k].t.hp - self.units[k].hp);
        self.units[k].hp += heal;
        self.ev(Event::Heal { u: i, t: k, amount: heal });
        true
    }

    /// Damage after vulnerability, stun, armor, resistance and elemental resistance.
    pub fn calc(&self, target: usize, raw: i32, dmg: Dmg, probivnoy: bool) -> i32 {
        self.calc_bare(target, raw, dmg, probivnoy, false)
    }

    /// The same; `bare` — struck where its armor parts (the Hive Mind's mark): the armor holds nothing.
    pub(super) fn calc_bare(&self, target: usize, raw: i32, dmg: Dmg, probivnoy: bool, bare: bool) -> i32 {
        if bare {
            return crate::model::mitigate(raw, dmg, &self.units[target].t, 0, self.units[target].stunned, false);
        }
        let t = &self.units[target];
        // a mimic that broke a Guard: its shell two points harder
        let shell = 2 * (t.t.has(Trait::Mimic) && self.mimicry[t.side as usize % 2] & MIMIC_SHELL != 0) as i32;
        // Стена щитов: +1 for every shieldman of its own beside it, up to +2
        let wall = if t.t.has(Trait::ShieldWall) {
            self.live.iter().copied()
                .filter(|&k| k != target && self.units[k].side == t.side && self.units[k].present() && self.units[k].t.has(Trait::ShieldWall) && self.dist(k, target) <= 1)
                .count()
                .min(2) as i32
        } else {
            0
        };
        // Обложен: every enemy close to it beyond the first `BESET_FREE` takes a point off (to no armor at most)
        let beset = if t.t.has(Trait::Oblozhen) {
            let near = self.live.iter().copied().filter(|&k| self.units[k].side != t.side && self.units[k].present() && self.dist(k, target) <= 1).count();
            near.saturating_sub(BESET_FREE) as i32
        } else {
            0
        };
        crate::model::mitigate(raw, dmg, &t.t, (t.armor + shell + wall - beset).max(0), t.stunned, probivnoy)
    }

    pub(super) fn apply(&mut self, h: Hit) {
        let mut h = h;
        let mut t = h.target;
        if !self.units[t].present() {
            return; // already dead: the blow is wasted
        }
        // the defense's buildings: the forge's heat sets the blow's target burning; steam or cover halves a shot
        // Раскалённые клинки: this round every blow of the golem sets alight
        if self.units[h.attacker].aura & AURA_FIRE != 0 || self.units[h.attacker].blazing == self.round {
            h.ignite = true;
        }
        if !h.melee && (self.units[t].aura & AURA_COVER != 0 || self.behind_wall(t) || self.loophole(t)) {
            h.raw = (h.raw + 1) / 2;
        }
        if self.units[t].t.has(Trait::Ghost) {
            // a ghost of the mirage: the blow goes through it, and it melts away — Лопающийся мираж (the mirage's graft):
            // it bursts in the face of the one that struck it beside it, stunned
            self.ev(Event::Hit { a: h.attacker, t, dmg: 0 });
            let a = h.attacker;
            if self.units[t].t.has(Trait::Pop) && a < self.units.len() && self.units[a].side != self.units[t].side && self.dist(a, t) <= 1 && !self.is_wall(a) {
                self.stun(a);
            }
            self.kill(t);
            return;
        }
        if self.units[t].t.golem {
            let side = self.units[t].side;
            let guard = self.live.iter().copied().find(|&k| {
                k != t
                    && self.units[k].side == side
                    && self.units[k].present()
                    && !self.units[k].intercept_used
                    && self.units[k].t.has_ability(|a| *a == Ability::Intercept)
                    && self.dist(k, t) <= 1
            });
            if let Some(k) = guard {
                self.units[k].intercept_used = true;
                t = k;
            }
        }
        // Преторианка: beside her side's leader, she takes the blow meant for him (once a round)
        if self.units[t].t.has(Trait::Leader) {
            let side = self.units[t].side;
            let guard = self.live.iter().copied().find(|&k| {
                k != t && self.units[k].side == side && self.units[k].present() && !self.units[k].intercept_used && self.units[k].t.has(Trait::Praetorian) && self.dist(k, t) <= 1
            });
            if let Some(k) = guard {
                self.units[k].intercept_used = true;
                t = k;
            }
        }
        // Живой щит: a body of the Mother's beside her takes the blow meant for her
        let guarded = self.units[t].t.has(Trait::Grows) && self.units[t].t.has(Trait::Leader) && self.side_level(self.units[t].side, Trait::Bodyguard) > 0;
        if self.units[t].t.has(Trait::Escort) || guarded {
            let side = self.units[t].side;
            if let Some(k) = self.live.iter().copied()
                .filter(|&k| {
                    k != t
                        && self.units[k].side == side
                        && self.units[k].present()
                        && self.units[k].t.is_army()
                        && !self.units[k].t.has(Trait::Leader)
                })
                .filter(|&k| self.dist(k, t) <= 1)
                .min_by_key(|&k| (self.units[k].t.size, k))
            {
                t = k;
            }
        }
        // Костяной щит: a dead one of the Necromancer's beside him takes the blow meant for him (raised ones too)
        if self.units[t].t.has(Trait::BoneShield) {
            let side = self.units[t].side;
            if let Some(k) = self.live.iter().copied()
                .filter(|&k| k != t && self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Undead) && !self.units[k].t.has(Trait::Leader))
                .filter(|&k| self.dist(k, t) <= 1)
                .min_by_key(|&k| (self.units[k].t.size, k))
            {
                t = k;
            }
        }
        // Отражатель: an enemy's first blow at it in the battle comes back at the one who struck, of the same kind
        let a0 = h.attacker;
        if self.units[t].t.has(Trait::Reflector)
            && !self.units[t].reflected
            && h.raw > 0
            && a0 != t
            && self.units[a0].present()
            && self.units[a0].side != self.units[t].side
            && !self.is_wall(a0)
        {
            self.units[t].reflected = true;
            self.ev(Event::Cast { u: t, kind: Cast::Reflect, t: a0 });
            self.apply(Hit { attacker: t, target: a0, raw: h.raw, dmg: h.dmg, melee: h.melee, ..Default::default() });
            return;
        }
        // (Перегрузка; Наследник, his leader fallen)
        let mut raw = if self.units[h.attacker].overloaded == self.round || self.orphaned(h.attacker) { h.raw * 2 } else { h.raw };
        // Отбойник: the blow knocks the struck one back — with no room behind it (a wall, the field's edge, a body) it is
        // crushed against it instead, the blow double
        if h.breaker && self.units[t].side != self.units[a0].side && !self.rooted(t) && !self.is_wall(t) && !self.units[t].t.has(Trait::Building) {
            if self.pinned(t, a0) {
                raw *= 2;
                self.ev(Event::Cast { u: a0, kind: Cast::Breaker, t });
            } else {
                h.knock = true;
            }
        }
        if h.melee && self.besieges(h.attacker) && self.stone(t) {
            raw *= 2;
        }
        // what a blow of steel, a point or a stone does to the dead: Бесплотная — half; Пустые рёбра — a shot half;
        // Павеза — a shot at a crossbowman winding its crossbow half
        let physical = matches!(h.dmg, Dmg::Slash | Dmg::Pierce | Dmg::Blunt);
        let tt = &self.units[t].t;
        if physical && (tt.has(Trait::Incorporeal) || (!h.melee && tt.has(Trait::Hollow))) {
            raw -= raw / 2;
        }
        if !h.melee && tt.has(Trait::Pavise) && tt.has(Trait::Reload) && self.round.is_multiple_of(2) {
            raw -= raw / 2;
        }
        // Гранёные кости: the die's highest face strikes double, and stuns (awoken, the face below it too); Шальная
        // искра: its highest face counts — awoken, it sets the struck one alight
        let mut stun = h.stun;
        let mut ignite = h.ignite;
        let a_side = self.units[h.attacker].side;
        let foe0 = self.units[t].side != a_side;
        let (loaded, spark, top, dice_top) = {
            let att = &self.units[h.attacker].t;
            let top = att.die as i32 + att.bonus;
            (att.has(Trait::LoadedDice), att.has(Trait::Spark), top, top - i32::from(att.die > 1 && att.has(Trait::Awake { a: Artifact::Grani })))
        };
        if loaded && h.raw >= dice_top && h.raw > 0 {
            raw *= 2;
            stun = true;
            if foe0 {
                self.note(a_side, Artifact::Grani, 1);
            }
        }
        if spark && foe0 && h.raw >= top && h.raw > 0 {
            self.note(a_side, Artifact::Iskra, 1);
            if self.units[h.attacker].t.has(Trait::Awake { a: Artifact::Iskra }) {
                ignite = true;
            }
        }
        // Зеркало одиночества: one with none of its own beside it strikes double
        if foe0 && self.units[h.attacker].t.has(Trait::Lone) && self.units[h.attacker].present() && self.allies_adjacent(h.attacker) == 0 {
            raw *= 2;
            self.note(a_side, Artifact::Zerkalo, 1);
        }
        // Цепь каторжника, awoken: a blow at a chained one is half as hard again
        if foe0 && self.units[t].shackled >= self.round && self.units[h.attacker].t.has(Trait::Awake { a: Artifact::Tsep }) {
            raw = raw * 3 / 2;
        }
        // Кадило: the smoke over the army — the enemy's shots and spells at it half as hard (the first rounds; awoken,
        // the whole battle)
        let t_side = self.units[t].side;
        if foe0 && !h.melee && self.carries(t_side, Artifact::Kadilo) && (self.round <= self.began + SMOKE || self.awake(t_side, Artifact::Kadilo)) {
            raw -= raw / 2;
            self.note(t_side, Artifact::Kadilo, 1);
        }
        // standing in the enemy's honey: the blow sticks and lands weaker
        if self.on_enemy(h.attacker, &self.honey) {
            raw -= raw / 2;
        }
        // Дрожь (the chirr's second level): one the chirr shakes this round takes blows half as hard again
        let foe = self.units[t].side != self.units[h.attacker].side;
        if foe && self.units[t].shaken == self.round && self.side_level_any(self.units[h.attacker].side, Trait::Chirr) >= 2 {
            raw = raw * 3 / 2;
        }
        // Хрупкость (the rust's second level): an infected enemy whose armor has rusted away takes blows half as hard again
        if foe && self.units[t].armor == 0 && self.units[t].infected == Some(self.units[h.attacker].side) && self.side_level_any(self.units[h.attacker].side, Trait::Rust) >= 2 {
            raw = raw * 3 / 2;
        }
        // a midge cloud stings past any armor and anything it is made of
        let mut d = if self.units[h.attacker].t.has(Trait::Cloud) && !self.units[t].t.armor_type.immune(h.dmg) {
            raw
        } else {
            self.calc_bare(t, raw, h.dmg, h.probivnoy, h.gaps && t == h.target)
        };
        if d > 0 && self.units[t].plates > 0 {
            self.units[t].plates -= 1;
            d = 0;
            self.ev(Event::Absorbed { t });
        }
        // Сцепка (the shell set): a body standing with its own in one cell shares the blow with them
        if d > 1 && self.has_set(self.units[t].side, Element::Shell) && self.units[t].fp() == 1 {
            let (side, x, y) = (self.units[t].side, self.units[t].x, self.units[t].y);
            let pack: Vec<usize> = self.live.iter().copied()
                .filter(|&k| {
                    k != t
                        && self.units[k].side == side
                        && self.units[k].present()
                        && self.units[k].fp() == 1
                        && (self.units[k].x, self.units[k].y) == (x, y)
                })
                .collect();
            if !pack.is_empty() {
                // the others each take an even share; the one struck, what is left of it
                let share = d / (pack.len() as i32 + 1);
                if share > 0 {
                    for &k in &pack {
                        self.units[k].hp -= share;
                        self.ev(Event::Hit { a: h.attacker, t: k, dmg: share });
                        if self.units[k].hp <= 0 {
                            self.kill(k);
                        }
                    }
                    d -= share * pack.len() as i32;
                }
            }
        }
        if h.dmg == Dmg::Acid {
            self.corrode(t);
            self.short_circuit(t);
        }
        if h.dmg == Dmg::Cold {
            self.douse(t);
        }
        if ignite && !self.units[t].t.armor_type.immune(Dmg::Fire) {
            self.units[t].burn = 3;
            if h.ignite && foe0 && !h.melee && self.units[h.attacker].t.has(Trait::Flare) {
                self.note(a_side, Artifact::Fonar, 1);
            }
        }
        if h.dmg == Dmg::Fire || ignite {
            self.web_fire(t);
        }
        self.units[t].hp -= d;
        self.units[t].last_dmg = Some(h.dmg);
        self.ev(Event::Hit { a: h.attacker, t, dmg: d });
        if let Some(x) = self.dealt.get_mut(h.attacker) {
            *x += d.max(0);
        }
        // Зеркало одиночества, awoken: a blow at a lone one strikes its striker back with half of it
        let back = d / 2;
        if back > 0 && foe0 && h.melee && self.units[t].t.has(Trait::Awake { a: Artifact::Zerkalo }) && self.allies_adjacent(t) == 0 && self.units[h.attacker].present() {
            let a = h.attacker;
            self.units[a].hp -= back;
            self.ev(Event::Hit { a: t, t: a, dmg: back });
            if self.units[a].hp <= 0 {
                self.kill(a);
            }
        }
        // the field's reactions (CONCEPT.md, «Поле живёт»): fire on oil — a blaze; on slime — it dries to a crust; on
        // honey — caramel that holds fast. Lightning into slime runs through all of it. Acid into oil — a foam that eats
        // the armor of all who stand in it; into slime — a poisonous reek over it
        if h.dmg == Dmg::Fire || ignite {
            if self.on_ground(t, OIL) {
                self.ignite(t);
            }
            let wet: Vec<usize> = self.cells_of(t).filter(|&c| self.ground[c] == GOO).collect();
            for c in wet {
                self.ground[c] = CRUST;
            }
            if self.cells_of(t).any(|c| self.honey[c] != -1) && !self.units[t].t.has(Trait::Unstoppable) {
                self.units[t].glued_until = self.units[t].glued_until.max(self.round + 1);
            }
        }
        if h.dmg == Dmg::Shock && d > 0 {
            self.surge(t, raw, h.attacker);
        }
        if h.dmg == Dmg::Acid {
            if self.on_ground(t, OIL) {
                for v in self.spread(t, OIL, 2) {
                    self.corrode(v);
                }
            }
            // the reek over slime chokes the striker's enemies: the slime is the swarm's dead, its bodies live in it
            // (the Devourer's acid jaws poisoned his own swarm standing round the bitten one — a fifth of its dead)
            if self.on_ground(t, GOO) {
                let by = self.units[h.attacker].side;
                for v in self.spread(t, GOO, 2) {
                    if self.units[v].side != by && !self.units[v].t.has(Trait::PoisonImmune) {
                        self.units[v].poison += self.rng.die(4) as i32;
                    }
                }
            }
        }
        let foe_hit = d > 0 && self.units[t].side != self.units[h.attacker].side;
        // Вытягивание жизни: the wight mends a quarter of what its blow took
        if foe_hit && self.units[h.attacker].t.has(Trait::Drain) && self.mendable(h.attacker) {
            let a = h.attacker;
            let amount = (d / 4).min(self.units[a].t.hp - self.units[a].hp);
            if amount > 0 && self.units[a].hp > 0 {
                self.units[a].hp += amount;
                self.ev(Event::Heal { u: a, t: a, amount });
            }
        }
        // Подрезать жилы: the bitten one cannot walk next round
        if foe_hit && self.units[h.attacker].t.has(Trait::Hamstring) && !self.units[t].t.has(Trait::Unstoppable) && !self.units[t].t.has(Trait::Flyer) {
            self.units[t].glued_until = self.units[t].glued_until.max(self.round + 1);
        }
        // Выклевать глаза: one time in three the pecked one sees nothing next round
        if foe_hit && self.units[h.attacker].t.has(Trait::Peck) && self.rng.die(3) == 1 {
            self.units[t].blind_until = self.units[t].blind_until.max(self.round + 1);
        }
        // Паралич: the ghoul's bite numbs a small one, one time in two
        if d > 0 && self.units[h.attacker].t.has(Trait::Paralyze) && self.units[t].t.size <= 2 && self.rng.die(2) == 1 {
            stun = true;
        }
        if stun && d > 0 && self.units[t].hp > 0 && !self.units[t].t.has(Trait::Unstoppable) {
            self.units[t].stunned = true;
            self.ev(Event::Stun { t });
        }
        let a = h.attacker;
        // Мор: the venom set's poison eats into machines too, and through armor that held the blow
        let rot = self.has_set(self.units[a].side, Element::Venom);
        if (d > 0 || rot) && h.venom > 0 && (!self.units[t].t.has(Trait::PoisonImmune) || rot) {
            self.units[t].poison += self.rng.die(h.venom) as i32;
        }
        // Плющит броню (наковальня, рвущие челюсти)
        if d > 0 && self.units[a].t.has(Trait::Crush) {
            let before = self.units[t].armor;
            self.corrode(t);
            if self.units[t].armor < before && self.units[t].side != self.units[a].side {
                self.note(self.units[a].side, Artifact::Nakovalnya, (before - self.units[t].armor) as u32);
            }
        }
        // Пиявки: a bite that got through feeds the Devourer a point; at the second level (Присоска) the bitten one is
        // held fast next round; at the third (Досуха) one bitten down to a quarter of its health is drained dead
        let leech = self.units[a].t.level(Trait::Leech);
        if d > 0 && leech > 0 && self.units[t].side != self.units[a].side {
            let side = self.units[a].side;
            if let Some(dv) = self.live.iter().copied().find(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader)) {
                let amount = 1.min(self.units[dv].t.hp - self.units[dv].hp);
                if amount > 0 {
                    self.units[dv].hp += amount;
                    self.ev(Event::Heal { u: a, t: dv, amount });
                } else if self.units[a].t.has(Trait::Gluttony) {
                    // Ненасытность (the leeches' graft): past his full health what they bring goes toward a meal
                    self.units[dv].gorged += 1;
                    if self.units[dv].gorged >= GORGE {
                        self.units[dv].gorged = 0;
                        self.eat(dv);
                    }
                }
            }
            if leech >= 2 && !self.units[t].t.has(Trait::Unstoppable) {
                self.units[t].glued_until = self.units[t].glued_until.max(self.round + 1);
            }
            let tt = &self.units[t];
            if leech >= 3 && tt.hp > 0 && tt.hp * 4 <= tt.t.hp && !tt.t.has(Trait::Boss) && !tt.t.has(Trait::Leader) {
                self.units[t].hp = 0;
            }
        }
        // Медовые жвалы (the honey's third level): its bite smears honey on the enemy — it sticks, it strikes weaker
        if d > 0 && self.units[a].t.level(Trait::Honey) >= 3 && self.units[t].side != self.units[a].side {
            let side = self.units[a].side as i8;
            let cells: Vec<usize> = self.cells_of(t).collect();
            for c in cells {
                self.honey[c] = side;
            }
        }
        // Тупые клинки (the rust's third level): an infected enemy's blade dulls with every blow it strikes, to −3
        if let Some(by) = self.units[a].infected {
            if self.units[a].dulled < 3 && self.side_level_any(by, Trait::Rust) >= 3 {
                self.units[a].dulled += 1;
                self.units[a].t.bonus -= 1;
            }
        }
        // Бугристые надкрылья: a blow the shell stopped whole glances off into another enemy beside it
        if h.melee && d == 0 && raw > 0 && self.units[t].t.has(Trait::Ricochet) {
            let side = self.units[a].side;
            if let Some(w) = self.live.iter().copied().find(|&w| w != a && self.units[w].side == side && self.units[w].present() && self.dist(w, t) <= 1)
            {
                let dd = self.calc(w, raw, h.dmg, false);
                self.units[w].hp -= dd;
                self.ev(Event::Hit { a: t, t: w, dmg: dd });
                if self.units[w].hp <= 0 {
                    self.kill(w);
                }
            }
        }
        if h.melee && self.units[a].present() && !self.units[a].t.has(Trait::Unstoppable) {
            // Пси-отпор: whoever strikes the Mind close loses its thought
            if self.units[t].t.has(Trait::MindWard) {
                self.units[a].stunned = true;
                self.ev(Event::Stun { t: a });
            }
        }
        // Пси-щит: one time in three who strikes it close loses its next blow; at the second level (Зеркало) it takes its
        // own blow back; at the third (Дальний щит) a shot at it does the same to the shooter
        let lv = self.units[t].t.level(Trait::PsiWard);
        let foe = self.units[a].side != self.units[t].side;
        if lv > 0 && foe && (h.melee || lv >= 3) && self.units[a].present() && !self.units[a].t.has(Trait::Unstoppable) && !self.units[a].stunned && self.rng.die(3) == 1 {
            self.units[a].stunned = true;
            self.ev(Event::Stun { t: a });
            if lv >= 2 {
                let back = self.calc(a, raw, h.dmg, false);
                self.units[a].hp -= back;
                self.ev(Event::Hit { a: t, t: a, dmg: back });
                if self.units[a].hp <= 0 {
                    self.kill(a);
                }
            }
        }
        // Помутнение: a blow that got through muddles, one time in three; at the second level (Паника) the muddled one
        // also checks its nerve
        let lv = self.units[a].t.level(Trait::Muddle);
        if d > 0 && lv > 0 && self.units[t].hp > 0 && self.units[t].side != self.units[a].side && self.clear_headed(t) && self.rng.die(3) == 1 && !self.steady(t) {
            self.befuddle(t);
            if lv >= 2 {
                self.fear_check(t, 8);
            }
        }
        // Кислотная кровь: whoever strikes it close is splashed
        if h.melee && self.units[t].t.has(Trait::AcidBlood) && self.units[a].present() {
            let raw = self.rng.damage(4, 0);
            let dd = self.calc(a, raw, Dmg::Acid, false);
            self.corrode(a);
            self.units[a].hp -= dd;
            self.ev(Event::Hit { a: t, t: a, dmg: dd });
            if self.units[a].hp <= 0 {
                self.kill(a);
            }
        }
        // Раскалённая броня: the first to strike it close in a round catches fire — one a round (every striker set
        // alight was worth +55 % on a Guard, +90 % on the Colossus: the beasts run, the dead burn double)
        let round = self.round;
        if h.melee && self.units[t].t.has(Trait::HotArmor) && self.units[t].hot_at != round && self.units[t].doused_until < round && self.units[a].present() && !self.units[a].t.armor_type.immune(Dmg::Fire) {
            self.units[t].hot_at = round;
            self.units[a].burn = self.units[a].burn.max(3);
        }
        // Пал: the fire set's fire leaves burning oil where it lands
        if (h.dmg == Dmg::Fire || ignite) && self.has_set(self.units[a].side, Element::Fire) {
            self.blaze(t);
        }
        // a parasite takes in a machine too: it nests in the works
        if d > 0 && h.infect && self.units[t].infected.is_none() && !self.is_wall(t) {
            self.infect(t, self.units[a].side);
        }
        // a puppeteer's blow hooks it: falling, it rises for the puppeteers
        if d > 0 && self.units[a].t.has(Trait::Puppeteer) {
            self.units[t].hooked = Some(self.units[a].side);
        }
        if h.melee && self.units[a].present() {
            if let Some(die) = self.units[t].t.traits.iter().find_map(|x| if let Trait::Thorns { die } = x { Some(*die) } else { None }) {
                let raw = self.rng.damage(die, 0);
                let back = self.calc(a, raw, Dmg::Pierce, false);
                self.units[a].hp -= back;
                self.ev(Event::Hit { a: t, t: a, dmg: back });
                if self.units[a].hp <= 0 {
                    self.kill(a);
                }
            }
        }
        let crushing = d * 2 > self.units[t].t.hp;
        // Живучие: the first blow that should kill it leaves it on 1
        if self.units[t].hp <= 0 && self.units[t].t.has(Trait::Stubborn) && !self.units[t].defied {
            self.units[t].defied = true;
            self.units[t].hp = 1;
            self.ev(Event::Defy { t });
        }
        // Кокон: the Plague pupates instead of dying — half her health back, two rounds still
        if self.units[t].hp <= 0 && self.units[t].t.has(Trait::Cocoon) && !self.units[t].defied {
            self.units[t].defied = true;
            self.units[t].hp = self.units[t].t.hp / 2;
            self.units[t].stunned = true;
            self.units[t].stuck_until = self.round + 2;
            self.ev(Event::Cocoon { t });
            // Перерождение: three larvae out of the cocoon
            if self.units[t].t.has(Trait::Rebirth) {
                let (side, x, y) = (self.units[t].side, self.units[t].x, self.units[t].y);
                for _ in 0..3 {
                    if self.room(side) {
                        let larva = self.larva(side);
                        self.spawn(side, larva, x, y);
                    }
                }
            }
        }
        // Второе сердце: the Colossus's second heart beats — half his health, and his quake at once
        if self.units[t].hp <= 0 && self.units[t].t.has(Trait::SecondHeart) && !self.units[t].hearted {
            self.units[t].hearted = true;
            self.units[t].hp = self.units[t].t.hp / 2;
            self.units[t].heart_quake = true;
            self.ev(Event::Defy { t });
        }
        // Песочные часы: its time turns back to the round's start
        if self.units[t].hp <= 0 && self.units[t].t.has(Trait::Hourglass) && !self.units[t].rewound && self.units[t].hp_round > 0 {
            self.units[t].rewound = true;
            self.units[t].hp = self.units[t].hp_round;
            self.ev(Event::Rewind { t });
            self.note(t_side, Artifact::Chasy, 1);
            // awoken: time stands still for the one who struck
            let a = h.attacker;
            if self.units[t].t.has(Trait::Awake { a: Artifact::Chasy }) && foe0 && self.units[a].present() && !self.units[a].t.has(Trait::Unstoppable) {
                self.units[a].stunned = true;
                self.ev(Event::Stun { t: a });
            }
        }
        // Предсмертный крик: whoever kills it takes its cry into its mind, a point through any armor; at the second
        // level (Оглушающий крик) it is stunned too; at the third (Крик в толпу) every enemy beside it takes the cry
        let cry = self.units[t].t.level(Trait::DeathCry);
        if self.units[t].hp <= 0 && cry > 0 && self.units[a].present() && self.units[a].side != self.units[t].side {
            let mut heard = vec![a];
            if cry >= 3 {
                heard.extend(self.enemies_of(t).filter(|&v| v != a && self.dist(v, t) <= 1));
            }
            for v in heard {
                self.units[v].hp -= 1;
                self.ev(Event::Hit { a: t, t: v, dmg: 1 });
                if self.units[v].hp <= 0 {
                    self.kill(v);
                } else if v == a && cry >= 2 && !self.units[v].t.has(Trait::Unstoppable) {
                    self.units[v].stunned = true;
                    self.ev(Event::Stun { t: v });
                }
            }
        }
        // Чумная кровь: whoever kills a body of the Plague's close is infected
        if self.units[t].hp <= 0 && h.melee && self.units[a].present() && self.units[a].infected.is_none() {
            let side = self.units[t].side;
            if self.live.iter().map(|&k| &self.units[k]).any(|u| u.side == side && u.present() && u.t.has(Trait::PlagueBlood)) && self.infect(a, side) {
                self.ev(Event::Cast { u: t, kind: Cast::Contagion, t: a });
            }
        }
        // Сброс плит: with every quarter of the Colossus's health lost a plate falls on those beside him
        while self.units[t].t.has(Trait::ShedPlates)
            && self.units[t].shed < 3
            && self.units[t].hp > 0
            && self.units[t].hp * 4 < self.units[t].t.hp * (3 - self.units[t].shed as i32)
        {
            self.units[t].shed += 1;
            self.ev(Event::Cast { u: t, kind: Cast::Quake, t });
            let under: Vec<usize> = self.enemies_of(t).filter(|&v| self.dist(t, v) <= 1 && !self.units[v].t.has(Trait::Flyer)).collect();
            for v in under {
                let raw = self.rng.damage(8, 0);
                let dd = self.calc(v, raw, Dmg::Blunt, false);
                self.units[v].hp -= dd;
                self.ev(Event::Hit { a: t, t: v, dmg: dd });
                if self.units[v].hp <= 0 {
                    self.kill(v);
                } else if self.units[v].t.size <= 2 {
                    self.units[v].stunned = true;
                }
            }
        }
        if self.units[t].hp * 2 < self.units[t].t.hp {
            self.take_apart(t);
        }
        // Кран: a golem falling beside a Mechanic with a crane is caught and set on its feet
        if self.units[t].hp <= 0 && self.hoisted(t) {
            return;
        }
        if self.units[t].hp <= 0 {
            // killed by its first wound: at the mutation's second level (Почка из смерти) it still lets a small bud
            // away, with a quarter of the health
            if self.units[t].t.level(Trait::Buds) >= 2 && !self.units[t].budded {
                self.bud(t, self.units[t].t.hp / 4);
            }
            let (tx, ty, prey) = (self.units[t].x, self.units[t].y, self.units[t].t.is_army() && self.units[t].side != self.units[a].side);
            self.units[t].slain_by = Some(a);
            self.kill(t);
            self.on_kill(a);
            self.shackle(t, a);
            // Яйца в добыче (the viviparous third level): what it kills lets out a larva of its side
            if prey && self.units[a].t.level(Trait::Viviparous) >= 3 && self.room(self.units[a].side) {
                let side = self.units[a].side;
                let larva = self.larva(side);
                self.spawn(side, larva, tx, ty);
            }
        } else {
            let side = self.units[t].side;
            let pushable = self.units[t].t.size <= self.units[a].t.size
                && !self.units[t].t.has(Trait::Unstoppable)
                && !self.has_set(side, Element::Iron)
                && !self.has_set(side, Element::Shell);
            if (crushing || h.knock) && pushable {
                self.knockback(t, h.from.unwrap_or(a));
            }
            let u = &self.units[t];
            if u.t.has(Trait::CurlUp) && !u.curled && u.hp * 2 < u.t.hp {
                self.units[t].curled = true;
                self.units[t].armor += 3;
            }
            if d > 0 {
                self.wounded(t);
            }
        }
        if crushing {
            let side = self.units[t].side;
            let neighbours: Vec<usize> = self.live.iter().copied()
                .filter(|&k| k != t && self.units[k].side == side && self.units[k].present() && self.dist(k, t) <= 1)
                .collect();
            for k in neighbours {
                self.fear_check(k, 7);
            }
        }
    }
}
