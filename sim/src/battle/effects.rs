//! What blows and the field do beside the numbers: budding, corrosion, short circuits, fire, the bombs and
//! the storms, volts and bounces, the dash and the roll, knockback and the bowl, the ground's and the
//! weather's rounds, a kill and what follows it.

use super::*;

impl Battle {
    /// What a wound does to a body that lives through it: a budding one splits.
    pub(super) fn wounded(&mut self, t: usize) {
        let u = &self.units[t];
        if !u.present() {
            return;
        }
        if u.t.has(Trait::Buds) && !u.budded && u.hp >= 2 {
            let half = self.units[t].hp / 2;
            if self.bud(t, half) {
                self.units[t].hp -= half;
            }
        }
    }

    /// Почкование: a bud with `hp` steps out beside the body; neither buds again. False if there is no room.
    pub(super) fn bud(&mut self, t: usize, hp: i32) -> bool {
        self.units[t].budded = true;
        if hp < 1 {
            return false;
        }
        let mut bud = self.units[t].t.clone();
        bud.traits.retain(|x| *x != Trait::Buds);
        let (side, x, y) = (self.units[t].side, self.units[t].x, self.units[t].y);
        match self.spawn(side, bud, x, y) {
            Some(b) => {
                self.units[b].hp = hp;
                self.units[b].budded = true;
                self.units[b].bud = 1;
                true
            }
            None => false,
        }
    }

    /// Acid eats at the armor: a point a round at most, however many hit — a crowd of barrels wears a golem down,
    /// it does not strip it bare at once.
    pub(super) fn corrode(&mut self, t: usize) {
        if self.units[t].corroded != self.round {
            self.units[t].corroded = self.round;
            let strip = self.units[t].t.armor_type.acid_strip();
            self.units[t].armor = (self.units[t].armor - strip).max(0);
        }
    }

    /// Замыкание: acid on the windings silences the unit for 2 rounds.
    pub(super) fn short_circuit(&mut self, t: usize) {
        if self.units[t].t.has(Trait::Zamykanie) {
            self.units[t].silenced_until = self.round + 2;
        }
    }

    /// Гаснет: cold puts a Forge's firebox out for `DOUSE` rounds.
    pub(super) fn douse(&mut self, t: usize) {
        if self.units[t].t.has(Trait::Gasnet) && self.units[t].present() {
            if self.units[t].doused_until < self.round {
                self.ev(Event::Cast { u: t, kind: Cast::Douse, t });
            }
            self.units[t].doused_until = self.round + DOUSE;
        }
    }

