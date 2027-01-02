//! Movement: the deployment and the buildings that unfold, the cauldron, the crane, the field forge, the
//! magnet, leaps, jumps and flight, each body's step, Удержание.

use super::*;

impl Battle {
    // ---------------------------------------------------------------- movement
    pub(super) fn movement(&mut self) {
        self.garrison = [self.garrisoned(0), self.garrisoned(1)];
        // the grown Devourer spreads out where there was no room for him before
        for i in 0..self.units.len() {
            if self.units[i].growth >= 2 && self.units[i].t.size < DEVOURER_BIG && self.units[i].present() {
                self.swell(i);
            }
        }
        if self.first_round() {
            // Подкидыши: two larvae hatch behind the enemy's lines — beside its rearmost body; at the second level
            // (Из-под ног) they burst out under the enemy's feet, those beside them stunned; at the third (Кукушата)
            // they hatch adult, bodies of the swarm
            for side in 0..2u8 {
                let lv = self.side_level(side, Trait::Foundlings);
                if lv == 0 {
                    continue;
                }
                let rear = self.live.iter().copied()
                    .filter(|&j| self.units[j].side != side && self.units[j].present() && !self.is_wall(j))
                    .max_by_key(|&j| if side == 0 { self.units[j].x } else { -self.units[j].x });
                let adult = if lv >= 3 {
                    self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side && u.present() && u.t.has(Trait::Foundlings) && !u.t.has(Trait::Leader)).map(|u| u.t.clone()).next()
                } else {
                    None
                };
                if let Some(j) = rear {
                    let (x, y) = (self.units[j].x, self.units[j].y);
                    for _ in 0..2 {
                        if !self.room(side) {
                            break;
                        }
                        let body = adult.clone().unwrap_or_else(|| self.larva(side));
                        let Some(f) = self.spawn(side, body, x, y) else { continue };
                        if lv >= 2 {
                            let near: Vec<usize> = self.enemies_of(f).filter(|&v| self.dist(f, v) <= 1 && !self.units[v].t.has(Trait::Unstoppable)).collect();
                            for v in near {
                                if !self.units[v].stunned {
                                    self.units[v].stunned = true;
                                    self.ev(Event::Stun { t: v });
                                }
                            }
                        }
                    }
                }
            }
            for i in 0..self.units.len() {
                if self.units[i].present() && self.units[i].t.has(Trait::Leap) {
                    self.leap(i);
                }
                // Пружинный рывок: it springs to the nearest enemy
                if self.units[i].present() && self.units[i].t.has(Trait::Spring) {
                    self.jump(i, false);
                }
                if self.units[i].present() && self.units[i].t.has(Trait::Changeling) {
                    let side = self.units[i].side;
                    if let Some(w) = self.live.iter().copied().find(|&k| {
                        self.units[k].side == side && self.units[k].present() && self.units[k].t.size == 1 && !self.units[k].t.has(Trait::Leader)
                    }) {
                        self.leap(w);
                    }
                }
            }
        }
        self.deployment();
        for step in 1..=4u32 {
            for i in 0..self.units.len() {
                // three steps a round at most; «В атаку!»: side 0's army a step more
                let speed = self.units[i].t.speed.min(3) + u32::from(self.charge && self.units[i].side == 0 && self.units[i].t.speed > 0);
                if !self.units[i].present() || speed < step || self.units[i].glued_until >= self.round || self.units[i].stuck_until >= self.round {
                    continue;
                }
                // Вязкий мёд: in the swarm's honey a step a round, no more
                if (step > 1 && self.mired(i)) || self.planted(i) {
                    continue;
                }
                let at = (self.units[i].x, self.units[i].y);
                // Сопла: once a battle, a dash on a jet of fire at an enemy still far off
                if step == 1 && self.units[i].t.has(Trait::Nozzles) && self.units[i].once & ONCE_NOZZLES == 0 && self.dash(i) {
                    continue;
                }
                if self.units[i].t.has(Trait::Flyer) && !self.units[i].fleeing {
                    if step == 1 {
                        self.fly(i);
                    }
                } else if !(self.units[i].t.has(Trait::Mill) && !self.units[i].fleeing && self.roll_on(i)) {
                    self.step_unit(i);
                }
                // Ноги-пилы: rolling on, it cuts those it comes beside
                if self.units[i].present() && self.units[i].t.has(Trait::SawLegs) && (self.units[i].x, self.units[i].y) != at {
                    self.saw(i);
                }
            }
        }
    }

    /// Ноги-пилы: the enemies beside where it has rolled — 1–4 slashing, one cut a round each.
    pub(super) fn saw(&mut self, i: usize) {
        let round = self.round;
        let near: Vec<usize> = self.enemies_of(i).filter(|&k| self.dist(i, k) <= 1 && self.units[k].sawn != round && !self.is_wall(k)).collect();
        for k in near {
            self.units[k].sawn = round;
            self.ev(Event::Cast { u: i, kind: Cast::SawCut, t: k });
            let raw = self.rng.damage(SAW_LEGS_DIE, 0);
            self.apply(Hit { attacker: i, target: k, raw, dmg: Dmg::Slash, melee: true, ..Default::default() });
        }
    }

    /// Развёртывание: the construction golems deploy — as an enemy comes within `DEPLOY_NEAR` cells, or all at once on
    /// the 2nd round while their Architect stands (Сигнал к развёртыванию).
    pub(super) fn deployment(&mut self) {
        let signal = [0u8, 1].map(|s| self.live.iter().any(|&k| self.units[k].side == s && self.units[k].present() && self.units[k].t.has(Trait::Signal)));
        let signalled = self.round >= self.began + 2;
        let n = self.live.len();
        for k in 0..n {
            let i = self.live[k];
            let u = &self.units[i];
            if !u.present() || u.deployed || u.fleeing || u.t.build().is_none() {
                continue;
            }
            let near = self.enemies_of(i).any(|j| !self.is_wall(j) && self.dist(i, j) <= DEPLOY_NEAR);
            if near || (signalled && signal[u.side as usize % 2]) {
                self.unfold(i);
            }
        }
    }

    /// A construction golem deploys: a building from now on (`Build`).
    pub(super) fn unfold(&mut self, i: usize) {
        let Some(b) = self.units[i].t.build() else { return };
        self.units[i].deployed = true;
        self.ev(Event::Cast { u: i, kind: Cast::Deploy, t: i });
        let (side, size, x, y, f) = (self.units[i].side, self.units[i].t.size, self.units[i].x, self.units[i].y, self.units[i].fp());
        match b {
            Build::Loopholes => self.units[i].t.range += LOOPHOLE_REACH,
            // a wall segment on either side of it, in line with its front
            Build::ShieldWall => {
                let front = if side % 2 == 0 { x + f - 1 } else { x };
                let wall = self.side_wall(side);
                for wy in [y - 1, y + f] {
                    if self.grid.can_place(side, wall.size, front, wy) {
                        let w = self.place(side, wall.clone(), front, wy);
                        self.ev(Event::Summon { u: w });
                        self.ev(Event::Cast { u: i, kind: Cast::Lay, t: w });
                    }
                }
            }
            // off the bodies' layer onto the buildings': its own walk through, the enemy does not
            Build::Gates => {
                self.grid.sub(size, x, y);
                self.grid.add_block(side, size, x, y);
            }
            _ => {}
        }
    }

    /// What a deployed golem does in its turn, besides its blow (`Build`).
    pub(super) fn built(&mut self, i: usize, b: Build, hits: &mut Vec<Hit>) {
        let round = self.round;
        match b {
            // Пресс: the first enemy beside it is crushed — the biggest of those there
            Build::Press if !self.units[i].pressed => {
                let near = self.adjacent_enemies(i).into_iter().filter(|&j| !self.is_wall(j)).max_by_key(|&j| (self.units[j].t.size, self.units[j].hp, Reverse(j)));
                if let Some(j) = near {
                    self.units[i].pressed = true;
                    self.ev(Event::Cast { u: i, kind: Cast::Press, t: j });
                    hits.push(Hit { attacker: i, target: j, raw: self.rng.damage(21, 3), dmg: Dmg::Blunt, melee: true, ..Default::default() });
                }
            }
            Build::Tower if round.is_multiple_of(TOWER_EVERY) => {
                let near = self.enemies_of(i).filter(|&j| !self.is_wall(j) && self.dist(i, j) <= TOWER_REACH).min_by_key(|&j| (self.dist(i, j), j));
                if let Some(j) = near {
                    self.ev(Event::Cast { u: i, kind: Cast::Tower, t: j });
                    hits.push(Hit { attacker: i, target: j, raw: self.rng.damage(8, 2), dmg: Dmg::Shock, ..Default::default() });
                }
            }
            Build::Cauldron if round.is_multiple_of(CAULDRON_EVERY) && self.units[i].doused_until < round => self.cauldron(i),
            Build::Crane if round.is_multiple_of(CRANE_EVERY) => self.crane(i),
            Build::Forge if round.is_multiple_of(FORGE_EVERY) => self.field_forge(i),
            _ => {}
        }
    }

    /// Смоляной котёл: boiling tar on the cells before it, `CAULDRON_DEPTH` deep and a cell wider than it each way — the
    /// enemies on them are held fast next round, and the tar lies there and burns like oil. Only with someone to catch.
    pub(super) fn cauldron(&mut self, i: usize) {
        let (side, x, y, f) = (self.units[i].side, self.units[i].x, self.units[i].y, self.units[i].fp());
        let ahead = if side % 2 == 0 { 1 } else { -1 };
        let front = if ahead > 0 { x + f } else { x - 1 };
        let mut cells = vec![];
        for d in 0..CAULDRON_DEPTH {
            for cy in y - 1..=y + f {
                let cx = front + ahead * d;
                if cx >= 0 && cy >= 0 && cx < W && cy < H {
                    cells.push(Grid::idx(cx, cy));
                }
            }
        }
        let caught: Vec<usize> =
            self.enemies_of(i).filter(|&j| !self.is_wall(j) && !self.units[j].t.has(Trait::Flyer) && self.cells_of(j).any(|c| cells.contains(&c))).collect();
        if caught.is_empty() {
            return;
        }
        self.ev(Event::Cast { u: i, kind: Cast::Cauldron, t: caught[0] });
        for &c in &cells {
            if self.ground[c] != CRUST {
                self.ground[c] = OIL;
            }
        }
        let round = self.round;
        for j in caught {
            if !self.units[j].t.has(Trait::Unstoppable) {
                self.units[j].stuck_until = self.units[j].stuck_until.max(round + 1);
            }
        }
    }

    /// Подъёмная стрела: a golem of its own beside it, below half its health with an enemy at it, lifted out of the
    /// fight — set down within `CRANE_REACH` of the crane where the enemy is farthest (farther than it was).
    pub(super) fn crane(&mut self, i: usize) {
        let side = self.units[i].side;
        let lift = self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem && !self.rooted(k))
            .filter(|&k| self.dist(i, k) <= 1 && self.units[k].hp * 2 < self.units[k].t.hp && self.enemies_of(k).any(|j| self.dist(k, j) <= 1))
            .min_by_key(|&k| (self.units[k].hp, k));
        let Some(k) = lift else { return };
        let (size, x, y, f) = (self.units[k].t.size, self.units[k].x, self.units[k].y, self.units[k].fp());
        let (ix, iy, ifp) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        let safety = |b: &Battle, nx: i32, ny: i32| b.enemies_of(k).map(|j| rect_dist(nx, ny, f, b.units[j].x, b.units[j].y, b.units[j].fp())).min().unwrap_or(99);
        let here = safety(self, x, y);
        self.grid.sub(size, x, y);
        let mut best: Option<(i32, i32, i32)> = None;
        for ny in iy - CRANE_REACH - f..=iy + ifp + CRANE_REACH {
            for nx in ix - CRANE_REACH - f..=ix + ifp + CRANE_REACH {
                if rect_dist(nx, ny, f, ix, iy, ifp) <= CRANE_REACH && self.grid.can_place(side, size, nx, ny) {
                    let s = safety(self, nx, ny);
                    if s > here && best.is_none_or(|b| s > b.0) {
                        best = Some((s, nx, ny));
                    }
                }
            }
        }
        match best {
            Some((_, nx, ny)) => {
                self.ev(Event::Cast { u: i, kind: Cast::Crane, t: k });
                self.move_to(k, nx, ny);
            }
            None => self.grid.add(side, size, x, y),
        }
    }

    /// Полевая кузня: the most worn golem of its own within `FORGE_REACH` cells mended `FORGE_MEND`.
    pub(super) fn field_forge(&mut self, i: usize) {
        let side = self.units[i].side;
        let worn = self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
            .filter(|&k| self.dist(i, k) <= FORGE_REACH && self.units[k].hp < self.units[k].t.hp && self.mendable(k))
            .max_by_key(|&k| (self.units[k].t.hp - self.units[k].hp, Reverse(k)));
        let Some(k) = worn else { return };
        let heal = FORGE_MEND.min(self.units[k].t.hp - self.units[k].hp);
        self.units[k].hp += heal;
        self.ev(Event::Cast { u: i, kind: Cast::Forge, t: k });
        self.ev(Event::Heal { u: i, t: k, amount: heal });
    }

    /// Магнит: the enemies within `MAGNET_REACH` cells (not bigger than it, not rooted) pulled up to it, a step at a time
    /// while there is room; one in the air comes down, stunned.
    pub(super) fn magnet(&mut self, i: usize) {
        let me = self.units[i].t.size;
        let mut pulled: Vec<usize> = self
            .enemies_of(i)
            .filter(|&j| (2..=MAGNET_REACH).contains(&self.dist(i, j)) && !self.rooted(j) && !self.is_wall(j))
            .filter(|&j| !self.units[j].t.has(Trait::Building) && !self.units[j].t.has(Trait::Cloud) && self.units[j].t.size <= me)
            .collect();
        pulled.sort_by_key(|&j| (self.dist(i, j), j));
        let (mx, my, mf) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        for j in pulled {
            let (side, size, f) = (self.units[j].side, self.units[j].t.size, self.units[j].fp());
            let mut moved = false;
            for _ in 0..MAGNET_REACH {
                let (x, y) = (self.units[j].x, self.units[j].y);
                let d = rect_dist(x, y, f, mx, my, mf);
                if d <= 1 || !self.units[j].present() {
                    break;
                }
                self.grid.sub(size, x, y);
                let step = DIRS
                    .iter()
                    .map(|&(dx, dy)| (x + dx, y + dy))
                    .filter(|&(nx, ny)| self.grid.can_place(side, size, nx, ny))
                    .min_by_key(|&(nx, ny)| (rect_dist(nx, ny, f, mx, my, mf), center_d2(nx, ny, f, mx, my, mf)))
                    .filter(|&(nx, ny)| rect_dist(nx, ny, f, mx, my, mf) < d);
                let Some((nx, ny)) = step else {
                    self.grid.add(side, size, x, y);
                    break;
                };
                if !moved {
                    self.ev(Event::Cast { u: i, kind: Cast::Magnet, t: j });
                    moved = true;
                }
                self.move_to(j, nx, ny);
            }
            if moved && self.units[j].t.has(Trait::Flyer) {
                self.stun(j);
            }
        }
    }

    /// Отталкивание (the magnet's third level): with three or more enemies beside it, it throws them all back.
    pub(super) fn repel(&mut self, i: usize) {
        let adj = self.adjacent_enemies(i);
        if adj.len() < 3 {
            return;
        }
        self.ev(Event::Cast { u: i, kind: Cast::Repel, t: i });
        let me = self.units[i].t.size;
        for j in adj {
            if self.units[j].present() && !self.rooted(j) && !self.is_wall(j) && !self.units[j].t.has(Trait::Building) && self.units[j].t.size <= me {
                self.knockback(j, i);
            }
        }
    }

    /// Гусеницы: the straight step toward `(tx, ty)` is shut by enemies two sizes smaller (and only them) — it rolls over
    /// them: each takes 1–6 +2 crushing, the survivors are thrown aside, and if the way is clear it rolls on. True when it
    /// has done so (the unit back on the grid); false leaves it off the grid for its plain step.
    pub(super) fn crush_on(&mut self, i: usize, tx: i32, ty: i32, tf: i32) -> bool {
        let (x, y, f) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        let step = DIRS
            .iter()
            .map(|&(dx, dy)| (x + dx, y + dy))
            .filter(|&(nx, ny)| nx >= 0 && ny >= 0 && nx + f <= W && ny + f <= H)
            .min_by_key(|&(nx, ny)| (rect_dist(nx, ny, f, tx, ty, tf), center_d2(nx, ny, f, tx, ty, tf)));
        let Some((nx, ny)) = step else { return false };
        if rect_dist(nx, ny, f, tx, ty, tf) >= rect_dist(x, y, f, tx, ty, tf) {
            return false;
        }
        self.crush_cell(i, nx, ny)
    }

    /// Over the enemies in the cell `(nx, ny)` a step from `i` (its own cells lifted off the grid): all of them smaller
    /// by 2 sizes, they are rolled over — 1–6 +2 blunt, thrown aside — and it takes the cell if room is made. False if
    /// the cell is free or something there cannot be rolled over (it is left lifted then).
    pub(super) fn crush_cell(&mut self, i: usize, nx: i32, ny: i32) -> bool {
        let (side, size, x, y, f) = (self.units[i].side, self.units[i].t.size, self.units[i].x, self.units[i].y, self.units[i].fp());
        if self.grid.can_place(side, size, nx, ny) {
            return false;
        }
        let under: Vec<usize> = self
            .live
            .iter()
            .copied()
            .filter(|&k| {
                let u = &self.units[k];
                k != i && u.present() && u.x < nx + f && nx < u.x + u.fp() && u.y < ny + f && ny < u.y + u.fp()
            })
            .collect();
        let crushable = |b: &Battle, k: usize| {
            let u = &b.units[k];
            u.side != side && !b.is_wall(k) && !u.t.has(Trait::Building) && !u.t.has(Trait::Flyer) && !b.rooted(k) && u.t.size + 2 <= size
        };
        if under.is_empty() || !under.iter().all(|&k| crushable(self, k)) {
            return false;
        }
        self.grid.add(side, size, x, y);
        self.ev(Event::Cast { u: i, kind: Cast::Crush, t: under[0] });
        let (dx, dy) = (nx - x, ny - y);
        for &k in &under {
            let raw = self.rng.damage(6, 2);
            self.apply(Hit { attacker: i, target: k, raw, dmg: Dmg::Blunt, melee: true, ..Default::default() });
            // thrown aside, off its way: to one side, the other, else on ahead
            if self.units[k].present() && !self.push(k, dy, dx) && !self.push(k, -dy, -dx) {
                self.push(k, dx, dy);
            }
        }
        if !self.units[i].present() {
            return true;
        }
        self.grid.sub(size, x, y);
        if self.grid.can_place(side, size, nx, ny) {
            self.move_to(i, nx, ny);
        } else {
            self.grid.add(side, size, x, y);
        }
        true
    }

    /// Jump next to the farthest enemy within 6 cells (into the back rows).
    pub(super) fn leap(&mut self, i: usize) {
        self.jump(i, true);
    }

    /// A jump next to an enemy within `SPRING_REACH` cells: the farthest (`far`, into the back rows), else the nearest
    /// not beside it yet (Пружинный рывок — not when one is beside it already).
    pub(super) fn jump(&mut self, i: usize, far: bool) {
        if !far && !self.adjacent_enemies(i).is_empty() {
            return;
        }
        let pick = self.enemies_of(i).filter(|&j| self.dist(i, j) <= SPRING_REACH && (far || !self.is_wall(j)));
        let tj = if far { pick.max_by_key(|&j| (self.dist(i, j), Reverse(j))) } else { pick.min_by_key(|&j| (self.dist(i, j), j)) };
        let Some(tj) = tj else { return };
        let (side, size, x, y, f) = {
            let u = &self.units[i];
            (u.side, u.t.size, u.x, u.y, u.fp())
        };
        let (tx, ty, tf) = (self.units[tj].x, self.units[tj].y, self.units[tj].fp());
        self.grid.sub(size, x, y);
        let mut best: Option<(i32, i32, i32)> = None;
        for ny in ty - f..=ty + tf {
            for nx in tx - f..=tx + tf {
                if rect_dist(nx, ny, f, tx, ty, tf) == 1 && self.grid.can_place(side, size, nx, ny) {
                    let d = center_d2(nx, ny, f, tx, ty, tf);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, nx, ny));
                    }
                }
            }
        }
        match best {
            Some((_, nx, ny)) => self.move_to(i, nx, ny),
            None => self.grid.add(side, size, x, y),
        }
    }

    /// Flyers go over everyone: archers and leaders first, otherwise the nearest enemy.
    pub(super) fn fly(&mut self, i: usize) {
        if self.enemies_of(i).any(|j| self.dist(i, j) <= 1) {
            return;
        }
        // Налёт: in the defense a raider goes over the walls for the rear — a building that neither shoots nor holds
        let raid = self.endless && self.units[i].t.has(Trait::Raider);
        let rear = |b: &Battle, j: usize| {
            let t = &b.units[j].t;
            t.has(Trait::Building) && !t.has(Trait::Wall) && (t.range <= 1 || t.has(Trait::NoAttack))
        };
        let pri = |b: &Battle, j: usize| if raid { rear(b, j) } else { b.units[j].t.range > 1 || b.units[j].t.has(Trait::Leader) };
        let hold = self.holding && self.units[i].side == 0;
        let Some(tj) = self.enemies_of(i).filter(|&j| !hold || self.units[j].x < HOLD_X).min_by_key(|&j| (!pri(self, j), self.dist(i, j), j)) else { return };
        let (side, size, x, y, f, speed) = {
            let u = &self.units[i];
            (u.side, u.t.size, u.x, u.y, u.fp(), u.t.speed as i32)
        };
        let (tx, ty, tf) = (self.units[tj].x, self.units[tj].y, self.units[tj].fp());
        self.grid.sub(size, x, y);
        let mut best = (rect_dist(x, y, f, tx, ty, tf), center_d2(x, y, f, tx, ty, tf), x, y);
        for dy in -speed..=speed {
            for dx in -speed..=speed {
                let (nx, ny) = (x + dx, y + dy);
                if self.grid.can_place(side, size, nx, ny) {
                    let key = (rect_dist(nx, ny, f, tx, ty, tf), center_d2(nx, ny, f, tx, ty, tf));
                    if key < (best.0, best.1) {
                        best = (key.0, key.1, nx, ny);
                    }
                }
            }
        }
        if (best.2, best.3) != (x, y) {
            self.move_to(i, best.2, best.3);
        } else {
            self.grid.add(side, size, x, y);
        }
    }

    pub(super) fn step_unit(&mut self, i: usize) {
        let (side, size, x, y, f) = {
            let u = &self.units[i];
            (u.side, u.t.size, u.x, u.y, u.fp())
        };
        if self.units[i].fleeing {
            self.grid.sub(size, x, y);
            let dir = if side == 0 { -1 } else { 1 };
            let nx = x + dir;
            if nx < 0 || nx + f > W {
                self.units[i].on_field = false;
                self.ev(Event::Left { t: i });
                return;
            }
            for (cx, cy) in [(nx, y), (nx, y - 1), (nx, y + 1), (x, y - 1), (x, y + 1)] {
                if self.grid.can_place(side, size, cx, cy) {
                    self.move_to(i, cx, cy);
                    return;
                }
            }
            self.grid.add(side, size, x, y);
            return;
        }
        let goal = self.goal(i);
        // Голод ведёт (Пир): no enemy close, a hungry body of the Devourer's swarm goes for the meat lying near
        if self.hungry(i, goal.map(|(_, d)| d)) && self.go_to_larder(i) {
            return;
        }
        let Some((tj, d)) = goal else { return };
        // Гусеницы: small enemies in its way — the one it goes for too — are rolled over, not walked round
        if self.units[i].t.has(Trait::Tracks) {
            let (tx, ty, tf) = (self.units[tj].x, self.units[tj].y, self.units[tj].fp());
            self.grid.sub(size, x, y);
            if self.crush_on(i, tx, ty, tf) {
                return;
            }
            self.grid.add(side, size, x, y);
        }
        let reach = self.units[i].t.range.max(1) as i32;
        if d <= reach {
            return;
        }
        // Свита: it keeps within `RETINUE` cells of its side's leader — back to him when further, about its fight within
        // (with him fallen, about its fight; a relay of the Mind holds where it stands). Held still beside him, the
        // Mother's retinue stood on the cells by the hive where its bodies hatch, and the hive laid the fewer
        if self.units[i].t.has(Trait::Retinue) && !(self.charge && side == 0) {
            match self.leader_on(side) {
                Some(l) if self.dist(i, l) > RETINUE => {
                    let (lx, ly, lf) = (self.units[l].x, self.units[l].y, self.units[l].fp());
                    if self.step_to(i, lx, ly, lf) {
                        return;
                    }
                }
                None if d > 2 && self.units[i].t.has(Trait::Relay) => return,
                _ => {}
            }
        }
        let siege = self.besieges(i);
        // the defense: nothing has come as far as the line yet — hold it, and step back to it from beyond
        if self.holding && side == 0 && self.units[tj].x >= HOLD_X && d > HOLD {
            if x + f > HOLD_X {
                self.grid.sub(size, x, y);
                if self.grid.can_place(side, size, x - 1, y) {
                    self.move_to(i, x - 1, y);
                } else {
                    self.grid.add(side, size, x, y);
                }
            }
            return;
        }
        // a leader who stands at the back is no tank: he stays behind his army while it stands, steps out only to
        // meet an enemy that has come within two cells, or when no one of his is left
        // (the defense's waves come one after another — an enemy leader waiting for his men to fall would wait for ever)
        let charging = self.charge && side == 0;
        if role(&self.units[i].t) == Role::LeaderBack && d > reach + 1 && !(self.endless && side == 1) && !charging {
            let guarded = self.live.iter().copied().any(|k| {
                k != i && self.units[k].side == side && self.units[k].present() && !self.units[k].t.has(Trait::Leader)
            });
            if guarded {
                return;
            }
        }
        // Гарнизон: the Architect's army waits behind his walls while they stand, and steps out only to an enemy close by
        if d > 3 && self.garrison[side as usize % 2] && !charging {
            return;
        }
        // Удержание: caught within two cells of an enemy's close fighter, it cannot slip past it — no going round to
        // its flank or its back, no running on to the archers: it closes on that one
        if let Some(h) = self.held_by(i) {
            let (hx, hy, hf) = (self.units[h].x, self.units[h].y, self.units[h].fp());
            self.grid.sub(size, x, y);
            let mut best = (rect_dist(x, y, f, hx, hy, hf), center_d2(x, y, f, hx, hy, hf), x, y);
            for (dx, dy) in DIRS {
                let (nx, ny) = (x + dx, y + dy);
                if self.grid.can_place(side, size, nx, ny) {
                    let key = (rect_dist(nx, ny, f, hx, hy, hf), center_d2(nx, ny, f, hx, hy, hf));
                    if key.0 < best.0 || (key.0 == best.0 && key.0 > 1 && key.1 < best.1) {
                        best = (key.0, key.1, nx, ny);
                    }
                }
            }
            // no step closes in — its own in the way (its side's walls, its own line): round them to the one that holds
            // it (a Guard held by a barrow-wight behind the Architect's walls stood there to the end); once it has set
            // out round them, it keeps on — the sidestep to face its holder would turn it straight back
            let rounding = self.units[i].rounding >= self.round;
            let closer = best.0 < rect_dist(x, y, f, hx, hy, hf);
            if closer || ((best.2, best.3) != (x, y) && !rounding) {
                self.move_to(i, best.2, best.3);
            } else if let Some((nx, ny)) = self.way_round(i, &[h], reach, 12, false) {
                self.units[i].rounding = self.round + 1;
                self.move_to(i, nx, ny);
            } else if (best.2, best.3) != (x, y) {
                self.move_to(i, best.2, best.3);
            } else {
                self.grid.add(side, size, x, y);
            }
            return;
        }
        let (tx, ty, tf) = {
            let t = &self.units[tj];
            (t.x, t.y, t.fp())
        };
        self.grid.sub(size, x, y);
        // a flanker (fast, on the wings) goes round the line for the archers and the leader behind it
        if role(&self.units[i].t) == Role::Flank && d > reach {
            let back: Vec<usize> = self.enemies_of(i).filter(|&j| self.units[j].t.range > 1 || self.units[j].t.has(Trait::Leader)).collect();
            if let Some((nx, ny)) = self.way_round(i, &back, reach, 16, true) {
                self.move_to(i, nx, ny);
                return;
            }
        }
        // close to the fight, a melee fighter picks where to strike from: round the enemy's flank or to its back when
        // that is not much longer than straight into its front
        if reach == 1 && d <= 4 && !self.units[i].fleeing && !siege {
            let all: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= 8).collect();
            if let Some((nx, ny)) = self.way_round(i, &all, reach, 8, true) {
                self.move_to(i, nx, ny);
                return;
            }
        }
        let mut best = (d, center_d2(x, y, f, tx, ty, tf), x, y);
        for (dx, dy) in DIRS {
            let (nx, ny) = (x + dx, y + dy);
            if !self.grid.can_place(side, size, nx, ny) {
                continue;
            }
            let key = (rect_dist(nx, ny, f, tx, ty, tf), center_d2(nx, ny, f, tx, ty, tf));
            if key < (best.0, best.1) {
                best = (key.0, key.1, nx, ny);
            }
        }
        // the way ahead shut (its own in front, the enemy's line too thick): round them to the flank — the
        // shortest way to a free place next to any enemy
        if best.0 >= d {
            let all: Vec<usize> = if siege { vec![tj] } else { self.enemies_of(i).collect() };
            if let Some((nx, ny)) = self.way_round(i, &all, reach, 12, true) {
                self.move_to(i, nx, ny);
                return;
            }
        }
        if (best.2, best.3) != (x, y) {
            self.move_to(i, best.2, best.3);
        } else {
            self.grid.add(side, size, x, y);
        }
    }

    /// Голод ведёт (Пир, while the defense lays out its `larder`): a body of side 0 that may still grow at the feast —
    /// or the Devourer, who always may — with no enemy within `LARDER_CALM` cells (`d`: the nearest it goes for) and no
    /// «В атаку!» sounding.
    pub(super) fn hungry(&self, i: usize, d: Option<i32>) -> bool {
        if self.larder.is_empty() || self.charge || d.is_some_and(|d| d <= LARDER_CALM) {
            return false;
        }
        let u = &self.units[i];
        let devourer = u.t.has(Trait::Grows) && u.t.has(Trait::Leader);
        u.side == 0 && u.t.is_army() && !u.t.has(Trait::Thrall) && !u.fleeing && (devourer || (!u.t.has(Trait::Leader) && u.growth < self.larder_stages))
    }

    /// Голод ведёт: a step to the nearest corpse within `LARDER_REACH` cells — past the line no further than
    /// `LARDER_PAST` (the meat lies where the fight was, ahead of it); beside one it waits to eat (the defense feeds it
    /// before the next round). None near — false: it goes about its fight.
    pub(super) fn go_to_larder(&mut self, i: usize) -> bool {
        let (side, size, x, y, f) = {
            let u = &self.units[i];
            (u.side, u.t.size, u.x, u.y, u.fp())
        };
        let r = LARDER_REACH;
        let mut meat = None;
        for cy in (y - r).max(0)..(y + f + r).min(H) {
            for cx in (x - r).max(0)..(x + f + r).min(W) {
                if self.larder[Grid::idx(cx, cy)] < 0 || (self.holding && cx >= HOLD_X + LARDER_PAST) {
                    continue;
                }
                let key = (rect_dist(x, y, f, cx, cy, 1), center_d2(x, y, f, cx, cy, 1), cx, cy);
                if key.0 <= r && meat.is_none_or(|m| key < m) {
                    meat = Some(key);
                }
            }
        }
        let Some((d, _, tx, ty)) = meat else { return false };
        if d <= 1 {
            return true;
        }
        self.grid.sub(size, x, y);
        let mut best = (d, center_d2(x, y, f, tx, ty, 1), x, y);
        for (dx, dy) in DIRS {
            let (nx, ny) = (x + dx, y + dy);
            if self.grid.can_place(side, size, nx, ny) {
                let key = (rect_dist(nx, ny, f, tx, ty, 1), center_d2(nx, ny, f, tx, ty, 1));
                if key < (best.0, best.1) {
                    best = (key.0, key.1, nx, ny);
                }
            }
        }
        if (best.2, best.3) != (x, y) {
            self.move_to(i, best.2, best.3);
            true
        } else {
            // the way to it shut: about its fight
            self.grid.add(side, size, x, y);
            false
        }
    }

    /// One step of `i` closer to the rectangle at `(tx, ty)` of footprint `tf`; false if none closes in.
    pub(super) fn step_to(&mut self, i: usize, tx: i32, ty: i32, tf: i32) -> bool {
        let (side, size, x, y, f) = {
            let u = &self.units[i];
            (u.side, u.t.size, u.x, u.y, u.fp())
        };
        self.grid.sub(size, x, y);
        let mut best = (rect_dist(x, y, f, tx, ty, tf), center_d2(x, y, f, tx, ty, tf), x, y);
        for (dx, dy) in DIRS {
            let (nx, ny) = (x + dx, y + dy);
            if self.grid.can_place(side, size, nx, ny) {
                let key = (rect_dist(nx, ny, f, tx, ty, tf), center_d2(nx, ny, f, tx, ty, tf));
                if key < (best.0, best.1) {
                    best = (key.0, key.1, nx, ny);
                }
            }
        }
        if (best.2, best.3) != (x, y) {
            self.move_to(i, best.2, best.3);
            true
        } else {
            self.grid.add(side, size, x, y);
            false
        }
    }

    /// Гарнизон: the side's Architect with his blueprint stands, and a wall of his still stands — up to round
    /// `GARRISON_ROUNDS`, then his army goes out whatever stands.
    pub(super) fn garrisoned(&self, side: u8) -> bool {
        if self.round > self.began + GARRISON_ROUNDS {
            return false;
        }
        let mine = || self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side && u.present());
        let architect = mine().any(|u| u.t.has_ability(|a| matches!(a, Ability::Blueprint { .. })));
        architect && mine().any(|u| u.t.has(Trait::Wall))
    }

    /// Whether `j` holds the enemies near it (Удержание): a fighter of the close fight on its feet — it strikes in
    /// melee; not one that flies, flees, is a cloud of midges or does not strike at all.
    pub(super) fn holds(&self, j: usize) -> bool {
        let u = &self.units[j];
        u.present() && !u.fleeing && u.t.range <= 1 && !u.t.has(Trait::NoAttack) && !u.t.has(Trait::Flyer) && !u.t.has(Trait::Cloud)
    }

    /// Whether the enemy's close fighters can hold `i`: not one in the air, the unstoppable, one that flees.
    pub(super) fn holdable(&self, i: usize) -> bool {
        let u = &self.units[i];
        !(u.fleeing || u.t.has(Trait::Flyer) || u.t.has(Trait::Unstoppable) || u.t.has(Trait::Cloud) || self.has_set(u.side, Element::Wing))
    }

    /// How far `j` holds the enemies near it (Удержание): a cell farther with the iron set (Стальная стена), the
    /// Father's Colossus farther by his dock (`gate`).
    pub fn hold_of(&self, j: usize) -> i32 {
        let gate = self.gate.filter(|&(g, _)| g == j).map_or(0, |(_, w)| w);
        gate + if self.has_set(self.units[j].side, Element::Iron) { HOLD + 1 } else { HOLD }
    }

    /// The enemy that holds `i` in place, if one does: the nearest of the enemy's close fighters within `HOLD` cells.
    /// Those in the air, the unstoppable and those that flee are not held.
    pub(super) fn held_by(&self, i: usize) -> Option<usize> {
        if !self.holdable(i) {
            return None;
        }
        self.enemies_of(i).filter(|&j| self.holds(j)).map(|j| (self.dist(i, j), j)).filter(|&(d, j)| d <= self.hold_of(j)).min().map(|(_, j)| j)
    }

    /// Where to go to fight: the first step of the best way (eight directions, round everyone in the way) to a place
    /// within `reach` of one of `goals`, no longer than `limit` steps; a place at an enemy's back counts as the
    /// nearest, at its side one step farther, at its front three (so a unit goes round when that is up to two or three
    /// steps longer — it flanks). None if no place can be reached. The unit is off the grid. `held`: the ground the
    /// enemy's close fighters hold binds the way (Удержание) — not when a held one goes round its own to its holder.
    pub(super) fn way_round(&mut self, i: usize, goals: &[usize], reach: i32, limit: i32, held: bool) -> Option<(i32, i32)> {
        if goals.is_empty() {
            return None;
        }
        let (side, size, f, x, y) = (self.units[i].side, self.units[i].t.size, self.units[i].fp(), self.units[i].x, self.units[i].y);
        let n = (W * H) as usize;
        if self.aim.len() != n {
            self.aim = vec![u8::MAX; n];
            self.hold = vec![u8::MAX; n];
            self.first = vec![(-1, -1); n];
        }
        let mut aim = std::mem::take(&mut self.aim);
        let mut first = std::mem::take(&mut self.first);
        let mut touched = std::mem::take(&mut self.touched);
        touched.clear();
        // the way goes at most `limit` steps, so no place farther than that from the unit is ever looked at: the field
        // is marked only that far (marking round every enemy on the field was half of a defense's time)
        let (x0, x1) = ((x - limit).max(0), (x + limit).min(W - f));
        let (y0, y1) = ((y - limit).max(0), (y + limit).min(H - f));
        // what a place next to an enemy costs, by where it is on the enemy: its back 0, its side 1, its front 3 (the
        // place's middle, `nx + f / 2`, by the enemy's: doubled, to stay in whole numbers); every place of the box
        // round the enemy is within `reach` of it
        for &j in goals {
            let t = &self.units[j];
            let (tf, tx, ty) = (t.fp(), t.x, t.y);
            for ny in (ty - f - reach + 1).max(y0)..=(ty + tf + reach - 1).min(y1) {
                for nx in (tx - f - reach + 1).max(x0)..=(tx + tf + reach - 1).min(x1) {
                    let c = 2 * nx + f;
                    let (back, front) = if t.side == 0 { (c <= 2 * tx, c >= 2 * (tx + tf)) } else { (c >= 2 * (tx + tf), c <= 2 * tx) };
                    let cost = if back { 0 } else if front { 3 } else { 1 };
                    let k = Grid::idx(nx, ny);
                    if aim[k] == u8::MAX {
                        touched.push(k);
                    }
                    aim[k] = aim[k].min(cost);
                }
            }
        }
        // Удержание: the ground within `HOLD` of the enemy's close fighters is held — a way that has come into it goes
        // on only closer to them, not along their line nor past them (no slipping round to their flank or their back)
        let mut hold = std::mem::take(&mut self.hold);
        if held && self.holdable(i) {
            let holders: Vec<(i32, i32, i32, i32)> =
                self.enemies_of(i).filter(|&j| self.holds(j)).map(|j| (self.units[j].x, self.units[j].y, self.units[j].fp(), self.hold_of(j))).collect();
            for (hx, hy, hf, reach) in holders {
                for ny in (hy - f - reach + 1).max(y0)..=(hy + hf + reach - 1).min(y1) {
                    for nx in (hx - f - reach + 1).max(x0)..=(hx + hf + reach - 1).min(x1) {
                        let d = rect_dist(nx, ny, f, hx, hy, hf);
                        if d <= reach {
                            let k = Grid::idx(nx, ny);
                            if hold[k] == u8::MAX {
                                touched.push(k);
                            }
                            hold[k] = hold[k].min(d as u8);
                        }
                    }
                }
            }
        }
        let mut best: Option<(i32, (i32, i32))> = None;
        first[Grid::idx(x, y)] = (x, y);
        touched.push(Grid::idx(x, y));
        let mut queue = std::mem::take(&mut self.ways);
        queue.clear();
        queue.push_back((x, y, 0));
        while let Some((cx, cy, depth)) = queue.pop_front() {
            // nothing farther can beat what is found
            if depth >= limit || best.is_some_and(|b| depth + 1 >= b.0) {
                break;
            }
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                // a place already reached, or already found shut (it stays shut for this way)
                if nx < 0 || ny < 0 || nx + f > W || ny + f > H || first[Grid::idx(nx, ny)].0 != -1 {
                    continue;
                }
                let held = hold[Grid::idx(cx, cy)];
                if held != u8::MAX && hold[Grid::idx(nx, ny)] >= held {
                    continue; // in held ground a way only closes in
                }
                touched.push(Grid::idx(nx, ny));
                if !self.grid.can_place(side, size, nx, ny) {
                    first[Grid::idx(nx, ny)] = (-2, -2);
                    continue;
                }
                let step = if depth == 0 { (nx, ny) } else { first[Grid::idx(cx, cy)] };
                first[Grid::idx(nx, ny)] = step;
                let c = aim[Grid::idx(nx, ny)];
                if c != u8::MAX {
                    let total = depth + 1 + c as i32;
                    if best.is_none_or(|b| total < b.0) {
                        best = Some((total, step));
                    }
                    continue; // a place to fight from: no need to go through it
                }
                queue.push_back((nx, ny, depth + 1));
            }
        }
        for &k in &touched {
            aim[k] = u8::MAX;
            hold[k] = u8::MAX;
            first[k] = (-1, -1);
        }
        self.aim = aim;
        self.hold = hold;
        self.first = first;
        self.touched = touched;
        self.ways = queue;
        best.map(|b| b.1)
    }

    /// Expects the unit already lifted off the grid.
    pub(super) fn move_to(&mut self, i: usize, x: i32, y: i32) {
        let (side, size) = (self.units[i].side, self.units[i].t.size);
        self.units[i].x = x;
        self.units[i].y = y;
        self.grid.add(side, size, x, y);
        self.ev(Event::Move { u: i, x, y });
        // walked into the enemy's web: stuck, no farther this round (and it tears free instead of its next blow)
        if self.on_enemy(i, &self.web) {
            self.units[i].glued_until = self.units[i].glued_until.max(self.round);
        }
        // stepped into the earthquake's crack: it climbs out next round (the wing set leaps it)
        let side = self.units[i].side;
        if !self.units[i].t.has(Trait::Flyer) && !self.has_set(side, Element::Wing) && self.cells_of(i).any(|c| self.rift[c]) {
            self.units[i].stuck_until = self.round;
        }
        // waded into a frontier's water: no farther this round (the flyers over it)
        if !self.units[i].t.has(Trait::Flyer) && self.cells_of(i).any(|c| self.grid.land[c] == WATER) {
            self.units[i].stuck_until = self.round;
        }
        // Якорь: an enemy on foot that steps beside a rooted anchor is held there for the round
        if !self.units[i].t.has(Trait::Flyer) && self.anchored[1 - side as usize % 2] {
            let held = self.live.iter().any(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Anchor) && self.dist(i, k) <= 1);
            if held {
                self.units[i].stuck_until = self.units[i].stuck_until.max(self.round);
            }
        }
        // Трясина: in the nest set's slime the enemy sinks and walks no farther this round
        if !self.units[i].t.has(Trait::Flyer) && self.has_set(1 - side % 2, Element::Nest) && self.on_ground(i, GOO) {
            self.units[i].stuck_until = self.round;
        }
    }
}
