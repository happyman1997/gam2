//! Fear and the turn's order; the small rules a body's turn asks (tar, the awakened, the bonds, the
//! shooters, the chalice, the shackles); what the battle does as it begins (the mirage's ghosts and the rest).

use super::*;

impl Battle {
    // ---------------------------------------------------------------- fear
    pub(super) fn fear(&mut self) {
        let mut sources: Vec<(usize, u32, u32)> = self.live.iter().copied()
            .filter(|&i| self.units[i].present() && !self.units[i].fleeing)
            .filter_map(|i| self.units[i].t.fear().map(|(die, r)| (i, die, r)))
            .collect();
        // Ужас пасти (the tribute's third level): the enemies within two cells of the Devourer fear for their lives
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.present() && u.t.has(Trait::Grows) && u.t.has(Trait::Leader) && u.t.fear().is_none() && self.side_level(u.side, Trait::Tribute) >= 3 {
                sources.push((i, 8, 2));
            }
        }
        // Под знамёна (the banner and the drum): the leader with the drum is terrible — the enemies near it lose heart
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.present() && u.t.has(Trait::Drum) && u.t.has(Trait::Bond { p: Pair::Znamena }) {
                sources.push((i, 12, 2));
            }
        }
        for (i, die, radius) in sources {
            let victims: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= radius as i32).collect();
            for j in victims {
                self.fear_check(j, die);
            }
        }
    }

    pub(super) fn fear_check(&mut self, j: usize, die: u32) {
        let u = &self.units[j];
        if !u.present() || u.fleeing {
            return;
        }
        // Воля роя: a swarm with the Hive Mind's will does not run
        let side = u.side;
        if self.keys.iter().map(|&k| &self.units[k]).any(|k| k.side == side && k.present() && k.t.has(Trait::Rally)) {
            return;
        }
        // Молитва: beside a praying chaplain no one runs
        if self.keys.iter().copied().any(|k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Prayer) && self.dist(j, k) <= 2) {
            return;
        }
        // Сержант, Вожак: he does not run, nor his squad
        if self.units[j].t.has(Trait::Sergeant) || self.units[j].t.has(Trait::Alpha) || self.squad_head(j).is_some() {
            return;
        }
        // Знамя, awoken: no one of the army runs
        if self.awake(side, Artifact::Znamya) {
            return;
        }
        let morale = self.morale_of(j);
        if self.rng.die(die) > morale {
            self.units[j].fleeing = true;
            self.ev(Event::Flee { t: j });
            if !self.turning.contains(&j) {
                self.turning.push(j);
            }
        }
    }

    /// Вербовочный барабан: the enemies that ran, anywhere on the field, come over to the drum's side — with the
    /// health they had (awoken, mended whole).
    pub(super) fn turn_over(&mut self) {
        for j in std::mem::take(&mut self.turning) {
            let side = self.units[j].side;
            let t = &self.units[j].t;
            if !self.units[j].present() || !t.is_army() || t.has(Trait::Leader) || t.has(Trait::Boss) || t.has(Trait::Puppet) {
                continue;
            }
            let drum = self.live.iter().copied().find(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Drum));
            let Some(d) = drum else { continue };
            let by = self.units[d].side;
            let (x, y, size, hp) = (self.units[j].x, self.units[j].y, self.units[j].t.size, self.units[j].hp);
            let mut body = self.units[j].t.clone();
            // it leaves its own and stands up for the drum — till the battle is over (`melt_ghosts`)
            body.traits.push(Trait::Thrall);
            self.grid.sub(size, x, y);
            self.units[j].on_field = false;
            self.ev(Event::Left { t: j });
            if let Some(p) = self.spawn(by, body, x, y) {
                if !self.units[d].t.has(Trait::Awake { a: Artifact::Baraban }) {
                    self.units[p].hp = hp;
                }
                self.note(by, Artifact::Baraban, 1);
                self.ev(Event::Cast { u: d, kind: Cast::Relic { a: Artifact::Baraban }, t: p });
            }
        }
    }

    /// Смоляной горшок: as the battle begins, tar under the enemy's front (awoken, under its whole army) — held fast
    /// its first round, and the tar burns like oil; Огненный вал (the lantern and the tar): the tar alight.
    pub(super) fn tar(&mut self) {
        for s in 0..2u8 {
            if !self.carries(s, Artifact::Smola) {
                continue;
            }
            let foes: Vec<usize> = self.live.iter().copied()
                .filter(|&j| self.units[j].side != s && self.units[j].present() && self.units[j].t.is_army() && !self.units[j].t.has(Trait::Flyer))
                .collect();
            // the enemy's front: its column nearest to the side, and the one behind it
            let near = |u: &Unit| if s == 0 { u.x } else { -(u.x + u.fp() - 1) };
            let Some(front) = foes.iter().map(|&j| near(&self.units[j])).min() else { continue };
            let whole = self.awake(s, Artifact::Smola);
            let lit = self.bond(s, Pair::Val);
            for j in foes {
                if !whole && near(&self.units[j]) > front + 1 {
                    continue;
                }
                let cells: Vec<usize> = self.cells_of(j).filter(|&c| self.ground[c] != CRUST).collect();
                for c in cells {
                    self.ground[c] = OIL;
                    if lit {
                        self.flames[c] = self.flames[c].max(OIL_BURNS);
                    }
                }
                if !self.units[j].t.has(Trait::Unstoppable) {
                    self.units[j].stuck_until = self.units[j].stuck_until.max(self.began + TAR_HOLD);
                    self.note(s, Artifact::Smola, 1);
                }
                if lit && !self.units[j].t.armor_type.immune(Dmg::Fire) {
                    self.units[j].burn = 3;
                }
            }
            if let Some(b) = self.live.iter().copied().find(|&k| self.units[k].side == s && self.units[k].present() && self.units[k].t.has(Trait::Tar)) {
                self.ev(Event::Cast { u: b, kind: Cast::Relic { a: Artifact::Smola }, t: b });
            }
        }
    }

    /// What an artifact did for `side`, toward its awakening in the run (`marks`).
    pub(super) fn note(&mut self, side: u8, a: Artifact, n: u32) {
        let m = &mut self.marks[side as usize % 2][a.idx()];
        *m = m.saturating_add(n);
    }

    /// Whether `side` came with the artifact `a` awoken.
    pub(super) fn awake(&self, side: u8, a: Artifact) -> bool {
        self.woke[side as usize % 2] & (1 << a.idx()) != 0
    }

    /// Whether `side` came with the hidden pair `p` made.
    pub(super) fn bond(&self, side: u8, p: Pair) -> bool {
        self.bonds[side as usize % 2] & (1 << p as u8) != 0
    }

    /// Whether `side`'s leader brought the artifact (the tar, the censer).
    pub(super) fn carries(&self, side: u8, a: Artifact) -> bool {
        self.carry[side as usize % 2] & (1 << a.idx()) != 0
    }

    /// A shooter or a caster: what the spyglass looks for first, what the glint blinds.
    pub(super) fn shooter(&self, j: usize) -> bool {
        self.units[j].t.range > 1 || self.units[j].t.has(Trait::Caster)
    }

    /// A blow's roll; Шулер (the dice and the spark): two rolls, the better one counts.
    pub(super) fn roll(&mut self, i: usize, die: u32, bonus: i32) -> i32 {
        let r = self.rng.damage(die, bonus);
        if self.bond(self.units[i].side, Pair::Shuler) {
            r.max(self.rng.damage(die, bonus))
        } else {
            r
        }
    }

    /// Кровавая чаша: those of `side` beside `from` (Причастие, the chalice and the censer: within 2 cells) mended 2.
    pub(super) fn chalice(&mut self, from: usize, side: u8) {
        let reach = if self.bond(side, Pair::Prichastie) { 2 } else { 1 };
        let near: Vec<usize> = self.live.iter().copied()
            .filter(|&k| self.units[k].side == side && self.units[k].present() && self.dist(from, k) <= reach && self.units[k].hp < self.units[k].t.hp)
            .filter(|&k| self.mendable(k))
            .collect();
        for k in near {
            let amount = 2.min(self.units[k].t.hp - self.units[k].hp);
            self.units[k].hp += amount;
            self.note(side, Artifact::Chasha, amount as u32);
            self.ev(Event::Heal { u: from, t: k, amount });
        }
    }

    /// Цепь каторжника: whoever kills one that carries the chain is chained where it stands for 2 rounds (Срок, the
    /// hourglass and the chain: and stunned while it serves its term).
    pub(super) fn shackle(&mut self, t: usize, a: usize) {
        let side = self.units[t].side;
        if !self.units[t].t.has(Trait::Shackle) || !self.units[a].present() || self.units[a].side == side || self.units[a].t.has(Trait::Unstoppable) {
            return;
        }
        self.units[a].stuck_until = self.units[a].stuck_until.max(self.round + 2);
        self.units[a].shackled = self.round + 2;
        self.note(side, Artifact::Tsep, 1);
        self.ev(Event::Cast { u: t, kind: Cast::Relic { a: Artifact::Tsep }, t: a });
        if self.bond(side, Pair::Srok) {
            self.units[a].stunned = true;
            self.ev(Event::Stun { t: a });
        }
    }

    /// What happens as the battle begins, the armies stood: the Inventor's augments.
    pub(super) fn battle_begins(&mut self) {
        // what a side brings is read anew (a wave in the defense: the bodies on the field now)
        self.memory = [vec![], vec![]];
        self.sets = [0, 0];
        self.woke = [0, 0];
        self.bonds = [0, 0];
        self.carry = [0, 0];
        self.army0 = [0, 0];
        self.bannered = [false, false];
        // what is once a battle comes back with a new one (a wave in the defense): the reflection, the press
        for u in &mut self.units {
            u.reflected = false;
            u.pressed = false;
            u.rooted = false;
            u.once = 0;
            u.hoists = 0;
            u.furnace = 0;
            u.roll = (0, 0);
        }
        self.anchored = [0u8, 1].map(|s| self.live.iter().map(|&k| &self.units[k]).any(|u| u.side == s && u.present() && u.t.has(Trait::Anchor)));
        self.banner = [false, false];
        self.overcharge = [false, false];
        for u in self.live.iter().map(|&k| &self.units[k]).filter(|u| u.present()) {
            for tr in &u.t.traits {
                if let Trait::Knows { k } = *tr {
                    self.memory[u.side as usize % 2].push(k);
                }
                if let Trait::Set { e } = *tr {
                    self.sets[u.side as usize % 2] |= e.bit();
                }
                // the artifacts the side brought: which have woken, which pairs are made, what its leader carries
                let s = u.side as usize % 2;
                match *tr {
                    Trait::Awake { a } => self.woke[s] |= 1 << a.idx(),
                    Trait::Bond { p } => self.bonds[s] |= 1 << p as u8,
                    Trait::Tar => self.carry[s] |= 1 << Artifact::Smola.idx(),
                    Trait::Censer => self.carry[s] |= 1 << Artifact::Kadilo.idx(),
                    Trait::Trap => self.carry[s] |= 1 << Artifact::Kapkan.idx(),
                    _ => {}
                }
            }
        }
        for u in self.live.iter().map(|&k| &self.units[k]).filter(|u| u.present()) {
            if u.t.is_army() {
                self.army0[u.side as usize % 2] += 1;
            }
            if u.t.has(Trait::Banner) {
                self.bannered[u.side as usize % 2] = true;
            }
        }
        // a living torch is alight from the start
        for u in self.units.iter_mut().filter(|u| u.alive && u.on_field) {
            if u.t.has(Trait::Torch) {
                u.burn = 3;
            }
        }
        self.tar();
        // Блик (the mirror and the spyglass): the sun off the glass — the enemy's shooters and casters blinded 2 rounds
        for s in 0..2u8 {
            if !self.bond(s, Pair::Blik) {
                continue;
            }
            let eyes: Vec<usize> = self.live.iter().copied().filter(|&j| self.units[j].side != s && self.units[j].present() && self.shooter(j)).collect();
            for j in eyes {
                self.units[j].blind_until = self.units[j].blind_until.max(self.began + 2);
                self.ev(Event::Cast { u: j, kind: Cast::Relic { a: Artifact::Zerkalo }, t: j });
            }
        }
        // an elite standing in oil or in slime from the start
        for i in 0..self.units.len() {
            let kind = if self.units[i].t.has(Trait::Oily) {
                OIL
            } else if self.units[i].t.has(Trait::Slimy) {
                GOO
            } else {
                continue;
            };
            let cells: Vec<usize> = self.cells_of(i).collect();
            for c in cells {
                self.ground[c] = kind;
            }
        }
        // the Architect's blueprint: the walls rise before anyone moves
        let architects: Vec<(usize, u32)> = (0..self.units.len())
            .filter(|&i| self.units[i].present())
            .filter_map(|i| self.units[i].t.abilities.iter().find_map(|a| if let Ability::Blueprint { n } = a { Some((i, *n)) } else { None }))
            .collect();
        for (i, n) in architects {
            self.blueprint(i, n);
        }
        // the Plague's pandemic: some of the enemy come to the battle infected already
        let plagues: Vec<(usize, u32)> = (0..self.units.len())
            .filter(|&i| self.units[i].present())
            .filter_map(|i| self.units[i].t.abilities.iter().find_map(|a| if let Ability::Pandemic { n } = a { Some((i, *n)) } else { None }))
            .collect();
        for (i, n) in plagues {
            let side = self.units[i].side;
            let mut foes: Vec<usize> = self.enemies_of(i).filter(|&j| self.units[j].t.is_army() && self.units[j].infected.is_none()).collect();
            for _ in 0..n {
                if foes.is_empty() {
                    break;
                }
                let j = foes.swap_remove(self.rng.die(foes.len() as u32) as usize - 1);
                if self.infect(j, side) {
                    self.ev(Event::Cast { u: i, kind: Cast::Contagion, t: j });
                }
            }
        }
        // the Hive Mind's mirage: every second body of the swarm gets a ghost twin beside it
        let mirage: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && self.units[i].t.has(Trait::Mirage)).collect();
        // a ghost a pair of bodies at most: the ghosts still on the field (the defense, a wave come before the last is
        // broken) count
        let mut have = [0, 1].map(|s| self.live.iter().filter(|&&k| self.units[k].side == s && self.units[k].present() && self.units[k].t.has(Trait::Ghost)).count());
        for (n, i) in mirage.into_iter().enumerate() {
            // every second body; at the mutation's third level (Кусачие призраки) the ghosts bite
            let lv = self.units[i].t.level(Trait::Mirage);
            if n % 2 != 0 {
                continue;
            }
            let s = self.units[i].side as usize % 2;
            if have[s] > 0 {
                have[s] -= 1;
                continue;
            }
            let mut ghost = self.units[i].t.clone();
            // the ghost keeps the body's wings and leap — and its graft, Лопающийся мираж
            ghost.traits.retain(|t| matches!(t, Trait::Flyer | Trait::Leap | Trait::Pop));
            ghost.traits.extend([Trait::Ghost, Trait::Mindless]);
            if lv < 3 {
                ghost.traits.push(Trait::NoAttack);
            }
            ghost.abilities.clear();
            ghost.hp = 1;
            let (side, x, y) = (self.units[i].side, self.units[i].x, self.units[i].y);
            self.spawn(side, ghost, x, y);
        }
        for i in 0..self.units.len() {
            if !self.units[i].present() || !self.units[i].t.abilities.contains(&Ability::Augment) {
                continue;
            }
            let side = self.units[i].side;
            let allies: Vec<usize> = self
                .live
                .iter()
                .copied()
                .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem && !self.units[k].augmented)
                // Прототип: every golem of his on the field, not only those within 2 cells
                .filter(|&k| self.units[i].t.has(Trait::Prototype) || self.dist(i, k) <= 2)
                .collect();
            for k in allies {
                let up: Vec<Ability> = self.units[k].t.abilities.iter().map(|a| a.level_up()).collect();
                self.units[k].t.abilities = up;
                self.units[k].augmented = true;
            }
        }
    }
}
