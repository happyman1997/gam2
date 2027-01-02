//! The field from outside the round: who fits where, who comes on and is lifted off, hurt, mended,
//! stunned or set burning by the defense; the points a side holds; the ghosts melted, those gone let go.

use super::*;

impl Battle {
    // ---------------------------------------------------------------- the defense's hands on the battle

    /// Whether a body of `size` of `side` fits at `(x, y)`.
    pub fn fits(&self, side: u8, size: u32, x: i32, y: i32) -> bool {
        self.grid.can_place(side, size, x, y)
    }

    /// Whether a building of `size` goes at `(x, y)`: no one and nothing stands on its cells.
    pub fn fits_building(&self, size: u32, x: i32, y: i32) -> bool {
        self.grid.can_build(size, x, y)
    }

    /// A unit's cells freed (it has fallen, left, been taken off): a building's layer or the bodies'.
    pub(super) fn lift(&mut self, t: usize) {
        let (size, x, y) = (self.units[t].t.size, self.units[t].x, self.units[t].y);
        if self.units[t].t.has(Trait::Building) || self.gate(t) {
            self.grid.sub_block(size, x, y);
        } else {
            self.grid.sub(size, x, y);
        }
    }

    /// Створки: a golem deployed as a gate — on the buildings' layer: its own walk through it, the enemy does not.
    pub(super) fn gate(&self, t: usize) -> bool {
        self.units[t].deployed && self.units[t].t.build() == Some(Build::Gates)
    }

    /// Whether nothing moves `j` (no knockback, pull, throw, swap): the unstoppable, one rooted by its anchor, a golem
    /// deployed.
    pub(super) fn rooted(&self, j: usize) -> bool {
        let u = &self.units[j];
        u.t.has(Trait::Unstoppable) || u.t.has(Trait::Anchor) || u.deployed
    }

    /// Whether `i` walks no more: rooted by its anchor once an enemy came beside it, or deployed.
    pub(super) fn planted(&mut self, i: usize) -> bool {
        if self.units[i].t.has(Trait::Anchor) && !self.units[i].rooted {
            let side = self.units[i].side;
            self.units[i].rooted = self.live.iter().any(|&k| self.units[k].side != side && self.units[k].present() && self.dist(i, k) <= 1);
        }
        self.units[i].rooted || self.units[i].deployed
    }