    /// Дымовая труба: a shot of `i` at `j` with an enemy smokestack beside either of them (or `j` it) is lost one time
    /// in two; its own side sees through its smoke.
    pub(super) fn smoke_miss(&mut self, i: usize, j: usize) -> bool {
        let side = self.units[i].side;
        let stack = self.live.iter().copied().find(|&k| {
            self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Smokestack) && (self.dist(k, i) <= 1 || self.dist(k, j) <= 1)
        });
        let Some(k) = stack else { return false };
        if self.rng.die(2) != 1 {
            return false;
        }
        self.ev(Event::Cast { u: k, kind: Cast::Smoke, t: j });
        true
    }

    /// Огненная стена: `cells` of burning oil across the way from `i` to `j`, under `j`'s feet — never under `i`'s own.
    pub(super) fn fire_wall(&mut self, i: usize, j: usize, cells: u32) {
        let (ui, uj) = (&self.units[i], &self.units[j]);
        let dx = (2 * uj.x + uj.fp()) - (2 * ui.x + ui.fp());
        let dy = (2 * uj.y + uj.fp()) - (2 * ui.y + ui.fp());
        let (jx, jy, jf, side) = (uj.x, uj.y, uj.fp(), ui.side);
        let half = cells as i32 / 2;
        let line: Vec<(i32, i32)> = if dx.abs() >= dy.abs() {
            let x = if dx > 0 { jx } else { jx + jf - 1 };
            (-half..=half).map(|k| (x, jy + jf / 2 + k)).collect()
        } else {
            let y = if dy > 0 { jy } else { jy + jf - 1 };
            (-half..=half).map(|k| (jx + jf / 2 + k, y)).collect()
        };
        let own: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].side == side && self.units[k].present()).flat_map(|k| self.cells_of(k)).collect();
        for (x, y) in line {
            if !(0..W).contains(&x) || !(0..H).contains(&y) {
                continue;
            }
            let c = Grid::idx(x, y);
            if self.ground[c] != CRUST && !own.contains(&c) {
                self.ground[c] = OIL;
                self.flames[c] = self.flames[c].max(OIL_BURNS);
            }
        }
    }

    /// Калёное ядро: past `j` the ball rolls on 2 cells straight away from `i` (a wall stops it); the cells burn — not
    /// under its own — and the enemies in them are struck half of `raw` and set alight.
    pub(super) fn hot_roll(&mut self, i: usize, j: usize, raw: i32, hits: &mut Vec<Hit>) {
        let (ui, uj) = (&self.units[i], &self.units[j]);
        let dx = (2 * uj.x + uj.fp()) - (2 * ui.x + ui.fp());
        let dy = (2 * uj.y + uj.fp()) - (2 * ui.y + ui.fp());
        // straight on: along the line of the shot, a slant only when it is nearly as steep as it is long
        let sx = if dy.abs() < 2 * dx.abs() { dx.signum() } else { 0 };
        let sy = if dx.abs() < 2 * dy.abs() { dy.signum() } else { 0 };
        if sx == 0 && sy == 0 {
            return;
        }
        let (jx, jy, jf, side) = (uj.x, uj.y, uj.fp(), ui.side);
        // from the far edge of the one it hit
        let ex = if sx > 0 { jx + jf - 1 } else if sx < 0 { jx } else { jx + jf / 2 };
        let ey = if sy > 0 { jy + jf - 1 } else if sy < 0 { jy } else { jy + jf / 2 };
        self.ev(Event::Cast { u: i, kind: Cast::Hotshot, t: j });
        let mut struck = vec![j];
        for k in 1..=2 {
            let (x, y) = (ex + sx * k, ey + sy * k);
            if !(0..W).contains(&x) || !(0..H).contains(&y) {
                break;
            }
            let c = Grid::idx(x, y);
            let on = |b: &Battle, v: usize| b.units[v].present() && b.cells_of(v).any(|cv| cv == c);
            if self.live.iter().any(|&w| self.is_wall(w) && on(self, w)) {
                break;
            }
            let here: Vec<usize> = self.live.iter().copied().filter(|&v| on(self, v)).collect();
            if self.ground[c] != CRUST && !here.iter().any(|&v| self.units[v].side == side) {
                self.ground[c] = OIL;
                self.flames[c] = self.flames[c].max(OIL_BURNS);
            }
            for v in here {
                if self.units[v].side != side && !struck.contains(&v) && !self.units[v].t.has(Trait::Flyer) {
                    struck.push(v);
                    hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg: Dmg::Blunt, ignite: true, ..Default::default() });
                }
            }
        }
    }

    /// Сварка: the most damaged golem beside `i` welded up by `amount`; the sparks burn the enemies beside it, 1–4
    /// fire. Whether there was one to weld.
    pub(super) fn weld(&mut self, i: usize, amount: i32, hits: &mut Vec<Hit>) -> bool {
        let side = self.units[i].side;
        let best = self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
            .filter(|&k| self.dist(i, k) <= 1 && self.units[k].hp < self.units[k].t.hp && self.mendable(k))
            .max_by_key(|&k| (self.units[k].t.hp - self.units[k].hp, Reverse(k)));
        let Some(k) = best else { return false };
        self.ev(Event::Cast { u: i, kind: Cast::Weld, t: k });
        let heal = amount.min(self.units[k].t.hp - self.units[k].hp);
        self.units[k].hp += heal;
        self.ev(Event::Heal { u: i, t: k, amount: heal });
        let near: Vec<usize> = self.enemies_of(i).filter(|&v| !self.is_wall(v) && self.dist(v, k) <= 1).collect();
        for v in near {
            let raw = self.rng.damage(4, 0);
            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ..Default::default() });
        }
        true
    }

    /// Кран: `t`, a golem falling beside a Mechanic of its side with a crane (a catch of his left this battle), is
    /// caught and set on its feet with a quarter of its health. Whether it was.
    pub(super) fn hoisted(&mut self, t: usize) -> bool {
        let u = &self.units[t];
        if !u.alive || !u.on_field || !u.t.golem || u.t.has(Trait::Building) || self.is_wall(t) {
            return false;
        }
        let side = u.side;
        let catches = |b: &Battle, k: usize| b.units[k].t.abilities.iter().find_map(|a| if let Ability::Hoist { n } = *a { Some(n) } else { None });
        let crane = self.live.iter().copied().find(|&k| {
            k != t
                && self.units[k].side == side
                && self.units[k].present()
                && catches(self, k).is_some_and(|n| u32::from(self.units[k].hoists) < n)
                && self.dist(k, t) <= 1
        });
        let Some(k) = crane else { return false };
        self.units[k].hoists += 1;
        self.units[t].hp = (self.units[t].t.hp / 4).max(1);
        self.units[t].burn = 0;
        self.ev(Event::Cast { u: k, kind: Cast::Hoist, t });
        true
    }

    /// Бомба с фитилём: the bombs' fuses hiss; those burnt down burst — fire on whoever of the enemy stands on the cell
    /// and beside it, set alight, and the cell burns.
    pub(super) fn bombs_round(&mut self) {
        if self.bombs.is_empty() {
            return;
        }
        let round = self.round;
        let (ripe, lying): (Vec<Bomb>, Vec<Bomb>) = std::mem::take(&mut self.bombs).into_iter().partition(|b| b.at <= round);
        for b in &lying {
            self.ev(Event::Bomb { x: b.x, y: b.y, left: b.at - round });
        }
        self.bombs = lying;
        for b in ripe {
            self.ev(Event::Bomb { x: b.x, y: b.y, left: 0 });
            let victims: Vec<usize> = self
                .live
                .iter()
                .copied()
                .filter(|&v| self.units[v].side != b.side && self.units[v].present() && !self.is_wall(v))
                .filter(|&v| rect_dist(b.x, b.y, 1, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                .collect();
            for v in victims {
                let raw = self.rng.damage(b.die, b.bonus);
                self.apply(Hit { attacker: b.by, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
            }
            let c = Grid::idx(b.x, b.y);
            if self.ground[c] != CRUST {
                self.ground[c] = OIL;
                self.flames[c] = self.flames[c].max(OIL_BURNS);
            }
        }
    }

    /// Огненное ядро: its blows set alight (not while doused).
    pub(super) fn fire_core(&self, i: usize) -> bool {
        self.units[i].t.has(Trait::FireCore) && self.units[i].doused_until < self.round
    }

    /// Грозовое ядро: the one it strikes, in metal or a machine, stunned one time in three.
    pub(super) fn volt_stun(&mut self, i: usize, v: usize) -> bool {
        self.units[i].t.has(Trait::VoltCore) && (self.units[v].t.armor_type.metal() || machine(&self.units[v].t)) && self.rng.die(3) == 1
    }

    /// Грозовое ядро: the blow's lightning leaps from `v` to two enemies beside it, half.
    pub(super) fn volt_leap(&mut self, i: usize, v: usize, raw: i32, hits: &mut Vec<Hit>) {
        if !self.units[i].t.has(Trait::VoltCore) {
            return;
        }
        for w in self.beside(i, v, 2) {
            if self.is_wall(w) {
                continue;
            }
            self.ev(Event::Arc { a: v, b: w });
            hits.push(Hit { attacker: i, target: w, raw: (raw + 1) / 2, dmg: Dmg::Shock, ..Default::default() });
        }
    }

    /// Скачущее ядро: from `j` the ball bounces on to the nearest enemy within 2 cells not struck yet, `BOUNCES` times;
    /// each takes half, blunt, and catches fire.
    pub(super) fn bounce(&mut self, i: usize, j: usize, raw: i32, hits: &mut Vec<Hit>) {
        let mut struck = vec![j];
        let mut from = j;
        for _ in 0..BOUNCES {
            let next = self.enemies_of(i).filter(|&v| !struck.contains(&v) && !self.is_wall(v) && self.dist(from, v) <= 2).min_by_key(|&v| (self.dist(from, v), v));
            let Some(v) = next else { break };
            self.ev(Event::Cast { u: from, kind: Cast::Bounce, t: v });
            hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg: Dmg::Blunt, ignite: true, ..Default::default() });
            struck.push(v);
            from = v;
        }
    }

    /// Щит-купол: `i`'s shot at `j` breaks on a dome of `j`'s side within a cell of `j` — unless `i` shoots from under it.
    pub(super) fn dome_block(&mut self, i: usize, j: usize) -> bool {
        let side = self.units[i].side;
        let dome = self.live.iter().copied().find(|&k| {
            let u = &self.units[k];
            u.side != side && u.present() && u.t.has(Trait::Dome) && self.dist(k, j) <= 1 && self.dist(k, i) > 1
        });
        let Some(k) = dome else { return false };
        self.ev(Event::Cast { u: k, kind: Cast::Dome, t: i });
        true
    }

    /// Кочерга: `j` thrown into the nearest burning cell within 2 of it where there is room, and set alight; nothing
    /// burning near, the poker rakes the coals — `j`'s own cells catch.
    pub(super) fn poke(&mut self, i: usize, j: usize) {
        let u = &self.units[j];
        if u.t.has(Trait::Flyer) || u.t.has(Trait::Building) || self.rooted(j) || self.is_wall(j) {
            return;
        }
        let (side, size, x, y, f) = (u.side, u.t.size, u.x, u.y, u.fp());
        let catches = !u.t.armor_type.immune(Dmg::Fire);
        self.grid.sub(size, x, y);
        let mut best: Option<(i32, i32, i32, i32)> = None;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (nx, ny) = (x + dx, y + dy);
                if (dx, dy) == (0, 0) || nx < 0 || ny < 0 || nx + f > W || ny + f > H || !self.grid.can_place(side, size, nx, ny) {
                    continue;
                }
                let burning = (ny..ny + f).any(|yy| (nx..nx + f).any(|xx| self.flames[Grid::idx(xx, yy)] > 0));
                let key = (dx.abs().max(dy.abs()), dx.abs() + dy.abs(), nx, ny);
                if burning && best.is_none_or(|b| key < b) {
                    best = Some(key);
                }
            }
        }
        self.ev(Event::Cast { u: i, kind: Cast::Poker, t: j });
        if let Some((_, _, nx, ny)) = best {
            self.move_to(j, nx, ny);
            if catches {
                self.units[j].burn = self.units[j].burn.max(2);
            }
            return;
        }
        self.grid.add(side, size, x, y);
        let cells: Vec<usize> = self.cells_of(j).collect();
        for c in cells {
            if self.ground[c] != CRUST {
                self.flames[c] = self.flames[c].max(OIL_BURNS);
            }
        }
    }

    /// Сопла: at its goal 3 cells off or more, a dash straight at it up to `DASH` cells (to beside it at most, while
    /// there is room); the cells it leaves behind burn, its blows this round set alight, and it stands the next round.
    /// False if there is no such enemy or no room to go.
    pub(super) fn dash(&mut self, i: usize) -> bool {
        if self.rooted(i) {
            return false;
        }
        let Some((j, d)) = self.goal(i) else { return false };
        if d < 3 {
            return false;
        }
        let (ui, uj) = (&self.units[i], &self.units[j]);
        let dx = (2 * uj.x + uj.fp()) - (2 * ui.x + ui.fp());
        let dy = (2 * uj.y + uj.fp()) - (2 * ui.y + ui.fp());
        let (sx, sy) = if dx.abs() >= dy.abs() { (dx.signum(), 0) } else { (0, dy.signum()) };
        let (side, size, f, x0, y0) = (ui.side, ui.t.size, ui.fp(), ui.x, ui.y);
        let (jx, jy, jf) = (uj.x, uj.y, uj.fp());
        self.grid.sub(size, x0, y0);
        let (mut x, mut y) = (x0, y0);
        for _ in 0..DASH {
            let (nx, ny) = (x + sx, y + sy);
            if nx < 0 || ny < 0 || nx + f > W || ny + f > H || !self.grid.can_place(side, size, nx, ny) {
                break;
            }
            (x, y) = (nx, ny);
            if rect_dist(x, y, f, jx, jy, jf) <= 1 {
                break;
            }
        }
        if (x, y) == (x0, y0) {
            self.grid.add(side, size, x0, y0);
            return false;
        }
        self.ev(Event::Cast { u: i, kind: Cast::Nozzles, t: j });
        self.move_to(i, x, y);
        // the cells it left behind burn
        let now: Vec<usize> = self.cells_of(i).collect();
        for yy in y0.min(y)..y0.max(y) + f {
            for xx in x0.min(x)..x0.max(x) + f {
                let c = Grid::idx(xx, yy);
                if !now.contains(&c) && self.ground[c] != CRUST {
                    self.flames[c] = self.flames[c].max(OIL_BURNS);
                }
            }
        }
        let round = self.round;
        let u = &mut self.units[i];
        u.once |= ONCE_NOZZLES;
        u.blazing = round;
        u.stuck_until = u.stuck_until.max(round + 1);
        true
    }

    /// Колёса-жернова: a step of its roll — straight on its way (set at its goal when it has none; not begun while
    /// the goal is in reach), over small enemies there (`crush_cell`). The edge, a wall, its own or a big enemy stops
    /// it, and the way is set again; a way just set and blocked at once is walked round as anything walks. False if it
    /// does not roll this step (it steps as anything does).
    pub(super) fn roll_on(&mut self, i: usize) -> bool {
        let fresh = self.units[i].roll == (0, 0);
        if fresh {
            let Some((tj, d)) = self.goal(i) else { return false };
            if d <= self.units[i].t.range.max(1) as i32 {
                return true;
            }
            let (ui, uj) = (&self.units[i], &self.units[tj]);
            let dx = (2 * uj.x + uj.fp()) - (2 * ui.x + ui.fp());
            let dy = (2 * uj.y + uj.fp()) - (2 * ui.y + ui.fp());
            self.units[i].roll = if dx.abs() >= dy.abs() { (dx.signum(), 0) } else { (0, dy.signum()) };
        }
        let (side, size, x, y, f) = (self.units[i].side, self.units[i].t.size, self.units[i].x, self.units[i].y, self.units[i].fp());
        let (sx, sy) = self.units[i].roll;
        let (nx, ny) = (x + sx, y + sy);
        if nx < 0 || ny < 0 || nx + f > W || ny + f > H {
            self.units[i].roll = (0, 0);
            return !fresh;
        }
        self.grid.sub(size, x, y);
        if self.grid.can_place(side, size, nx, ny) {
            self.move_to(i, nx, ny);
            return true;
        }
        if self.crush_cell(i, nx, ny) {
            return true;
        }
        self.grid.add(side, size, x, y);
        self.units[i].roll = (0, 0);
        !fresh
    }

    /// Огненный смерч: once a battle, with `STORM_FIRES` fires or more within `STORM_REACH` cells of one with the fan — burning
    /// cells and burning bodies, its own too — the fires merge into a firestorm where they are (the cells go out, the
    /// bodies burn on); each goes 2 cells a round at the nearest enemy and burns every enemy beside it — 1–6 +2 fire, set
    /// alight — and the cell under it, for `STORM_ROUNDS` rounds.
    pub(super) fn storms_round(&mut self) {
        let round = self.round;
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if !u.present() || !u.t.has(Trait::Firestorm) || u.once & ONCE_STORM != 0 || u.doused_until >= round {
                continue;
            }
            let (x, y, f, side) = (u.x, u.y, u.fp(), u.side);
            let fires: Vec<usize> = (0..self.flames.len()).filter(|&c| self.flames[c] > 0 && rect_dist(x, y, f, c as i32 % W, c as i32 / W, 1) <= STORM_REACH).collect();
            let bodies: Vec<(i32, i32)> = self
                .live
                .iter()
                .copied()
                .filter(|&k| self.units[k].present() && self.units[k].burn > 0 && rect_dist(x, y, f, self.units[k].x, self.units[k].y, self.units[k].fp()) <= STORM_REACH)
                .map(|k| (self.units[k].x + self.units[k].fp() / 2, self.units[k].y + self.units[k].fp() / 2))
                .collect();
            if fires.len() + bodies.len() < STORM_FIRES {
                continue;
            }
            let at: Vec<(i32, i32)> = fires.iter().map(|&c| (c as i32 % W, c as i32 / W)).chain(bodies).collect();
            let n = at.len() as i32;
            let cx = at.iter().map(|p| p.0).sum::<i32>() / n;
            let cy = at.iter().map(|p| p.1).sum::<i32>() / n;
            for &c in &fires {
                self.flames[c] = 0;
                if self.ground[c] == OIL {
                    self.ground[c] = 0;
                }
            }
            self.units[i].once |= ONCE_STORM;
            self.ev(Event::Cast { u: i, kind: Cast::Storm, t: i });
            self.storms.push(Storm { x: cx, y: cy, left: STORM_ROUNDS, by: i, side });
        }
        if self.storms.is_empty() {
            return;
        }
        let mut storms = std::mem::take(&mut self.storms);
        for s in &mut storms {
            for _ in 0..2 {
                let near = self
                    .live
                    .iter()
                    .copied()
                    .filter(|&v| self.units[v].side != s.side && self.units[v].present() && !self.is_wall(v))
                    .map(|v| (rect_dist(s.x, s.y, 1, self.units[v].x, self.units[v].y, self.units[v].fp()), v))
                    .min();
                let Some((d, v)) = near else { break };
                if d == 0 {
                    break;
                }
                let (vx, vy, vf) = (self.units[v].x, self.units[v].y, self.units[v].fp());
                s.x += ((2 * vx + vf) - (2 * s.x + 1)).signum();
                s.y += ((2 * vy + vf) - (2 * s.y + 1)).signum();
            }
            s.left -= 1;
            self.ev(Event::Storm { x: s.x, y: s.y, left: s.left });
            let victims: Vec<usize> = self
                .live
                .iter()
                .copied()
                .filter(|&v| self.units[v].side != s.side && self.units[v].present() && !self.is_wall(v))
                .filter(|&v| rect_dist(s.x, s.y, 1, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                .collect();
            for v in victims {
                let raw = self.rng.damage(6, 2);
                self.apply(Hit { attacker: s.by, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
            }
            let c = Grid::idx(s.x, s.y);
            if self.ground[c] != CRUST {
                self.flames[c] = self.flames[c].max(1);
            }
        }
        storms.retain(|s| s.left > 0);
        self.storms = storms;
    }

    /// Котёл-бомба: `t` of `side` broken — its boiler blows up: every enemy beside it takes 1–8 +2 fire, set alight,
    /// and is thrown a cell back.
    pub(super) fn core_blast(&mut self, t: usize, side: u8) {
        let (x, y, f) = (self.units[t].x, self.units[t].y, self.units[t].fp());
        self.ev(Event::Cast { u: t, kind: Cast::CoreBlast, t });
        let victims: Vec<usize> = self
            .live
            .iter()
            .copied()
            .filter(|&v| v != t && self.units[v].side != side && self.units[v].present() && !self.is_wall(v))
            .filter(|&v| rect_dist(x, y, f, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
            .collect();
        for v in victims {
            let raw = self.rng.damage(8, 2);
            self.apply(Hit { attacker: t, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
            if self.units[v].present() && !self.rooted(v) && !self.units[v].t.has(Trait::Building) {
                self.knockback(v, t);
            }
        }
    }

    /// Бойницы: a deployed tower — shots at it do half.
    pub(super) fn loophole(&self, t: usize) -> bool {
        self.units[t].deployed && self.units[t].t.build() == Some(Build::Loopholes)
    }

    /// Отбойник: no room right behind `t` as `a` strikes it — a wall, the field's edge, a body.
    pub(super) fn pinned(&mut self, t: usize, a: usize) -> bool {
        let (ut, ua) = (&self.units[t], &self.units[a]);
        let sx = ((2 * ut.x + ut.fp()) - (2 * ua.x + ua.fp())).signum();
        let sy = ((2 * ut.y + ut.fp()) - (2 * ua.y + ua.fp())).signum();
        if sx == 0 && sy == 0 {
            return false;
        }
        let (side, size, x, y) = (ut.side, ut.t.size, ut.x, ut.y);
        self.grid.sub(size, x, y);
        let room = self.grid.can_place(side, size, x + sx, y + sy);
        self.grid.add(side, size, x, y);
        !room
    }

    pub(super) fn knockback(&mut self, t: usize, a: usize) {
        self.bowl(t, a, 0);
    }

    /// Knocked back a cell away from `a`. Кегли: one of its own standing straight behind it is crashed into — both take
    /// 1–3 — and bowled over in turn (up to `BOWL` in a row); then it takes the room there is. On spilt oil it slides a
    /// cell farther and falls.
    pub(super) fn bowl(&mut self, t: usize, a: usize, depth: u32) {
        let (ut, ua) = (&self.units[t], &self.units[a]);
        let sx = ((2 * ut.x + ut.fp()) - (2 * ua.x + ua.fp())).signum();
        let sy = ((2 * ut.y + ut.fp()) - (2 * ua.y + ua.fp())).signum();
        if sx == 0 && sy == 0 || !ut.present() {
            return;
        }
        let (size, x, y, f) = (ut.t.size, ut.x, ut.y, ut.fp());
        let slick = self.on_ground(t, OIL);
        // Кегли: the one standing straight behind it is bowled over (up to `BOWL` in a row)
        let (bx, by) = (x + sx, y + sy);
        let limit = if self.has_set(1 - self.units[t].side % 2, Element::Impact) { BOWL + 2 } else { BOWL };
        let behind = (depth < limit)
            .then(|| {
                self.live.iter().copied().find(|&v| {
                    let u = &self.units[v];
                    v != t
                        && v != a
                        && u.present()
                        && u.side == self.units[t].side
                        && !u.t.has(Trait::Unstoppable)
                        && !u.t.has(Trait::Anchor)
                        && !u.deployed
                        && !u.t.has(Trait::Wall)
                        && !u.t.has(Trait::Flyer)
                        && !self.has_set(u.side, Element::Iron)
                        && !self.has_set(u.side, Element::Shell)
                        && u.t.size <= size + 1
                        && rect_dist(bx, by, f, u.x, u.y, u.fp()) == 0
                })
            })
            .flatten();
        if let Some(v) = behind {
            self.ev(Event::Bump { a: t, b: v });
            for (k, other) in [(t, v), (v, t)] {
                let raw = self.rng.damage(3, 0);
                let d = self.calc(k, raw, Dmg::Blunt, false);
                self.units[k].hp -= d;
                self.ev(Event::Hit { a: other, t: k, dmg: d });
            }
            for k in [t, v] {
                if self.units[k].alive && self.units[k].hp <= 0 {
                    self.kill(k);
                }
            }
            if self.units[v].present() {
                self.bowl(v, t, depth + 1);
            }
        }
        if self.units[t].present() && self.push(t, sx, sy) && slick && self.units[t].present() {
            // on spilt oil it slides on and falls
            self.push(t, sx, sy);
            if !self.units[t].t.has(Trait::Unstoppable) {
                self.units[t].stunned = true;
                self.ev(Event::Stun { t });
            }
        }
    }

    /// A step `(sx, sy)` for `t` if there is room (straight on, else the nearer of the two sides of it).
    pub(super) fn push(&mut self, t: usize, sx: i32, sy: i32) -> bool {
        if self.rooted(t) {
            return false; // the anchored, the deployed, the unstoppable: nothing moves them
        }
        let (side, size, x, y) = (self.units[t].side, self.units[t].t.size, self.units[t].x, self.units[t].y);
        self.grid.sub(size, x, y);
        for (cx, cy) in [(x + sx, y + sy), (x + sx, y), (x, y + sy)] {
            if (cx, cy) != (x, y) && self.grid.can_place(side, size, cx, cy) {
                self.move_to(t, cx, cy);
                self.ev(Event::Knockback { t });
                return true;
            }
        }
        self.grid.add(side, size, x, y);
        false
    }

    /// Whether side `side` has the set of element `e`.
    pub fn has_set(&self, side: u8, e: Element) -> bool {
        self.sets[side as usize % 2] & e.bit() != 0
    }

    pub fn on_ground(&self, i: usize, kind: u8) -> bool {
        self.cells_of(i).any(|c| self.ground[c] == kind)
    }

    /// Ростовой щит: `j` stands right behind a tower shield of its own, the shield between it and the shooter `i`.
    pub(super) fn covered(&self, i: usize, j: usize) -> bool {
        let cx = |k: usize| 2 * self.units[k].x + self.units[k].fp();
        let side = self.units[j].side;
        self.live.iter().copied().any(|k| {
            let u = &self.units[k];
            k != j
                && u.side == side
                && u.present()
                && u.t.has(Trait::TowerShield)
                && self.dist(j, k) <= 1
                && (cx(k) - cx(i)).abs() < (cx(j) - cx(i)).abs()
        })
    }

    /// Ночь: what a shooter sees from afar — a body that burns, one that glows, one standing in burning oil.
    pub(super) fn lit(&self, j: usize) -> bool {
        let u = &self.units[j];
        u.burn > 0 || u.t.has(Trait::Glow) || self.cells_of(j).any(|c| self.flames[c] > 0)
    }

    /// Пал: burning oil poured under `t` (not on a crust).
    pub(super) fn blaze(&mut self, t: usize) {
        let cells: Vec<usize> = self.cells_of(t).filter(|&c| self.ground[c] != CRUST).collect();
        for c in cells {
            self.ground[c] = OIL;
            self.flames[c] = self.flames[c].max(OIL_BURNS);
        }
    }

    /// The oil under `t` catches fire.
    pub(super) fn ignite(&mut self, t: usize) {
        let cells: Vec<usize> = self.cells_of(t).filter(|&c| self.ground[c] == OIL && self.flames[c] == 0).collect();
        for c in cells {
            self.flames[c] = OIL_BURNS;
        }
    }

    /// A jolt of `raw` into `t` standing in slime runs through the slime round it (`SURGE_REACH` cells): everyone else
    /// standing in it — its own and the enemy's, not those in the air — takes half, as lightning.
    pub(super) fn surge(&mut self, t: usize, raw: i32, a: usize) {
        let start: Vec<usize> = self.cells_of(t).filter(|&c| self.ground[c] == GOO).collect();
        if start.is_empty() {
            return;
        }
        let mut seen = vec![false; self.ground.len()];
        let walled = self.walled();
        let mut queue: VecDeque<(usize, u32)> = VecDeque::new();
        for c in start {
            seen[c] = true;
            queue.push_back((c, 0));
        }
        // Громовая сеть: the volt set's jolts run two cells farther
        let reach = if a < self.units.len() && self.has_set(self.units[a].side, Element::Volt) { SURGE_REACH + 2 } else { SURGE_REACH };
        while let Some((c, depth)) = queue.pop_front() {
            if depth >= reach {
                continue;
            }
            let (cx, cy) = ((c as i32) % W, (c as i32) / W);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= W || ny >= H {
                    continue;
                }
                let k = Grid::idx(nx, ny);
                if self.ground[k] == GOO && !seen[k] && !walled[k] {
                    seen[k] = true;
                    queue.push_back((k, depth + 1));
                }
            }
        }
        // the Inventor grounds his own: while he stands, a jolt through slime spares his side; a lightning rod is spared
        // (reckoned once a side, not once a body in the slime)
        let grounded = [0u8, 1].map(|side| self.has_set(side, Element::Volt) || self.live.iter().any(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Tesla)));
        let victims: Vec<usize> = self.live.iter().copied()
            .filter(|&v| v != t && self.units[v].present() && self.cells_of(v).any(|c| seen[c]))
            .filter(|&v| !self.units[v].t.has(Trait::Flyer) && !self.is_wall(v))
            .filter(|&v| !self.units[v].t.has(Trait::Grounded) && !grounded[self.units[v].side as usize % 2])
            .collect();
        if victims.is_empty() {
            return;
        }
        self.ev(Event::Surge { t });
        let part = (raw + 1) / 2;
        for v in victims {
            let d = self.calc(v, part, Dmg::Shock, false);
            self.units[v].hp -= d;
            self.ev(Event::Hit { a, t: v, dmg: d });
            if self.units[v].hp <= 0 {
                self.kill(v);
            }
        }
    }

    /// The ground at the end of a round: a burning body on oil sets it alight; those standing in the fire catch it;
    /// the fire runs on along the oil, and burnt-out oil is gone.
    pub(super) fn ground_round(&mut self) {
        for i in 0..self.units.len() {
            if self.units[i].present() && self.units[i].burn > 0 {
                if self.on_ground(i, OIL) {
                    self.ignite(i);
                }
                let wet: Vec<usize> = self.cells_of(i).filter(|&c| self.ground[c] == GOO).collect();
                for c in wet {
                    self.ground[c] = CRUST;
                }
            }
        }
        self.scavenge();
        if !self.flames.iter().any(|&f| f > 0) {
            return;
        }
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.present() && !u.t.has(Trait::Flyer) && !u.t.armor_type.immune(Dmg::Fire) && !self.has_set(u.side, Element::Fire) && self.cells_of(i).any(|c| self.flames[c] > 0) {
                self.units[i].burn = self.units[i].burn.max(2);
            }
        }
        let mut next = vec![];
        let walled = self.walled();
        for c in 0..self.flames.len() {
            if self.flames[c] == 0 {
                continue;
            }
            let (cx, cy) = ((c as i32) % W, (c as i32) / W);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if (0..W).contains(&nx) && (0..H).contains(&ny) {
                    let k = Grid::idx(nx, ny);
                    if self.ground[k] == OIL && self.flames[k] == 0 && !walled[k] {
                        next.push(k);
                    }
                }
            }
        }
        for c in 0..self.flames.len() {
            if self.flames[c] > 0 {
                self.flames[c] -= 1;
                if self.flames[c] == 0 {
                    self.ground[c] = 0;
                }
            }
        }
        for k in next {
            self.flames[k] = OIL_BURNS;
        }
    }

    /// The cells walls stand on: fire and a jolt stop at them.
    pub(super) fn walled(&self) -> Vec<bool> {
        let mut w = vec![false; self.ground.len()];
        for i in 0..self.units.len() {
            if self.units[i].present() && self.is_wall(i) {
                for c in self.cells_of(i) {
                    w[c] = true;
                }
            }
        }
        w
    }

    /// Those standing in the patch of `kind` under `t` (within `reach` cells of it through that ground), `t` too.
    pub(super) fn spread(&self, t: usize, kind: u8, reach: u32) -> Vec<usize> {
        let mut seen = vec![false; self.ground.len()];
        let mut queue: VecDeque<(usize, u32)> = VecDeque::new();
        for c in self.cells_of(t).filter(|&c| self.ground[c] == kind) {
            seen[c] = true;
            queue.push_back((c, 0));
        }
        while let Some((c, depth)) = queue.pop_front() {
            if depth >= reach {
                continue;
            }
            let (cx, cy) = ((c as i32) % W, (c as i32) / W);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if (0..W).contains(&nx) && (0..H).contains(&ny) {
                    let k = Grid::idx(nx, ny);
                    if self.ground[k] == kind && !seen[k] {
                        seen[k] = true;
                        queue.push_back((k, depth + 1));
                    }
                }
            }
        }
        self.live.iter().copied().filter(|&v| self.units[v].present() && !self.units[v].t.has(Trait::Flyer) && self.cells_of(v).any(|c| seen[c])).collect()
    }

    /// What the oil gives two leaders: the Maniac standing in it pulls scrap out of it — a plate bolted on his golem
    /// nearest to him (up to `SCRAP_MAX` a battle); the Devourer standing in it drinks it — `OIL_DRINK` health a cell.
    /// The oil they took is gone.
    pub(super) fn scavenge(&mut self) {
        for i in 0..self.units.len() {
            if !self.units[i].present() {
                continue;
            }
            let oil: Vec<usize> = self.cells_of(i).filter(|&c| self.ground[c] == OIL && self.flames[c] == 0).collect();
            if oil.is_empty() {
                continue;
            }
            if self.units[i].t.has(Trait::Trophies) && self.units[i].laid < SCRAP_MAX {
                let side = self.units[i].side;
                let golem = self.live.iter().copied()
                    .filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.golem && self.dist(i, k) <= 3)
                    .min_by_key(|&k| (self.dist(i, k), k));
                if let Some(g) = golem {
                    self.ground[oil[0]] = 0;
                    self.units[i].laid += 1;
                    self.units[g].plates += 1;
                    self.ev(Event::Cast { u: i, kind: Cast::Trophy, t: g });
                }
            }
            if self.units[i].t.has(Trait::Grows) && self.units[i].t.has(Trait::Leader) && self.units[i].hp < self.units[i].t.hp {
                for &c in &oil {
                    self.ground[c] = 0;
                }
                let heal = (OIL_DRINK * oil.len() as i32).min(self.units[i].t.hp - self.units[i].hp);
                self.units[i].hp += heal;
                self.units[i].last_meal = self.round;
                self.ev(Event::Heal { u: i, t: i, amount: heal });
            }
        }
    }

    /// The sky's and the earth's doing at the end of a round.
    pub(super) fn weather_round(&mut self) {
        match self.weather {
            Weather::Storm => {
                for _ in 0..STRIKES {
                    self.strike();
                }
            }
            Weather::Quake if self.round.is_multiple_of(QUAKE_EVERY) && self.rifts < RIFTS => self.quake(),
            _ => {}
        }
    }

    /// Гроза: lightning from the sky on one of those on the field, the big and the iron ones far likelier: 1–8, as
    /// lightning (and through the slime round it). The defense: on the buildings too.
    pub(super) fn strike(&mut self) {
        let cands: Vec<(usize, u32)> = self.live.iter().copied()
            .filter(|&i| self.units[i].present() && (self.units[i].t.is_army() || self.is_wall(i) || (self.endless && self.units[i].t.has(Trait::Building))))
            .map(|i| {
                let t = &self.units[i].t;
                let w = 1 + t.size + if t.armor_type.metal() { 6 } else { 0 };
                (i, if t.has(Trait::Grounded) { w * 3 } else { w })
            })
            .collect();
        let total: u32 = cands.iter().map(|c| c.1).sum();
        if total == 0 {
            return;
        }
        let mut roll = self.rng.die(total);
        let Some(&(t, _)) = cands.iter().find(|c| {
            if roll <= c.1 {
                true
            } else {
                roll -= c.1;
                false
            }
        }) else {
            return;
        };
        let raw = self.rng.damage(8, 0);
        let d = if self.units[t].t.has(Trait::Grounded) { 0 } else { self.calc(t, raw, Dmg::Shock, false) };
        self.ev(Event::Strike { t });
        self.units[t].hp -= d;
        self.ev(Event::Nature { t, dmg: d });
        self.surge(t, raw, t);
        if self.units[t].alive && self.units[t].hp <= 0 {
            self.kill(t);
        }
    }

    /// Землетрясение: the ground splits along a column across the middle of the field: those standing on it fall in —
    /// 1–6, stunned — and the crack stays: whoever steps into it climbs out only the next round.
    pub(super) fn quake(&mut self) {
        let x = ZONE - 6 + self.rng.die((W - 2 * (ZONE - 6)) as u32) as i32 - 1;
        self.rifts += 1;
        for y in 0..H {
            self.rift[Grid::idx(x, y)] = true;
        }
        self.ev(Event::Rift { x });
        let fallen: Vec<usize> = (0..self.units.len())
            .filter(|&i| {
                let u = &self.units[i];
                u.present() && !u.t.has(Trait::Flyer) && u.x <= x && x < u.x + u.fp()
            })
            .collect();
        for v in fallen {
            let raw = self.rng.damage(6, 0);
            let d = self.calc(v, raw, Dmg::Blunt, false);
            self.units[v].hp -= d;
            self.ev(Event::Nature { t: v, dmg: d });
            if self.units[v].hp <= 0 {
                self.kill(v);
            } else if !self.units[v].t.has(Trait::Unstoppable) {
                self.units[v].stunned = true;
                self.units[v].stuck_until = self.round + 1;
                self.ev(Event::Stun { t: v });
            }
        }
    }

    /// The killer eats («Пожирание») and the Devourer grows.
    pub(super) fn on_kill(&mut self, a: usize) {
        if !self.units[a].present() {
            return;
        }
        self.credit(a);
        // Кровавая чаша: a kill mends its own beside it
        if self.units[a].t.has(Trait::Chalice) {
            self.chalice(a, self.units[a].side);
        }
        // Сапоги скорохода, awoken: a kill gives a new run-up
        if self.units[a].t.has(Trait::Awake { a: Artifact::Sapogi }) {
            self.units[a].charged = false;
        }
        // the Devourer has already eaten it in `kill` (whatever falls beside it is its meal, its own kill too)
        if !(self.units[a].t.has(Trait::Grows) && self.units[a].t.has(Trait::Leader)) {
            self.eat(a);
        }
    }

    /// A meal: the killer eats («Пожирание» heals a quarter), the Devourer is fed and grows on every second one —
    /// twice, or thrice with its third stage.
    /// The stage the Devourer `a` grows to: the second, the third with Третья ступень (his own, or his swarm's).
    pub(super) fn top_stage(&self, a: usize) -> u32 {
        let third = self.units[a].t.has(Trait::ThirdStage) || (self.units[a].t.has(Trait::Grows) && self.side_level(self.units[a].side, Trait::ThirdStage) > 0);
        if third { 3 } else { 2 }
    }

    /// Whether the Devourer `a` has grown as far as he grows (the defense's stomach: his meals go to his swarm then).
    pub fn grown_full(&self, a: usize) -> bool {
        self.units[a].t.has(Trait::Grows) && self.units[a].growth >= self.top_stage(a)
    }

    pub(super) fn eat(&mut self, a: usize) {
        let round = self.round;
        let third = self.top_stage(a) == 3;
        let mend = self.mendable(a);
        let u = &mut self.units[a];
        u.last_meal = round;
        if u.t.has(Trait::Devour) && mend {
            u.hp = (u.hp + (u.t.hp / 4).max(1)).min(u.t.hp);
        }
        u.meals += 1;
        let (side, lead) = ((u.side % 2) as usize, u.t.has(Trait::Leader));
        // the third stage: grows on every meal, not every second, and one stage further (Сытый рой: not at all)
        let (stages, every) = if third { (3, 1) } else { (2, 2) };
        let stunted = self.stunted[side];
        if lead {
            self.tally[side].meals += 1;
        }
        let u = &mut self.units[a];
        if u.t.has(Trait::Grows) && u.t.has(Trait::Leader) && !stunted && u.meals.is_multiple_of(every) && u.growth < stages {
            u.growth += 1;
            let gain = u.t.hp / 2;
            u.t.hp += gain;
            u.hp += gain;
            self.swell(a);
        }
    }

    /// The Devourer grown to his second stage takes up more ground: 3×3 cells (`DEVOURER_BIG`) once there is room —
    /// spreading from where he stands (he tries again every round till there is).
    pub(super) fn swell(&mut self, a: usize) {
        let u = &self.units[a];
        if !u.present() || u.growth < 2 || u.t.size >= DEVOURER_BIG || !u.t.has(Trait::Grows) || !u.t.has(Trait::Leader) {
            return;
        }
        let (side, size, x, y) = (u.side, u.t.size, u.x, u.y);
        let grow = footprint(DEVOURER_BIG) - footprint(size);
        self.grid.sub(size, x, y);
        let mut spots = vec![];
        for dy in -grow..=0 {
            for dx in -grow..=0 {
                spots.push((dx.abs() + dy.abs(), x + dx, y + dy));
            }
        }
        spots.sort();
        match spots.into_iter().find(|&(_, nx, ny)| self.grid.can_place(side, DEVOURER_BIG, nx, ny)) {
            Some((_, nx, ny)) => {
                self.units[a].t.size = DEVOURER_BIG;
                self.units[a].x = nx;
                self.units[a].y = ny;
                self.grid.add(side, DEVOURER_BIG, nx, ny);
                self.ev(Event::Move { u: a, x: nx, y: ny });
            }
            None => self.grid.add(side, size, x, y),
        }
    }

    pub(super) fn kill(&mut self, t: usize) {
        let u = &self.units[t];
        if !u.alive {
            return;
        }
        let (size, x, y, side, on) = (u.t.size, u.x, u.y, u.side, u.on_field);
        if u.on_field {
            self.lift(t);
        }
        self.units[t].alive = false;
        self.ev(Event::Kill { t });
        // Котёл-бомба: a golem with the boiler-bomb for its core blows up as it breaks
        if on && self.units[t].t.has(Trait::BombCore) {
            self.core_blast(t, side);
        }
        if on && self.units[t].t.is_army() {
            self.leaders_paths_on_a_death(t, side, x, y);
        }
        // Жадная топка: an enemy falling burning (or burnt) within 2 cells of a greedy firebox feeds it
        if on && (self.units[t].burn > 0 || self.units[t].last_dmg == Some(Dmg::Fire)) {
            let round = self.round;
            let feed = self
                .live
                .iter()
                .copied()
                .filter(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Greedy) && self.units[k].doused_until < round)
                .filter(|&k| self.dist(k, t) <= 2)
                .min_by_key(|&k| (self.dist(k, t), k));
            if let Some(k) = feed {
                self.units[k].furnace = (self.units[k].furnace + 1).min(9);
                self.ev(Event::Cast { u: k, kind: Cast::Gulp, t });
            }
        }
        // Знамя: the army's fallen count toward its awakening; Кровавая чаша, awoken: one of its own falling mends
        // those beside it
        if on && self.units[t].t.is_army() {
            if self.bannered[side as usize % 2] {
                self.note(side, Artifact::Znamya, 1);
            }
            if self.units[t].t.has(Trait::Awake { a: Artifact::Chasha }) {
                self.chalice(t, side);
            }
        }
        if self.units[t].t.has(Trait::Martyr) && on {
            let flock: Vec<usize> = self.live.iter().copied().filter(|&k| k != t && self.units[k].side == side && self.units[k].present() && self.dist(t, k) <= 2).collect();
            if !flock.is_empty() {
                self.ev(Event::Cast { u: t, kind: Cast::Martyr, t });
            }
            for k in flock {
                self.units[k].zeal += 1;
                let amount = 3.min(self.units[k].t.hp - self.units[k].hp);
                if amount > 0 && self.mendable(k) {
                    self.units[k].hp += amount;
                    self.ev(Event::Heal { u: t, t: k, amount });
                }
            }
        }
        if self.units[t].t.is_army() {
            self.banner_check(side);
        }
        // what it leaves on the ground: a broken machine spills its oil, a fallen body of the swarm its slime
        if on && self.units[t].t.is_army() {
            let oil = machine(&self.units[t].t);
            let f = footprint(size);
            for yy in y.max(0)..(y + f).min(H) {
                for xx in x.max(0)..(x + f).min(W) {
                    let c = Grid::idx(xx, yy);
                    if oil {
                        self.ground[c] = OIL;
                    } else if self.ground[c] == 0 {
                        self.ground[c] = if self.units[t].t.has(Trait::DryChitin) { CRUST } else { GOO };
                    }
                }
            }
        }
        // the Devourer falls with a meal inside: it bursts out of him, dazed
        if let Some(v) = self.units[t].belly.take() {
            if self.units[v].alive {
                let (vs, vside) = (self.units[v].t.size, self.units[v].side);
                self.units[v].inside = None;
                match self.free_spot_near(vside, vs, x, y, 3) {
                    Some((nx, ny)) => {
                        self.units[v].x = nx;
                        self.units[v].y = ny;
                        self.units[v].on_field = true;
                        self.units[v].stunned = true;
                        self.grid.add(vside, vs, nx, ny);
                        self.ev(Event::Burst { t: v });
                    }
                    None => self.kill(v),
                }
            }
        }
        // a barrel bursts with acid on the enemies adjacent
        if let Some(die) = self.units[t].t.traits.iter().find_map(|x| if let Trait::BurstAcid { die } = x { Some(*die) } else { None }) {
            // on the enemies beside it only: a whole breed that bursts (a mutation) must not eat its own crowd
            let near: Vec<usize> = self.enemies_of(t).filter(|&k| self.dist(k, t) <= 1).collect();
            for k in near {
                let raw = self.rng.damage(die, 0);
                // a splash: it burns, but does not eat at the armor — that is the barrel's spit (a whole swarm that
                // bursts stripped every golem bare)
                let d = self.calc(k, raw, Dmg::Acid, false);
                self.short_circuit(k);
                self.units[k].hp -= d;
                self.ev(Event::Hit { a: t, t: k, dmg: d });
                if self.units[k].hp <= 0 {
                    self.kill(k);
                }
            }
        }
        // a honey body floods its cells and the cells round them
        if self.units[t].t.has(Trait::Honey) {
            let f = footprint(size);
            for yy in (y - 1).max(0)..(y + f + 1).min(H) {
                for xx in (x - 1).max(0)..(x + f + 1).min(W) {
                    self.honey[Grid::idx(xx, yy)] = side as i8;
                }
            }
        }
        // every third midge body that falls crumbles into a cloud, unless it burnt
        let lv = self.units[t].t.level(Trait::Midges);
        if lv > 0 && self.units[t].burn == 0 {
            let c = &mut self.clouds[side as usize % 2];
            *c += 1;
            if c.is_multiple_of(4u32.saturating_sub(lv).max(1)) {
                self.spawn(side, crate::data::unit("moshkara"), x, y);
            }
        }
        // an enemy that falls beside the Devourer is its meal: the swarm brings a machine down, the beast eats it (the
        // killer's own meal is counted in on_kill; the Devourer does not eat its own swarm)
        if self.units[t].t.is_army() && self.units[t].inside.is_none() {
            self.trophy(t);
            let eaters: Vec<usize> = self.live.iter().copied()
                .filter(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader))
                // Подношение: what his swarm kills within two cells of him is brought to him
                .filter(|&k| self.dist(k, t) <= 1 + self.side_level(self.units[k].side, Trait::Tribute).min(1) as i32)
                .collect();
            for k in eaters {
                self.ev(Event::Cast { u: k, kind: Cast::Devour, t });
                self.eaten[self.units[k].side as usize % 2].push(t);
                self.units[t].spent = true;
                self.eat(k);
            }
        }
        // Мясной мешок: fallen near its side's Devourer, it is his meal — two meals, healed by all its health
        if on && self.units[t].t.has(Trait::Larder) {
            let dev = self.live.iter().copied().find(|&k| {
                let u = &self.units[k];
                u.side == side && u.present() && u.t.has(Trait::Grows) && u.t.has(Trait::Leader) && self.dist(k, t) <= LARDER_EAT
            });
            if let Some(k) = dev {
                self.ev(Event::Cast { u: k, kind: Cast::Devour, t });
                self.units[t].spent = true;
                self.eat(k);
                self.eat(k);
                let full = self.units[t].t.hp;
                self.units[k].hp = (self.units[k].hp + full).min(self.units[k].t.hp);
            }
        }
        // Носитель: it bursts — every enemy within two cells infected, and 1–4 acid
        if on && self.units[t].t.has(Trait::Carrier) {
            self.ev(Event::Cast { u: t, kind: Cast::Contagion, t });
            let near: Vec<usize> = self.live.iter().copied().filter(|&v| self.units[v].side != side && self.units[v].present() && self.units[v].t.is_army() && self.dist(t, v) <= 2).collect();
            for v in near {
                self.infect(v, side);
                let raw = self.rng.damage(4, 0);
                self.apply(Hit { attacker: t, target: v, raw, dmg: Dmg::Acid, ..Default::default() });
            }
        }
        // Каменный дождь: an Architect's wall falls on the enemies beside it
        if self.units[t].t.has(Trait::Wall) && self.live.iter().map(|&k| &self.units[k]).any(|u| u.side == side && u.present() && u.t.has(Trait::Rubble)) {
            self.ev(Event::Cast { u: t, kind: Cast::Quake, t });
            let near: Vec<usize> =
                self.enemies_of(t).filter(|&v| rect_dist(x, y, 1, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1).collect();
            for v in near {
                let raw = self.rng.damage(6, 0);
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
        // a cloud and a ghost leave nothing behind
        if self.units[t].t.has(Trait::Cloud) || self.units[t].t.has(Trait::Ghost) {
            self.units[t].on_field = false;
        }
        // a mimic swarm takes up the weapon of a machine it sees fall
        self.take_apart(t);
        // a viviparous body lets out one larva of its own side, every third that falls; at the mutation's second level
        // (Кровь от крови) the larva is born with the body's habits
        let lv = self.units[t].t.level(Trait::Viviparous);
        if lv > 0 {
            let b = &mut self.births[side as usize % 2];
            *b += 1;
            if b.is_multiple_of(3) && self.room(side) {
                let mut larva = self.larva(side);
                if lv >= 2 {
                    larva.traits = self.units[t].t.traits.clone();
                }
                // Месть выводка (the graft): it hatches beside the one who killed the body — among the shooters too
                let killer = self.units[t].slain_by.filter(|&k| self.units[t].t.has(Trait::Avenge) && self.units[k].present() && self.units[k].side != side);
                let (lx, ly) = killer.map_or((x, y), |k| (self.units[k].x, self.units[k].y));
                self.spawn(side, larva, lx, ly);
            }
        }
        // Коконы (the web's second level): an enemy that falls caught in the swarm's web is wrapped, a larva hatches
        if self.units[t].t.is_army() && on {
            let caught = self.cells_of(t).map(|c| self.web[c]).find(|&w| w != -1 && w != side as i8);
            if let Some(w) = caught {
                let ws = w as u8;
                if self.side_level_any(ws, Trait::Spinner) >= 2 && self.room(ws) {
                    let larva = self.larva(ws);
                    self.spawn(ws, larva, x, y);
                }
            }
        }
        // a hooked enemy rises for the puppeteers: larvae work its body, a quarter of its health left (it falls apart in
        // two rounds — not at the mutation's third level — and only then do the larvae come out)
        if let Some(by) = self.units[t].hooked.or(self.units[t].infected) {
            let lv = self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == by && u.present()).map(|u| u.t.level(Trait::Puppeteer)).max().unwrap_or(0);
            let t_ = &self.units[t].t;
            if lv > 0 && t_.is_army() && !t_.has(Trait::Puppet) && !t_.has(Trait::Leader) && !t_.has(Trait::Boss) && on && self.room(by) {
                let mut hull = self.units[t].t.clone();
                hull.traits.push(Trait::Puppet);
                // larvae work the body and its weapon; its tricks too only at the mutation's second level (Своё оружие)
                if lv < 2 {
                    hull.abilities.clear();
                }
                let quarter = (hull.hp / 4).max(1);
                if let Some(p) = self.spawn(by, hull, x, y) {
                    self.units[p].hp = quarter;
                    self.units[p].infected = Some(by);
                    return;
                }
            }
        }
        // larvae hatch from an infected body: two; at the parasitoid's second level they carry its venom, at the third
        // they come out adult — bodies of the swarm
        if let Some(by) = self.units[t].infected {
            let lv = self.side_level_any(by, Trait::Infects);
            let adult = if lv >= 3 {
                self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == by && u.alive && u.t.has(Trait::Infects) && !u.t.has(Trait::Leader)).map(|u| u.t.clone()).next()
            } else {
                None
            };
            // (Чумной двор: twice as many)
            for _ in 0..if self.yard[(by % 2) as usize] { 4 } else { 2 } {
                if !self.room(by) {
                    break;
                }
                let mut larva = adult.clone().unwrap_or_else(|| self.larva(by));
                if lv >= 2 && !larva.traits.iter().any(|x| matches!(x, Trait::Venom { .. })) {
                    larva.traits.push(Trait::Venom { die: 3 });
                }
                if self.spawn(by, larva, x, y).is_some() {
                    self.tally[(by % 2) as usize].plague_larvae += 1;
                }
            }
            // Вспышка (the carriers' third level): the sickness leaps from the fallen to all its own beside it
            if self.side_level_any(by, Trait::Carriers) >= 3 {
                let near: Vec<usize> = self.live.iter().copied()
                    .filter(|&v| self.units[v].side == side && self.units[v].present() && self.units[v].t.is_army() && self.units[v].infected.is_none())
                    .filter(|&v| rect_dist(x, y, footprint(size), self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                    .collect();
                for v in near {
                    if self.infect(v, by) {
                        self.ev(Event::Cast { u: t, kind: Cast::Contagion, t: v });
                    }
                }
            }
            // Трупный яд (the rot's third level): it rots where it falls — its own beside it are poisoned
            if self.side_level_any(by, Trait::Rot) >= 3 {
                let near: Vec<usize> = self.live.iter().copied()
                    .filter(|&v| self.units[v].side == side && self.units[v].present() && self.units[v].t.is_army() && !self.units[v].t.has(Trait::PoisonImmune))
                    .filter(|&v| rect_dist(x, y, footprint(size), self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                    .collect();
                for v in near {
                    self.units[v].poison += self.rng.die(4) as i32;
                }
            }
        }
        // Желудок роя: a body of the Devourer's falls — he takes its life
        let lv = 2 * self.units[t].t.level(Trait::Stomach) as i32;
        if lv > 0 {
            if let Some(d) = self.live.iter().copied().find(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader)) {
                let amount = lv.min(self.units[d].t.hp - self.units[d].hp);
                if amount > 0 {
                    self.units[d].hp += amount;
                    self.ev(Event::Heal { u: t, t: d, amount });
                }
            }
        }
        // Споры: falling, it bursts with spores — enemies beside it are infected; at the second level (Слепящая пыль)
        // the dust blinds them for a round; at the third (Ядовитые споры) it poisons them, 1–4
        let lv = self.units[t].t.level(Trait::Spores);
        if lv > 0 {
            // Споровый ветер (the graft): the spores carry to 2 cells
            let reach = 1 + i32::from(self.units[t].t.has(Trait::SporeWind));
            let near: Vec<usize> = self.live.iter().copied()
                .filter(|&v| self.units[v].side != side && self.units[v].present() && self.units[v].t.is_army())
                .filter(|&v| rect_dist(x, y, footprint(size), self.units[v].x, self.units[v].y, self.units[v].fp()) <= reach)
                .collect();
            let round = self.round;
            for v in near {
                if self.units[v].infected.is_none() && self.infect(v, side) {
                    self.ev(Event::Cast { u: t, kind: Cast::Contagion, t: v });
                }
                if lv >= 2 && self.units[v].blind_until < round + 1 {
                    self.units[v].blind_until = round + 1;
                    self.ev(Event::Blind { t: v });
                }
                if lv >= 3 && !self.units[v].t.has(Trait::PoisonImmune) {
                    self.units[v].poison += self.rng.die(4) as i32;
                }
            }
        }
        // Восставшие: every third body that falls rises once, with half its health; at the second level (Костяной
        // панцирь) in a shell of bone, past fear; at the third (Костяной взрыв) a risen one, falling again, bursts with
        // bone shards on the enemies beside it
        let lv = self.units[t].t.level(Trait::Undying);
        if lv > 0 && !self.units[t].t.has(Trait::Husk) && self.units[t].burn == 0 {
            let r = &mut self.risen[side as usize % 2];
            *r += 1;
            if r.is_multiple_of(3) {
                let mut husk = self.units[t].t.clone();
                husk.traits.push(Trait::Husk);
                if lv >= 2 {
                    husk.armor += 2;
                    husk.armor_type = crate::model::ArmorType::Bone;
                    husk.traits.push(Trait::Mindless);
                }
                let half = (husk.hp / 2).max(1);
                if let Some(h) = self.spawn(side, husk, x, y) {
                    self.units[h].hp = half;
                }
            }
        }
        if self.units[t].t.has(Trait::Husk) && self.units[t].t.level(Trait::Undying) >= 3 && on {
            let near: Vec<usize> = self.enemies_of(t).filter(|&v| rect_dist(x, y, footprint(size), self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1).collect();
            for v in near {
                let raw = self.rng.damage(4, 0);
                let dd = self.calc(v, raw, Dmg::Pierce, false);
                self.units[v].hp -= dd;
                self.ev(Event::Hit { a: t, t: v, dmg: dd });
                if self.units[v].hp <= 0 {
                    self.kill(v);
                }
            }
        }
        // Собирается снова: a skeleton not burnt, not broken by a blunt blow, not eaten, gets up once with all its health,
        // dazed
        let u = &self.units[t];
        if u.t.has(Trait::Reassemble) && !u.t.has(Trait::Husk) && !u.spent && on && u.burn == 0 && !matches!(u.last_dmg, Some(Dmg::Fire | Dmg::Blunt)) {
            let mut bones = self.units[t].t.clone();
            bones.traits.push(Trait::Husk);
            if let Some(b) = self.spawn(side, bones, x, y) {
                self.units[b].stunned = true;
                self.units[t].spent = true;
            }
        }
        // the Necromancer falls: those he raised fall apart
        if self.units[t].t.has_ability(|a| matches!(a, Ability::Raise { .. })) {
            let raised: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Raised)).collect();
            for k in raised {
                self.kill(k);
            }
        }
        // a swarm without its leader panics
        if self.units[t].t.has(Trait::Leader) {
            let panicking: Vec<usize> = self.live.iter().copied()
                .filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Staya))
                .collect();
            for k in panicking {
                self.fear_check(k, 9);
            }
        }
    }
}
