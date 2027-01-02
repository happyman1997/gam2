//! The lasting effects of the round's end: banners and morale, the sides' levels of a trait, confusion,
//! feeding and infection, larvae, the habits and phases of the leaders, the tesla, the contagion.

use super::*;

impl Battle {
    // ---------------------------------------------------------------- lasting effects
    pub(super) fn persistent(&mut self) {
        for s in 0..2u8 {
            self.plague_up[s as usize] = self.live.iter().any(|&k| self.units[k].side == s && self.units[k].present() && self.units[k].t.has(Trait::Contagion));
        }
        self.tesla();
        self.ground_round();
        for i in 0..self.units.len() {
            if self.units[i].belly.is_some() {
                self.digest(i);
            }
        }
        self.bombs_round();
        self.storms_round();
        self.lasting();
        self.contagion();
        self.metamorph();
        self.weather_round();
        self.phases();
        self.habits();
    }

    /// Знамя: half the side's army fallen — its banner rises once: the rest mended a quarter, their fear gone.
    pub(super) fn banner_check(&mut self, side: u8) {
        let s = side as usize % 2;
        if self.banner[s] || !self.bannered[s] || self.army0[s] == 0 {
            return;
        }
        // the bearer may have fallen: another picks the banner up
        let Some(b) = self.live.iter().copied().find(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.is_army()) else {
            return;
        };
        let standing = self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side && u.present() && u.t.is_army()).count();
        if standing * 2 > self.army0[s] {
            return;
        }
        self.banner[s] = true;
        self.ev(Event::Banner { u: b });
        for k in 0..self.units.len() {
            let mend = self.mendable(k);
            let u = &mut self.units[k];
            if u.side == side && u.alive && u.on_field && u.t.is_army() {
                if mend {
                    u.hp = (u.hp + u.t.hp / 4).min(u.t.hp);
                }
                u.fleeing = false;
            }
        }
    }

    /// The habits that go off at the round's end: a body that mends itself, the bell ringing.
    /// How strong a habit is on `side`: its highest level on a body standing there.
    pub(super) fn side_level(&self, side: u8, x: Trait) -> u32 {
        self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side && u.present()).map(|u| u.t.level(x)).max().unwrap_or(0)
    }

    /// Вязкий мёд (the honey's second level): an enemy standing in the swarm's honey wades — a step a round at most.
    /// (It stood fast once: the defense's battle never ends, the honey of its fallen never dries, and a wave come into
    /// it stood where it came for hundreds of rounds, only its front fighting — the defense neither fell nor broke it.)
    pub(super) fn mired(&self, i: usize) -> bool {
        if self.units[i].t.has(Trait::Unstoppable) || self.units[i].t.has(Trait::Flyer) {
            return false;
        }
        let side = self.units[i].side as i8;
        self.cells_of(i).any(|c| {
            let h = self.honey[c];
            h != -1 && h != side && self.side_level_any(h as u8, Trait::Honey) >= 2
        })
    }

    /// The sickness of `by`'s side takes `v` — not the dead (`Trait::Undead`). Whether it took.
    /// Матёрый: a seasoned mind holds — the swarm's mind tricks (the muddle, the chirr) take a body of a wave's rank
    /// only one time in its rank and one; whether it shrugs this one off. Every such trick goes by the swarm's bites or
    /// by its bodies round the enemy — hundreds of them late — and the late waves hardly struck at all.
    pub(super) fn steady(&mut self, t: usize) -> bool {
        let r = self.units[t].t.level(Trait::Seasoned);
        r > 0 && self.rng.die(r + 1) != 1
    }

    /// Whether `t` can be muddled: not the undead, and not one that has just come to itself — a mind muddled one round is
    /// clear the next (muddled every round, a late wave never struck the swarm: four hundred bites a round, one in three
    /// muddling, left no enemy a clear round).
    pub(super) fn clear_headed(&self, t: usize) -> bool {
        let m = self.units[t].muddled;
        !self.units[t].t.has(Trait::Undead) && (m == 0 || m < self.round)
    }

    /// `t` muddled the coming round (the defense's psi spire): it strikes its own. Not the undead, not one just come to
    /// itself.
    pub fn muddle(&mut self, t: usize) {
        if self.units[t].present() && self.clear_headed(t) && !self.steady(t) {
            self.befuddle(t);
        }
    }

    /// `t` muddled till the next round (counted for the other side, once a muddle).
    pub(super) fn befuddle(&mut self, t: usize) {
        if self.units[t].muddled <= self.round {
            self.tally[(1 - self.units[t].side % 2) as usize].muddled += 1;
        }
        self.units[t].muddled = self.units[t].muddled.max(self.round + 1);
    }

    /// A kill counted to `a` (and to its side's trials: its buildings'; the leader's the defense counts).
    pub(super) fn credit(&mut self, a: usize) {
        self.units[a].kills += 1;
        let s = (self.units[a].side % 2) as usize;
        if self.units[a].t.has(Trait::Building) {
            self.tally[s].building_kills += 1;
        }
    }

    /// The Devourer `a` eats (the defense's stomach brings him a corpse): fed, healed by his devouring, grown.
    pub fn feed(&mut self, a: usize) {
        self.eat(a);
    }

    /// Пир (the defense, the Devourer's stomach): body `e` eats corpse `k` where it lies and grows a stage, as the
    /// Devourer does — `gain` health more (healed by as much) and +2 to its blow (`growth`). The corpse is gone: it
    /// rises no more, no necromancer has it.
    pub fn feast_on(&mut self, e: usize, k: usize, gain: i32) {
        self.units[k].spent = true;
        self.units[k].on_field = false;
        self.ev(Event::Cast { u: e, kind: Cast::Devour, t: k });
        let u = &mut self.units[e];
        u.t.hp += gain;
        u.hp += gain;
        u.growth += 1;
    }

    /// Пир: the Devourer `d` eats corpse `k` where it lies — a meal of his own (healed, grown every second one). The
    /// corpse is gone as any eaten at the feast.
    pub fn devour_corpse(&mut self, d: usize, k: usize) {
        self.units[k].spent = true;
        self.units[k].on_field = false;
        self.ev(Event::Cast { u: d, kind: Cast::Devour, t: k });
        self.eat(d);
    }

    /// `v` infected by side `by` (not the undead — Мёртвое гниёт: but for the Plague's, while she stands; against the
    /// Graveyard alone her sickness took nothing, and the bot fell at whatever wave it came, 11 to 40); whether it took.
    pub fn infect(&mut self, v: usize, by: u8) -> bool {
        if self.units[v].t.has(Trait::Undead) && !self.plague_up[(by % 2) as usize] {
            return false;
        }
        if self.units[v].infected.is_none() {
            self.tally[(by % 2) as usize].infected += 1;
        }
        self.units[v].infected = Some(by);
        true
    }

    /// Whether a body can be mended: not one the Plague's rot has in it (Не заживает, the rot's second level).
    pub(super) fn mendable(&self, i: usize) -> bool {
        match self.units[i].infected {
            Some(by) => self.side_level_any(by, Trait::Rot) < 2,
            None => true,
        }
    }

    /// A swarm mutation's level on `side`, its fallen counted too: what its web, its honey, its sickness do goes on
    /// after the bodies that brought it are gone.
    pub(super) fn side_level_any(&self, side: u8, x: Trait) -> u32 {
        let gone = self.gone.get(side as usize).and_then(|g| g.iter().find(|(t, _)| *t == x)).map_or(0, |g| g.1);
        self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side).map(|u| u.t.level(x)).max().unwrap_or(0).max(gone)
    }

    /// A larva of `side`: a plain one, or — Наследие — with the swarm's habits, its whole body, or adult at once.
    pub(super) fn larva(&self, side: u8) -> Template {
        let mut larva = crate::data::rabochaya();
        larva.name = "Личинка".into();
        let heir = self.live.iter().copied()
            .filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Heirs) && !self.units[k].t.has(Trait::Leader))
            .max_by_key(|&k| self.units[k].t.level(Trait::Heirs));
        let Some(k) = heir else { return larva };
        let body = self.units[k].t.clone();
        match body.level(Trait::Heirs) {
            1 => {
                larva.traits = body.traits;
                larva
            }
            2 => Template { name: "Личинка".into(), ..body },
            _ => body,
        }
    }

    pub(super) fn habits(&mut self) {
        // Ядовитый шёлк (the web's graft): every enemy caught in the swarm's web takes 1–3 poison a round
        for side in 0..2u8 {
            if self.side_level_any(side, Trait::VenomSilk) == 0 {
                continue;
            }
            let caught: Vec<usize> = self.live.iter().copied()
                .filter(|&j| self.units[j].side != side && self.units[j].present() && !self.units[j].t.has(Trait::PoisonImmune) && !self.units[j].t.has(Trait::Undead))
                .filter(|&j| self.cells_of(j).any(|c| self.web[c] == side as i8))
                .collect();
            for j in caught {
                self.units[j].poison += self.rng.die(3) as i32;
            }
        }
        // Костница: the bone colossus takes in a corpse within 2 cells a round — +10 health, up to twice its own
        let piles: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && self.units[i].t.has(Trait::Ossuary)).collect();
        for c in piles {
            let (cx, cy, cf) = (self.units[c].x, self.units[c].y, self.units[c].fp());
            let near = (0..self.units.len()).find(|&k| self.corpse(k) && rect_dist(cx, cy, cf, self.units[k].x, self.units[k].y, self.units[k].fp()) <= 2);
            if let Some(k) = near {
                self.units[k].spent = true;
                let took = 10.min(self.units[c].t.hp * 2 - self.units[c].hp).max(0);
                if took > 0 {
                    self.units[c].hp += took;
                    self.ev(Event::Heal { u: c, t: c, amount: took });
                }
            }
        }
        // Корни: every third round roots hold the enemies within 2 cells of the Master of the Thicket for a round
        if self.round.is_multiple_of(3) {
            let roots: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && self.units[i].t.has(Trait::Roots)).collect();
            for r in roots {
                let held: Vec<usize> = self
                    .enemies_of(r)
                    .filter(|&j| self.dist(r, j) <= 2 && !self.units[j].t.has(Trait::Unstoppable) && !self.units[j].t.has(Trait::Flyer))
                    .collect();
                if held.is_empty() {
                    continue;
                }
                self.ev(Event::Cast { u: r, kind: Cast::Roots, t: r });
                for j in held {
                    self.units[j].glued_until = self.units[j].glued_until.max(self.round + 1);
                }
            }
        }
        // Молитва: every third round a chaplain's own within two cells mend 2
        if self.round.is_multiple_of(3) {
            let priests: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && self.units[i].t.has(Trait::Prayer)).collect();
            for p in priests {
                let side = self.units[p].side;
                let flock: Vec<usize> = self.live.iter().copied()
                    .filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].hp < self.units[k].t.hp && self.dist(p, k) <= 2 && self.mendable(k))
                    .collect();
                if flock.is_empty() {
                    continue;
                }
                self.ev(Event::Cast { u: p, kind: Cast::Pray, t: p });
                for k in flock {
                    let amount = 2.min(self.units[k].t.hp - self.units[k].hp);
                    self.units[k].hp += amount;
                    self.ev(Event::Heal { u: p, t: k, amount });
                }
            }
        }
        // Почки дозревают (the budding's third level): a bud two rounds old grows into a whole body
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.present() && u.bud == 1 && self.round >= u.born + 2 && self.side_level_any(u.side, Trait::Buds) >= 3 {
                self.units[i].bud = 2;
                let amount = self.units[i].t.hp - self.units[i].hp;
                if amount > 0 && self.mendable(i) {
                    self.units[i].hp += amount;
                    self.ev(Event::Heal { u: i, t: i, amount });
                }
            }
        }
        for side in 0..2u8 {
            // Гниль: the infected rot, a point a round through any armor
            let rot = self.side_level(side, Trait::Rot).min(1) as i32;
            // Ржа: the infected rust, a point of armor every third round
            let rust = self.side_level(side, Trait::Rust);
            let rusts = rust > 0 && self.round.is_multiple_of(3);
            if rot > 0 || rusts {
                let sick: Vec<usize> = self.live.iter().copied().filter(|&j| self.units[j].side != side && self.units[j].present() && self.units[j].infected == Some(side)).collect();
                for j in sick {
                    if rusts && self.units[j].armor > 0 {
                        self.units[j].armor -= 1;
                        self.ev(Event::Cast { u: j, kind: Cast::Contagion, t: j });
                    }
                    if rot > 0 {
                        self.units[j].hp -= rot;
                        self.ev(Event::Nature { t: j, dmg: rot });
                        if self.units[j].hp <= 0 {
                            self.kill(j);
                        }
                    }
                }
            }
            // Жертвенность: the Devourer wounded eats one of his own near him
            let lv = self.side_level(side, Trait::Sacrifice);
            if lv > 0 {
                let devourer = self.live.iter().copied().find(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader));
                if let Some(d) = devourer {
                    let (hp, full) = (self.units[d].hp, self.units[d].t.hp);
                    let hurt = if lv >= 2 { hp * 4 < full * 3 } else { hp * 2 < full };
                    // he calls one of his own within three cells to his maw (he runs ahead of his swarm)
                    let food = self.live.iter().copied()
                        .filter(|&k| k != d && self.units[k].side == side && self.units[k].present() && self.units[k].t.is_army() && !self.units[k].t.has(Trait::Leader) && self.dist(d, k) <= 3)
                        .min_by_key(|&k| (self.dist(d, k), k));
                    if let (true, Some(k)) = (hurt, food) {
                        self.ev(Event::Cast { u: d, kind: Cast::Devour, t: k });
                        self.kill(k);
                        if lv >= 3 {
                            // a meal: he grows on it as on any
                            self.eat(d);
                        } else {
                            let amount = (full / 4).max(1).min(full - self.units[d].hp);
                            self.units[d].hp += amount;
                            self.ev(Event::Heal { u: d, t: d, amount });
                        }
                    }
                }
            }
        }
        for i in 0..self.units.len() {
            let guarded = self.units[i].t.has(Trait::Grows) && self.units[i].t.has(Trait::Leader) && self.side_level(self.units[i].side, Trait::Bodyguard) >= 2;
            if self.units[i].present() && (self.units[i].t.has(Trait::Regen) || guarded) && self.units[i].hp < self.units[i].t.hp && self.mendable(i) {
                self.units[i].hp = (self.units[i].hp + 2).min(self.units[i].t.hp);
            }
        }
        // Колокол тревоги: every fourth round (awoken, every third), the enemies within 2 cells of the bell stunned;
        // Кузнечный набат (the anvil and the bell): the ring flattens a point of armor off each one it stuns
        let bells: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].present() && self.units[k].t.has(Trait::Bell)).collect();
        for b in bells {
            let every = if self.units[b].t.has(Trait::Awake { a: Artifact::Kolokol }) { 3 } else { 4 };
            if !self.round.is_multiple_of(every) {
                continue;
            }
            let near: Vec<usize> = self.enemies_of(b).filter(|&j| self.dist(b, j) <= 2 && !self.units[j].t.has(Trait::Unstoppable)).collect();
            if near.is_empty() {
                continue;
            }
            self.ev(Event::Bell { u: b });
            let side = self.units[b].side;
            let forge = self.units[b].t.has(Trait::Bond { p: Pair::Nabat });
            for j in near {
                self.units[j].stunned = true;
                self.ev(Event::Stun { t: j });
                self.note(side, Artifact::Kolokol, 1);
                if forge {
                    self.corrode(j);
                }
            }
        }
        // Медвежий капкан: the first enemy to come beside one of the army is caught — held 3 rounds, stunned (awoken,
        // the trap is set again every third round)
        for s in 0..2u8 {
            let sprung = self.sprung[s as usize];
            if !self.carries(s, Artifact::Kapkan) || (sprung > 0 && !(self.awake(s, Artifact::Kapkan) && self.round >= sprung + 3)) {
                continue;
            }
            let caught = self.live.iter().copied().find(|&j| {
                self.units[j].side != s
                    && self.units[j].present()
                    && self.units[j].t.is_army()
                    && !self.units[j].t.has(Trait::Unstoppable)
                    && self.live.iter().copied().any(|k| self.units[k].side == s && self.units[k].present() && self.dist(k, j) <= 1)
            });
            let Some(j) = caught else { continue };
            self.sprung[s as usize] = self.round;
            self.units[j].stuck_until = self.units[j].stuck_until.max(self.round + 3);
            self.units[j].stunned = true;
            self.ev(Event::Cast { u: j, kind: Cast::Relic { a: Artifact::Kapkan }, t: j });
            self.ev(Event::Stun { t: j });
            self.note(s, Artifact::Kapkan, 1);
        }
        // Срок (the hourglass and the chain): a chained one serves its term stunned
        for k in 0..self.units.len() {
            if self.units[k].present() && self.units[k].shackled > self.round && !self.units[k].stunned && self.bond(1 - self.units[k].side % 2, Pair::Srok) {
                self.units[k].stunned = true;
                self.ev(Event::Stun { t: k });
            }
        }
    }

    /// A boss at half its health goes into its second phase, once — each leader its own way.
    pub(super) fn phases(&mut self) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if !u.present() || u.phased || !u.t.has(Trait::Boss) || u.hp * 2 >= u.t.hp {
                continue;
            }
            self.units[i].phased = true;
            self.ev(Event::Phase { u: i });
            let side = self.units[i].side;
            match crate::data::unit_key(&self.units[i].t.name) {
                // the Colossus throws off his plates: quicker, and he shakes the ground every other round
                Some("otets_kolossa") => {
                    let t = &mut self.units[i].t;
                    t.speed += 1;
                    for a in &mut t.abilities {
                        if let Ability::Quake { every, .. } = a {
                            *every = 2;
                        }
                    }
                }
                // the Inventor overloads his net: its jolts twice as hard
                Some("izobretatel") => self.overcharge[side as usize % 2] = true,
                // the Maniac tinkers every round
                Some("manyak") => {
                    for a in &mut self.units[i].t.abilities {
                        if let Ability::Tinker { every } = a {
                            *every = 1;
                        }
                    }
                }
                // the Architect walls himself in anew
                Some("zodchiy") => self.blueprint(i, 8),
                // the Mother lays in a panic: three larvae every round
                Some("matka") => {
                    for a in &mut self.units[i].t.abilities {
                        if let Ability::Brood { every, n } = a {
                            *every = 1;
                            *n = 3;
                        }
                    }
                }
                // the Hive Mind screams: every enemy within 3 cells stunned
                Some("razum") => {
                    let near: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= 3 && !self.units[j].t.has(Trait::Unstoppable)).collect();
                    for j in near {
                        self.units[j].stunned = true;
                        self.ev(Event::Stun { t: j });
                    }
                }
                // the Devourer in a frenzy: a stage of growth at once
                Some("pozhiratel") => {
                    let u = &mut self.units[i];
                    if u.growth < 3 {
                        u.growth += 1;
                        let gain = u.t.hp / 2;
                        u.t.hp += gain;
                        u.hp += gain;
                    }
                }
                // the Master of the Order sounds the rally: the runners turn back, all his men mend a quarter
                Some("magistr") => {
                    for k in 0..self.units.len() {
                        if self.units[k].side == side && self.units[k].present() && self.units[k].t.is_army() {
                            self.units[k].fleeing = false;
                            if self.mendable(k) {
                                let amount = (self.units[k].t.hp / 4).min(self.units[k].t.hp - self.units[k].hp);
                                if amount > 0 {
                                    self.units[k].hp += amount;
                                    self.ev(Event::Heal { u: i, t: k, amount });
                                }
                            }
                        }
                    }
                }
                // the Necromancer calls up every dead within six cells at once
                Some("nekromant") => {
                    self.raise(i, 99, 6);
                }
                // the Master of the Thicket: the roots hold every enemy within two cells for two rounds, and the pack comes
                Some("khozyain") => {
                    let round = self.round;
                    let near: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= 2 && !self.units[j].t.has(Trait::Unstoppable) && !self.units[j].t.has(Trait::Flyer)).collect();
                    for j in near {
                        self.units[j].glued_until = self.units[j].glued_until.max(round + 2);
                        self.ev(Event::Glue { t: j });
                    }
                    self.call(i, 3);
                }
                // the Plague bursts her sacs: every enemy within 4 cells infected
                Some("kukushka") => {
                    let near: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= 4 && self.units[j].t.is_army()).collect();
                    for j in near {
                        if self.infect(j, side) {
                            self.ev(Event::Cast { u: i, kind: Cast::Contagion, t: j });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Тесла-сеть: lightning between the Inventor's golems, a jolt for every enemy standing on a line between two.
    pub(super) fn tesla(&mut self) {
        for side in 0..2u8 {
            // the Inventor's the net is, his towers' or, while it stands, a dynamo's (Динамо) — his before theirs
            let source = |k: usize| {
                let u = &self.units[k];
                u.side == side && u.present() && (u.t.has(Trait::Tesla) || u.t.has(Trait::Dynamo)) && u.silenced_until < self.round
            };
            let Some(inv) = self.live.iter().copied().filter(|&k| source(k)).min_by_key(|&k| (!self.units[k].t.has(Trait::Leader), k)) else {
                continue;
            };
            // Сеть на всю базу: his base's buildings are nodes too
            let grid = self.units[inv].t.has(Trait::Grid);
            let nodes: Vec<usize> = self.live.iter().copied()
                .filter(|&k| {
                    let u = &self.units[k];
                    // the golems and the net's own (the Inventor; the defense's tesla towers)
                    u.side == side && u.present() && ((u.t.golem && u.t.is_army()) || k == inv || u.t.has(Trait::Tesla) || u.t.has(Trait::Dynamo) || (grid && u.t.has(Trait::Building)))
                })
                .collect();
            let mut links: Vec<(usize, usize)> = vec![];
            for &a in &nodes {
                let mut near: Vec<(i32, usize)> = nodes.iter().copied().filter(|&b| b != a).map(|b| (self.dist(a, b), b)).filter(|&(d, _)| d <= TESLA_REACH).collect();
                near.sort();
                for &(_, b) in near.iter().take(2) {
                    let l = (a.min(b), a.max(b));
                    if !links.contains(&l) {
                        links.push(l);
                    }
                }
            }
            // the cells the lines cross, between the middles of the two ends (not under the ends themselves)
            let mut line = vec![false; (W * H) as usize];
            for &(a, b) in &links {
                self.ev(Event::Arc { a, b });
                let c = |k: usize| (self.units[k].x as f32 + self.units[k].fp() as f32 / 2.0, self.units[k].y as f32 + self.units[k].fp() as f32 / 2.0);
                let ((ax, ay), (bx, by)) = (c(a), c(b));
                let steps = (((bx - ax).abs().max((by - ay).abs())) * 4.0).ceil() as i32;
                for s in 0..=steps {
                    let f = s as f32 / steps.max(1) as f32;
                    let (cx, cy) = ((ax + (bx - ax) * f).floor() as i32, (ay + (by - ay) * f).floor() as i32);
                    if (0..W).contains(&cx) && (0..H).contains(&cy) && rect_dist(cx, cy, 1, self.units[a].x, self.units[a].y, self.units[a].fp()) > 0 && rect_dist(cx, cy, 1, self.units[b].x, self.units[b].y, self.units[b].fp()) > 0 {
                        line[Grid::idx(cx, cy)] = true;
                    }
                }
            }
            let struck: Vec<usize> = self.live.iter().copied()
                .filter(|&j| self.units[j].side != side && self.units[j].present() && !self.is_wall(j))
                .filter(|&j| self.cells_of(j).any(|c| line[c]))
                .collect();
            for j in struck {
                let raw = self.rng.damage(if self.overcharge[side as usize] { TESLA_DIE * 2 } else { TESLA_DIE }, 0);
                let d = self.calc(j, raw, Dmg::Shock, false);
                self.units[j].hp -= d;
                self.ev(Event::Hit { a: inv, t: j, dmg: d });
                if d > 0 {
                    self.surge(j, raw, inv);
                }
                if self.units[j].hp <= 0 {
                    self.kill(j);
                    self.credit(inv);
                }
            }
        }
    }

    /// Эпидемия: while the Plague stands, each infected enemy passes it on to one of its own beside it, one time in three
    /// — a living one (Мёртвое гниёт: the dead do not breathe — the sickness lies on them, they pass it to no one).
    pub(super) fn contagion(&mut self) {
        for side in 0..2u8 {
            // Носители: the infection runs without the Plague too, one time in three — in two, every round
            let lv = self.side_level(side, Trait::Carriers);
            if lv == 0 && !self.plague_up[side as usize] {
                continue;
            }
            let chance = match lv {
                0 | 1 => 3,
                2 => 2,
                _ => 1,
            };
            let carriers: Vec<usize> = self.live.iter().copied().filter(|&j| self.units[j].side != side && self.units[j].present() && self.units[j].infected == Some(side) && !self.units[j].t.has(Trait::Undead)).collect();
            for c in carriers {
                if self.rng.die(chance) != 1 {
                    continue;
                }
                let cs = self.units[c].side;
                let next = self.live.iter().copied().find(|&k| {
                    let u = &self.units[k];
                    // beside it — or anywhere within two cells through the slime both stand in: the sickness runs in it
                    let near = self.dist(c, k) <= 1 || (self.dist(c, k) <= 2 && self.on_ground(c, GOO) && self.on_ground(k, GOO));
                    k != c && u.side == cs && u.present() && u.infected.is_none() && u.t.is_army() && near
                });
                if let Some(k) = next {
                    if self.infect(k, side) {
                        self.ev(Event::Cast { u: c, kind: Cast::Contagion, t: k });
                    }
                }
            }
        }
    }

    /// Метаморфоз: the Mother's larvae three rounds old pupate into the form that has killed the most this battle.
    pub(super) fn metamorph(&mut self) {
        for side in 0..2u8 {
            if !self.live.iter().map(|&k| &self.units[k]).any(|u| u.side == side && u.present() && u.t.has(Trait::Metamorph)) {
                continue;
            }
            let mut tally: Vec<(&str, u32, usize)> = vec![];
            for (k, u) in self.units.iter().enumerate() {
                if u.side != side || u.kills == 0 || !u.t.is_army() || u.t.has(Trait::Leader) || u.t.name == "Личинка" {
                    continue;
                }
                match tally.iter_mut().find(|e| e.0 == u.t.name) {
                    Some(e) => e.1 += u.kills,
                    None => tally.push((u.t.name.as_ref(), u.kills, k)),
                }
            }
            let Some(best) = tally.iter().max_by_key(|e| (e.1, Reverse(e.2))).map(|e| e.2) else { continue };
            let ripen = self.side_level(side, Trait::Ripen).min(2);
            let larvae: Vec<usize> = self.live.iter().copied()
                .filter(|&k| {
                    let u = &self.units[k];
                    // in slime — the nest the swarm's dead make — a larva ripens a round sooner; Скороспелки, sooner still
                    let ripe: u32 = if self.cells_of(k).any(|c| self.ground[c] == GOO) { 2 } else { 3 };
                    let ripe = ripe.saturating_sub(ripen).max(1);
                    u.side == side && u.present() && u.t.name == "Личинка" && self.round >= u.born + ripe
                })
                .collect();
            for l in larvae {
                let mut body = self.units[best].t.clone();
                // grown out of a caste's larva (Кормилица's), still over the limit
                if self.units[l].t.has(Trait::Kept) && !body.has(Trait::Kept) {
                    body.traits.push(Trait::Kept);
                }
                let (ls, lx, ly) = (self.units[l].t.size, self.units[l].x, self.units[l].y);
                self.grid.sub(ls, lx, ly);
                let Some((nx, ny)) = self.free_spot_near(side, body.size, lx, ly, 2) else {
                    self.grid.add(side, ls, lx, ly);
                    continue;
                };
                self.units[l].alive = false;
                self.units[l].on_field = false;
                let to = self.place(side, body, nx, ny);
                self.ev(Event::Summon { u: to });
                self.ev(Event::Morph { from: l, to });
            }
        }
    }

    pub(super) fn lasting(&mut self) {
        let live = self.live.clone();
        for &i in &live {
            if self.units[i].present() && self.units[i].t.has(Trait::ZharGorna) && self.units[i].doused_until < self.round {
                // one adjacent enemy per round: the first that is not burning yet
                let adj = self.adjacent_enemies(i);
                if let Some(&j) = adj.iter().find(|&&j| self.units[j].burn == 0).or(adj.first()) {
                    if self.units[j].burn == 0 {
                        self.ev(Event::Cast { u: i, kind: Cast::Kindle, t: j });
                    }
                    self.units[j].burn = 3;
                    if self.has_set(self.units[i].side, Element::Fire) {
                        self.blaze(j);
                    }
                }
            }
        }
        // Камень к камню: while the Architect stands, his deployed golems beside one another or beside his walls mend 1
        for side in 0..2u8 {
            let keystone = self.live.iter().any(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Keystone));
            if !keystone {
                continue;
            }
            let built: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].deployed).collect();
            for k in built {
                let beside = self.live.iter().any(|&o| {
                    o != k && self.units[o].side == side && self.units[o].present() && (self.units[o].deployed || self.is_wall(o)) && self.dist(k, o) <= 1
                });
                if beside && self.units[k].hp < self.units[k].t.hp && self.mendable(k) {
                    self.units[k].hp += 1;
                    self.ev(Event::Heal { u: k, t: k, amount: 1 });
                }
            }
        }
        for j in self.live.clone() {
            if self.units[j].present() && self.units[j].poison > 0 {
                let d = ((self.units[j].poison + 9) / 10).max(1).min(self.units[j].poison);
                self.units[j].poison -= d;
                self.units[j].hp -= d;
                self.ev(Event::Poison { t: j, dmg: d });
                if self.units[j].hp <= 0 {
                    self.kill(j);
                }
            }
            // the Devourer starves without a meal for 3 rounds, a tenth of its health a round; hungry at the start of a
            // run, from the 2nd round and a fifth
            let hungry = self.units[j].t.traits.iter().any(|x| matches!(x, Trait::Hungry { .. }));
            let part = if hungry { 5 } else { 10 };
            if self.starving(j) {
                let loss = (self.units[j].t.hp / part).max(1);
                self.units[j].hp -= loss;
                if self.units[j].hp <= 0 {
                    self.kill(j);
                }
            }
        }
        let live = self.live.clone();
        for &j in &live {
            if self.units[j].present() && self.units[j].burn > 0 && self.units[j].t.has(Trait::Torch) {
                self.web_fire(j); // a living torch: it burns the whole battle and takes no harm of it
                continue;
            }
            if self.units[j].present() && self.units[j].burn > 0 {
                self.web_fire(j);
                self.units[j].burn -= 1;
                let d = self.calc(j, 3, Dmg::Fire, false);
                // Масляный бак: oiled, it burns twice as hard
                let d = if self.units[j].soaked { d * 2 } else { d };
                self.units[j].hp -= d;
                self.units[j].last_dmg = Some(Dmg::Fire);
                // a beast set alight runs from the fire it carries
                if self.units[j].t.has(Trait::Wild) && self.units[j].hp > 0 {
                    self.fear_check(j, 16);
                }
                self.ev(Event::Burn { t: j, dmg: d });
                if self.units[j].hp <= 0 && !self.hoisted(j) {
                    self.kill(j);
                }
            }
        }
        // a parasite grows in its host: every third round a larva of its side crawls out of it — of an enemy's body
        // only (a puppet, its larvae working it, lets them out as it falls apart), and under the swarm's limit
        if self.round.is_multiple_of(3) {
            let hosts: Vec<(usize, u8)> = live.iter().copied().filter(|&i| self.units[i].present()).filter_map(|i| self.units[i].infected.map(|by| (i, by))).filter(|&(i, by)| self.units[i].side != by).collect();
            for (i, by) in hosts {
                if !self.room(by) {
                    break;
                }
                let larva = self.larva(by);
                let (x, y) = (self.units[i].x, self.units[i].y);
                self.spawn(by, larva, x, y);
            }
        }
        // honey: a wounded body next to its own mends a point
        let mending: Vec<usize> = live.iter().copied()
            .filter(|&i| {
                let u = &self.units[i];
                u.present() && u.t.has(Trait::Honey) && u.hp < u.t.hp
            })
            .filter(|&i| {
                let side = self.units[i].side;
                live.iter().any(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Honey) && self.dist(i, k) <= 1)
            })
            .collect();
        for i in mending {
            let heal = 2;
            self.units[i].hp = (self.units[i].hp + heal).min(self.units[i].t.hp);
        }
        // a puppet falls apart after two rounds — at the puppeteer's third level (Крепкие нити) it fights on to the end
        for &i in &live {
            if self.units[i].present() && self.units[i].t.has(Trait::Puppet) && self.round >= self.units[i].born + 2 {
                let by = self.units[i].side;
                if self.side_level_any(by, Trait::Puppeteer) < 3 {
                    self.kill(i);
                }
            }
        }
        // mimics that broke a Mechanic mend two points
        for &i in &live {
            let u = &self.units[i];
            if u.present() && u.t.has(Trait::Mimic) && self.mimicry[u.side as usize % 2] & MIMIC_MEND != 0 && u.hp < u.t.hp {
                self.units[i].hp = (u.hp + 2).min(u.t.hp);
            }
        }
        // a midge cloud thins out after two rounds
        for &i in &live {
            if self.units[i].present() && self.units[i].t.has(Trait::Cloud) && self.round >= self.units[i].born + 2 {
                let (size, x, y) = (self.units[i].t.size, self.units[i].x, self.units[i].y);
                self.grid.sub(size, x, y);
                self.units[i].alive = false;
                self.units[i].on_field = false;
                self.ev(Event::Left { t: i });
            }
        }
        for &i in &live {
            if self.units[i].present() && self.units[i].t.has(Trait::Naladka) {
                let side = self.units[i].side;
                let mates: Vec<usize> = live.iter().copied()
                    .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
                    .filter(|&k| self.dist(i, k) <= 1)
                    .collect();
                for k in mates {
                    if self.units[k].hp < self.units[k].t.hp && self.mendable(k) {
                        self.units[k].hp += 1;
                    }
                }
            }
        }
    }
}
