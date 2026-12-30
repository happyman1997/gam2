//! The lull's sortie: the squad, its odds, the event's options and what each does to the base.

use super::*;

impl Defense {
    // ---------------------------------------------------------------- the sortie

    /// The golems a sortie can send (members): on the field, the leader never.
    pub fn squad_golems(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.bt.units.len())
            .filter(|&u| self.bt.units[u].present())
            .filter_map(|u| self.member_of.get(u).copied().flatten())
            .filter(|&m| !self.run.is_leader(&self.run.army[m]) && self.run.army[m].t.golem)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The swarm's hatched bodies on the field.
    pub(super) fn swarm_bodies(&self) -> Vec<usize> {
        let osob = data::osob().name;
        (0..self.bt.units.len())
            .filter(|&u| {
                let v = &self.bt.units[u];
                v.side == 0 && v.present() && self.member_of[u].is_none() && v.t.is_army() && v.t.name == osob
            })
            .collect()
    }

    /// Whether there is anyone to send out at all.
    pub(super) fn squad_free(&self) -> bool {
        match self.run.class {
            Class::Foundry => !self.squad_golems().is_empty(),
            Class::Swarm => !self.swarm_bodies().is_empty(),
        }
    }

    /// Whether a squad can go: the Foundry's — one to three golems that can (`squad_golems`), each once; the swarm's —
    /// a brood of 1–3 steps, bodies on the field to make it.
    pub fn squad_ok(&self, golems: &[usize], brood: u8) -> bool {
        match self.run.class {
            Class::Foundry => {
                let can = self.squad_golems();
                (1..=3).contains(&golems.len()) && golems.iter().enumerate().all(|(i, g)| can.contains(g) && !golems[..i].contains(g))
            }
            Class::Swarm => (1..=3).contains(&brood) && !self.swarm_bodies().is_empty(),
        }
    }

    /// The odds (percent) of a sortie's own way and of its fight with this squad: `sortie_base` and `sortie_per` a
    /// golem (three at most; the swarm — a step of its brood).
    pub fn sortie_odds(&self, golems: &[usize], brood: u8) -> u8 {
        let l = data::defense().lull;
        let steps = match self.run.class {
            Class::Foundry => golems.len().min(3) as u32,
            Class::Swarm => brood.clamp(1, 3) as u32,
        };
        (l.sortie_base + l.sortie_per * steps).min(95) as u8
    }

    /// The bodies of the field a squad is: the Foundry's golems, the swarm's brood (a tenth, a fifth, a third of its
    /// bodies, at least one).
    pub(super) fn squad_units(&self, golems: &[usize], brood: u8) -> Vec<usize> {
        match self.run.class {
            Class::Foundry => (0..self.bt.units.len()).filter(|&u| self.bt.units[u].present() && self.member_of[u].is_some_and(|m| golems.contains(&m))).collect(),
            Class::Swarm => {
                let all = self.swarm_bodies();
                let n = (all.len() / [10, 5, 3][brood.clamp(1, 3) as usize - 1]).max(1);
                all.into_iter().take(n).collect()
            }
        }
    }

    /// How many bodies a brood of `brood` steps is now (the swarm).
    pub fn brood_size(&self, brood: u8) -> usize {
        self.squad_units(&[], brood).len()
    }

    /// The squad's own way (`sortie.way.<key>` in the game): the Foundry's — the kind most of its golems are (a guard
    /// breaks the gate, a forge burns through, a gun shoots from afar, a sage finds the path, a mechanic picks the
    /// lock); the swarm's — what its body is (wings over the rubble, a leap, acid, or numbers).
    pub fn sortie_way(&self, golems: &[usize]) -> String {
        match self.run.class {
            Class::Foundry => {
                let kinds: Vec<&str> = golems.iter().filter_map(|&m| self.run.army.get(m)).map(|m| data::unit_key(&m.t.name).unwrap_or("golem")).collect();
                CASTABLE
                    .iter()
                    .copied()
                    .filter(|k| kinds.contains(k))
                    .max_by_key(|k| (kinds.iter().filter(|x| *x == k).count(), std::cmp::Reverse(CASTABLE.iter().position(|c| c == k))))
                    .unwrap_or("golem")
                    .to_string()
            }
            Class::Swarm => {
                let m = Member { id: u32::MAX, t: data::osob(), broken: false, mods: vec![], levels: vec![], core: String::new() };
                let b = self.run.body(&m);
                let way = if b.has(Trait::Flyer) {
                    "wing"
                } else if b.has(Trait::Leap) {
                    "leap"
                } else if b.has(Trait::AcidBlood) || b.has(Trait::Spitter) || b.traits.iter().any(|t| matches!(t, Trait::Venom { .. } | Trait::BurstAcid { .. })) {
                    "acid"
                } else {
                    "mass"
                };
                way.to_string()
            }
        }
    }

