//! The round: its phases in order, the battle's end and the exhaustion of a long one.

use super::*;

impl Battle {
    // ---------------------------------------------------------------- the round
    pub fn run(&mut self) -> Outcome {
        loop {
            if let Some(o) = self.step() {
                return o;
            }
        }
    }

    /// One round; `Some` when the battle is over.
    pub fn step(&mut self) -> Option<Outcome> {
        self.round += 1;
        for u in &mut self.units {
            u.hp_round = u.hp;
        }
        let mut live = std::mem::take(&mut self.live);
        live.retain(|&j| {
            let u = &self.units[j];
            if !u.alive {
                let gone = &mut self.gone[(u.side % 2) as usize];
                for &x in &u.t.traits {
                    let lv = u.t.level(x);
                    match gone.iter_mut().find(|(t, _)| *t == x) {
                        Some(g) => g.1 = g.1.max(lv),
                        None => gone.push((x, lv)),
                    }
                }
            }
            u.alive
        });
        self.live = live;
        self.keys = self.live.iter().copied().filter(|&k| morale_key(&self.units[k].t)).collect();
        self.ev(Event::Round(self.round));
        if self.round > MAX_ROUNDS && !self.endless {
            return Some(self.outcome(None));
        }
        if !self.endless {
            self.exhaustion();
        }
        if let Some(o) = self.check_end() {
            return Some(o);
        }
        if self.first_round() {
            self.battle_begins();
        }
        self.held = [0, 1].map(|s| if self.cap[s].is_some() { self.points_of(s as u8) } else { 0 });
        self.movement();
        self.fear();
        self.turn_over();
        self.attacks();
        self.turn_over();
        if let Some(o) = self.check_end() {
            return Some(o);
        }
        self.persistent();
        self.turn_over();
        self.fade_ghosts();
        self.check_end()
    }

    /// A ghost a pair of bodies at most, the round long, not only as the mirage makes them: as the bodies with the
    /// mirage fall, the ghosts past half of those left melt, the newest first.
    pub(super) fn fade_ghosts(&mut self) {
        let ghosts: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].present() && self.units[k].t.has(Trait::Ghost)).collect();
        if ghosts.is_empty() {
            return;
        }
        for s in 0..2u8 {
            let bodies = self.live.iter().filter(|&&k| self.units[k].side % 2 == s && self.units[k].present() && self.units[k].t.has(Trait::Mirage)).count();
            let mine: Vec<usize> = ghosts.iter().copied().filter(|&k| self.units[k].side % 2 == s).collect();
            for &k in mine.iter().rev().take(mine.len().saturating_sub(bodies.div_ceil(2))) {
                self.kill(k);
            }
        }
    }

    pub(super) fn outcome(&self, winner: Option<u8>) -> Outcome {
        let mut left = [0f32; 2];
        let mut total = [0f32; 2];
        for u in self.units.iter().filter(|u| u.t.is_army()) {
            total[u.side as usize] += u.t.hp as f32;
            if u.alive {
                left[u.side as usize] += u.hp.max(0) as f32;
            }
        }
        Outcome {
            winner,
            rounds: self.round,
            hp_left: [left[0] / total[0].max(1.0), left[1] / total[1].max(1.0)],
        }
    }

    pub(super) fn check_end(&self) -> Option<Outcome> {
        if self.endless {
            return None;
        }
        let mut present = [0; 2];
        // a midge cloud, a ghost, a puppet are no army: a side of them alone has lost
        for u in self.units.iter().filter(|u| u.t.is_army()) {
            if u.present() {
                present[u.side as usize] += 1;
            }
        }
        match (present[0], present[1]) {
            (0, 0) => Some(self.outcome(None)),
            (0, _) => Some(self.outcome(Some(1))),
            (_, 0) => Some(self.outcome(Some(0))),
            _ => None,
        }
    }

    /// From round 50: everyone takes growing damage past armor.
    pub(super) fn exhaustion(&mut self) {
        if self.round < EXHAUSTION_FROM {
            return;
        }
        let d = (self.round - EXHAUSTION_FROM + 1) as i32;
        for i in 0..self.units.len() {
            if self.units[i].present() {
                self.units[i].hp -= d;
                if self.units[i].hp <= 0 {
                    self.kill(i);
                }
            }
        }
    }
}