    /// A body put on the field mid-battle (a building, a golem cast, a body hatched), as close to `(x, y)` as there is
    /// room within `radius`; its index, or None without room. A building wants its cells empty.
    pub fn arrive(&mut self, side: u8, t: Template, x: i32, y: i32, radius: i32) -> Option<usize> {
        let spot = if t.has(Trait::Building) {
            let mut best: Option<(i32, i32, i32)> = None;
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let d = dx * dx + dy * dy;
                    if self.grid.can_build(t.size, x + dx, y + dy) && best.is_none_or(|b| d < b.0) {
                        best = Some((d, x + dx, y + dy));
                    }
                }
            }
            best.map(|b| (b.1, b.2))
        } else {
            self.free_spot_near(side, t.size, x, y, radius)
        };
        let (nx, ny) = spot?;
        let id = self.place(side, t, nx, ny);
        self.ev(Event::Summon { u: id });
        Some(id)
    }

    /// A wave comes onto the field from `side`'s own edge: its shooters and leaders at the very edge, the line in front
    /// of them, the rows from the middle outwards. The indexes of those that found room.
    pub fn enter(&mut self, side: u8, army: &[Template]) -> Vec<usize> {
        self.enter_in(side, army, None)
    }

    /// The same, the army coming in at rows `band` (its first row and how many) only, the middle of it first — the
    /// defense's wedge: the whole wave at one point of the line.
    pub fn enter_in(&mut self, side: u8, army: &[Template], band: Option<(i32, i32)>) -> Vec<usize> {
        let mut order: Vec<usize> = (0..army.len()).collect();
        order.sort_by_key(|&i| (Reverse(role(&army[i])), Reverse(army[i].armor * 4 + army[i].hp), army[i].name.clone()));
        let mut out = vec![];
        for i in order {
            let t = &army[i];
            let f = footprint(t.size);
            let cols: Vec<i32> = (0..ZONE).map(|k| if side == 0 { k } else { W - f - k }).collect();
            let (lo, hi) = band.map_or((0, H), |(y0, n)| (y0.max(0), (y0 + n).min(H)));
            let mid = (lo + hi - f) / 2;
            let mut rows = vec![mid];
            for k in 1..H {
                for y in [mid - k, mid + k] {
                    if y >= lo && y + f <= hi {
                        rows.push(y);
                    }
                }
            }
            let spot = cols.iter().find_map(|&x| rows.iter().find(|&&y| self.grid.can_place(side, t.size, x, y)).map(|&y| (x, y)));
            if let Some((x, y)) = spot {
                let id = self.place(side, t.clone(), x, y);
                self.units[id].src = Some(i);
                self.ev(Event::Summon { u: id });
                out.push(id);
            }
        }
        out
    }

    /// `raw` damage of `dmg` into `t` with no blow behind it (a building's fire, a burst): through its armor; it may
    /// kill. The damage done.
    pub fn hurt(&mut self, t: usize, raw: i32, dmg: Dmg) -> i32 {
        if !self.units[t].present() {
            return 0;
        }
        let d = self.calc(t, raw, dmg, false);
        self.units[t].hp -= d;
        self.ev(Event::Nature { t, dmg: d });
        if self.units[t].alive && self.units[t].hp <= 0 {
            self.kill(t);
        }
        d
    }

    /// The same, done by `a` (a building's deed): it counts toward what `a` has dealt.
    pub fn hurt_by(&mut self, a: usize, t: usize, raw: i32, dmg: Dmg) -> i32 {
        let d = self.hurt(t, raw, dmg);
        if let Some(x) = self.dealt.get_mut(a) {
            *x += d.max(0);
        }
        d
    }

    /// `t` mended by `amount` (by `u`), up to its health; what it took.
    pub fn mend(&mut self, u: usize, t: usize, amount: i32) -> i32 {
        if !self.units[t].present() {
            return 0;
        }
        let a = amount.min(self.units[t].t.hp - self.units[t].hp).max(0);
        if a > 0 {
            self.units[t].hp += a;
            self.ev(Event::Heal { u, t, amount: a });
        }
        a
    }

    /// `t` set burning for `rounds` (the fire-proof burn for one).
    pub fn set_burning(&mut self, t: usize, rounds: u32) {
        if self.units[t].present() {
            self.units[t].burn = self.units[t].burn.max(rounds);
        }
    }

    /// `t` stunned: it skips its next attack (not the unstoppable).
    pub fn stun(&mut self, t: usize) {
        if self.units[t].present() && !self.units[t].t.has(Trait::Unstoppable) && !self.units[t].stunned {
            self.units[t].stunned = true;
            self.ev(Event::Stun { t });
        }
    }

    /// `t`'s body changed mid-battle (a module bought, a mutation taken): its health and armor move by what the new
    /// body has more or less, the damage it has taken stays.
    pub fn refit(&mut self, t: usize, mut body: Template) {
        let u = &mut self.units[t];
        // an augment the battle gave stays on the new body
        if u.augmented {
            body.abilities = body.abilities.into_iter().map(|a| a.level_up()).collect();
        }
        let (dhp, darmor) = (body.hp - u.t.hp, body.armor - u.t.armor);
        u.hp = (u.hp + dhp).max(1);
        u.armor = (u.armor + darmor).max(0);
        let key = morale_key(&body);
        u.t = body;
        if key {
            if let Err(at) = self.keys.binary_search(&t) {
                self.keys.insert(at, t);
            }
        }
    }

    /// The points a side's army holds on the field (`body_points`; its leader is free).
    pub fn points_of(&self, side: u8) -> u32 {
        self.live
            .iter()
            .map(|&k| &self.units[k])
            // (a leader's own caste is over the limit)
            .filter(|u| u.side == side && u.present() && u.t.is_army() && !u.t.has(Trait::Leader) && !u.t.has(Trait::Thrall) && !u.t.has(Trait::Kept))
            .map(|u| body_points(&u.t))
            .sum()
    }

    /// Whether a side has room under its limit for one more small body (always, with no limit); it takes it.
    pub(super) fn room(&mut self, side: u8) -> bool {
        let s = side as usize % 2;
        match self.cap[s] {
            None => true,
            Some(c) if self.held[s] < c => {
                self.held[s] += 1;
                true
            }
            Some(_) => false,
        }
    }

    /// The mirage melts as its battle is over (the defense: a wave broken, the field clear): the ghosts leave the field.
    pub fn melt_ghosts(&mut self) {
        let ghosts: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].present() && self.units[k].t.has(Trait::Ghost)).collect();
        for k in ghosts {
            self.kill(k);
        }
        // the captured come to themselves and walk off (Захват, the drum's turncoats), the puppets fall apart (Крепкие
        // нити hold them to the end of the battle, not past it): no corpse, nothing paid again. The defense's late
        // waves are a rank up and up — kept, they piled into an army past any limit (a swarm's drum took 50 waves)
        let thralls: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].present() && (self.units[k].t.has(Trait::Thrall) || self.units[k].t.has(Trait::Puppet))).collect();
        for k in thralls {
            self.lift(k);
            self.units[k].on_field = false;
            self.units[k].alive = false;
            self.ev(Event::Left { t: k });
        }
    }

    /// The endless battle (the defense): who left the field alive and is not coming back — ran off it, was taken off
    /// it (`withdraw`), went over to the other side — is let go, out of the living, so that the rounds do not go over
    /// them for ever (a defense's swarm had thousands of the fled by wave 35). One swallowed whole is still inside
    /// someone and stays.
    pub fn let_go(&mut self) {
        for i in 0..self.live.len() {
            let u = &mut self.units[self.live[i]];
            if u.alive && !u.on_field && u.inside.is_none() {
                u.alive = false;
            }
        }
    }

    /// `t` taken off the field without dying (a golem hauled back to the foundry): its place is free.
    pub fn withdraw(&mut self, t: usize) {
        if self.units[t].present() {
            self.lift(t);
            self.units[t].on_field = false;
        }
    }
}