    /// A sortie's options with this squad: its event's own (the ambush — the squad's fight: at the odds the currency
    /// and a find, or the squad lost) and, last, the squad's own way — an artifact at the odds, or the squad lost.
    pub fn sortie_options(&self, golems: &[usize], brood: u8) -> Vec<Vec<Effect>> {
        let Some(ev) = self.lull.as_ref().and_then(|l| l.sortie).and_then(|id| data::events().get(id)) else { return vec![] };
        let p = self.sortie_odds(golems, brood);
        let fight = Effect::Chance(p, vec![Effect::Money(10 + self.broken as i32 / 2), Effect::Find], vec![Effect::Lost]);
        let mut v: Vec<Vec<Effect>> = ev.options.iter().map(|fx| fx.iter().map(|e| if *e == Effect::Fight { fight.clone() } else { e.clone() }).collect()).collect();
        v.push(vec![Effect::Chance(p, vec![Effect::Artifact], vec![Effect::Lost])]);
        v
    }

    /// Whether a sortie's option can be taken with this squad: it can go, the currency there (the worst its chance can
    /// ask), what it raises, wakes or lifts there.
    pub fn sortie_can(&self, option: usize, golems: &[usize], brood: u8) -> bool {
        if !self.squad_ok(golems, brood) || self.lull.as_ref().is_none_or(|l| l.sortie_done.is_some()) {
            return false;
        }
        let opts = self.sortie_options(golems, brood);
        let Some(fx) = opts.get(option) else { return false };
        self.run.money >= Run::cost(fx) && fx.iter().all(|e| matches!(e, Effect::Give | Effect::Hurt(_) | Effect::Lost | Effect::Repair | Effect::Feast(_)) || self.run.effect_can(e))
    }

    pub(super) fn sortie(&mut self, option: usize, golems: &[usize], brood: u8) -> bool {
        let Some(id) = self.lull.as_ref().and_then(|l| l.sortie) else { return false };
        if !self.sortie_can(option, golems, brood) {
            return false;
        }
        let fx = self.sortie_options(golems, brood).swap_remove(option);
        let key = data::events()[id].key.clone();
        if !self.run.seen.contains(&key) {
            self.run.seen.push(key);
        }
        let mut squad = self.squad_units(golems, brood);
        let mut out = EventOut::default();
        for e in &fx {
            self.effect(e, &mut out, &mut squad);
        }
        self.refit_all();
        if let Some(l) = &mut self.lull {
            l.sortie_done = Some((option, out));
        }
        true
    }

    /// A sortie's effect in the defense: the army's (the squad hurt, given, lost; bodies joining; a feast; the growth,
    /// a find to choose) on the field, the rest by the run.
    pub(super) fn effect(&mut self, e: &Effect, out: &mut EventOut, squad: &mut Vec<usize>) {
        match e {
            Effect::Money(n) if *n > 0 => self.pay(*n as f32, Src::Lull),
            Effect::Money(n) => self.run.money = (self.run.money + n).max(0),
            // a golem broken is hauled back as any broken one; the swarm's are dead
            Effect::Hurt(n) => match self.run.class {
                Class::Foundry => {
                    for _ in 0..*n {
                        let Some(u) = self.pick_golem(squad) else { break };
                        squad.retain(|&x| x != u);
                        self.bt.withdraw(u);
                        out.hurt += 1;
                    }
                }
                Class::Swarm => {
                    let k = (self.swarm_bodies().len() / 10).max(3) * *n as usize;
                    out.hurt += self.lose_bodies(k, squad);
                }
            },
            Effect::Give => match self.run.class {
                Class::Foundry => {
                    if let Some(u) = self.pick_golem(squad) {
                        squad.retain(|&x| x != u);
                        self.lose_golem(u);
                        out.lost += 1;
                    }
                }
                Class::Swarm => {
                    let k = (self.swarm_bodies().len() / 5).max(5);
                    out.lost += self.lose_bodies(k, squad);
                }
            },
            Effect::Lost => match self.run.class {
                Class::Foundry => {
                    for u in std::mem::take(squad) {
                        if self.bt.units[u].present() && self.member_of[u].is_some() {
                            self.lose_golem(u);
                            out.lost += 1;
                        }
                    }
                }
                Class::Swarm => {
                    let k = squad.len();
                    out.lost += self.lose_bodies(k, squad);
                }
            },
            Effect::Feast(n) => {
                self.run.effect(e, out);
                if self.run.class == Class::Swarm {
                    self.feast += n;
                }
            }
            Effect::Repair => self.rest_army(),
            Effect::Grow => {
                if !self.growth.is_empty() {
                    self.grow_more += 1;
                    out.rewards.push(Reward::Growth(vec![]));
                } else {
                    self.growth = self.run.growth_offer();
                    if self.growth.is_empty() {
                        self.pay(10.0, Src::Lull);
                    } else {
                        out.rewards.push(Reward::Growth(self.growth.clone()));
                    }
                }
            }
            Effect::Find => {
                let f = self.run.find(3, true);
                if f.is_empty() {
                    self.pay(10.0, Src::Lull);
                } else {
                    self.finds = f.clone();
                    out.rewards.push(Reward::Find(f));
                }
            }
            // (the squad's fight: `sortie_options` makes it a chance)
            Effect::Fight => {}
            Effect::Chance(p, good, bad) => {
                let lucky = self.run.roll(100) < *p as usize;
                out.lucky = Some(lucky);
                for e in if lucky { good } else { bad } {
                    self.effect(e, out, squad);
                }
            }
            Effect::Recruit | Effect::Ally(_) => {
                let before = self.run.army.len();
                self.run.effect(e, out);
                let core = self.core();
                for m in before..self.run.army.len() {
                    self.come_out_or_wait(m, core);
                }
            }
            _ => self.run.effect(e, out),
        }
    }

    /// A golem for a sortie's loss: of the squad first, else another (the leader never).
    pub(super) fn pick_golem(&self, squad: &[usize]) -> Option<usize> {
        let golem = |u: usize| self.bt.units[u].present() && self.member_of[u].is_some_and(|m| !self.run.is_leader(&self.run.army[m]));
        squad.iter().copied().find(|&u| golem(u)).or_else(|| (0..self.bt.units.len()).find(|&u| golem(u)))
    }

    /// `k` bodies of the swarm gone off the field (of the squad first): how many.
    pub(super) fn lose_bodies(&mut self, k: usize, squad: &mut Vec<usize>) -> u32 {
        let mut pick: Vec<usize> = vec![];
        squad.retain(|&u| {
            if pick.len() < k && self.bt.units[u].present() {
                pick.push(u);
                false
            } else {
                true
            }
        });
        for u in self.swarm_bodies() {
            if pick.len() >= k {
                break;
            }
            if !pick.contains(&u) {
                pick.push(u);
            }
        }
        for &u in &pick {
            self.bt.withdraw(u);
            self.seen[u] = false;
        }
        self.stats.lost += pick.len() as u32;
        pick.len() as u32
    }

    /// A golem of the field gone for good (a sortie's): off the field, out of the army.
    pub(super) fn lose_golem(&mut self, u: usize) {
        let Some(m) = self.member_of[u] else { return };
        self.bt.withdraw(u);
        self.seen[u] = false;
        self.member_of[u] = None;
        self.run.army.remove(m);
        for x in self.member_of.iter_mut().flatten() {
            if *x > m {
                *x -= 1;
            }
        }
        self.returning.retain(|r| r.0 != m);
        for r in &mut self.returning {
            if r.0 > m {
                r.0 -= 1;
            }
        }
        self.kept = self.kept.filter(|k| k.0 != m).map(|(a, g, e)| (if a > m { a - 1 } else { a }, g, e));
        self.stats.lost += 1;
    }
}
