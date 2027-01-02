//! What the base makes every round: the army out of the core, and every building's own deed.

use super::*;

/// Пир: the meals eaten on the field that lay one body of the swarm (every second: with every one, twice the hive's own
/// bodies, the Mother's way, not the Devourer's).
const FEAST_EGG: u32 = 2;

/// Колосс держит ворота: the most cells the Father's dock widens his Colossus's hold by (a level a cell).
const GATE_MOST: i32 = 2;

/// Одна глотка (Пир): a meal of his swarm eaten within as many cells of the Devourer is his too.
const GULLET: i32 = 3;

impl Defense {
    /// The base makes the army: the fallen come back, the Foundry casts, the swarm hatches.
    pub(super) fn produce(&mut self) {
        let r = data::defense();
        let round = self.bt.round + 1;
        let due: Vec<usize> = self.returning.iter().filter(|(_, at)| *at <= round).map(|(m, _)| *m).collect();
        self.returning.retain(|(_, at)| *at > round);
        for m in due {
            if self.come_out(m).is_none() {
                self.returning.push((m, round + 1));
            }
        }
        match self.run.class {
            Class::Foundry => {
                // the slipways take the queue first, the forked ones before the plain, the foundry last: a golem went to
                // the foundry while it was free, and a slipway's fork (a rank up, the fast and cheap casting) did
                // next to nothing — the bot's results with either were the same to the tenth
                let mut lines: Vec<usize> = (1..self.buildings.len()).filter(|&b| self.buildings[b].key == "stapel").collect();
                lines.sort_by_key(|&b| (self.buildings[b].fork == 0, b));
                lines.push(0);
                for b in lines {
                    let bl = &self.buildings[b];
                    if bl.ruined || !self.bt.units[bl.unit].present() {
                        continue;
                    }
                    let u = bl.unit;
                    let (verf, potok) = (self.forked(b, "verf"), self.forked(b, "potok"));
                    if self.buildings[b].casting.is_none() && !self.queue.is_empty() {
                        let k = self.queue.remove(0);
                        // Переплавка: a slipway beside a scrap yard casts it a third cheaper — the third back; Поточная
                        // линия: a third cheaper too
                        if self.buildings[b].key == "stapel" && self.beside(u, "sklad") > 0 {
                            self.run.money += self.cast_price(&k) / 3;
                        }
                        if potok {
                            self.run.money += self.cast_price(&k) / 3;
                        }
                        // Верфь: twice as long
                        self.buildings[b].casting = Some((k, if verf { 2 * r.cast_rounds } else { r.cast_rounds }));
                    }
                    // a slipway beside a slipway casts twice as fast, and beside a generator; Поточная линия — twice
                    // that
                    let fast = (1 + u32::from(self.beside(u, "stapel") > 0) + u32::from(self.beside(u, "generator") > 0)) * if potok { 2 } else { 1 };
                    if let Some((k, left)) = self.buildings[b].casting.clone() {
                        let left = left.saturating_sub(fast);
                        if left == 0 {
                            self.buildings[b].casting = None;
                            self.run.add(data::unit(&k));
                            let m = self.run.army.len() - 1;
                            self.outfit(m);
                            // Верфь: the golem a rank up — twice as strong, for good
                            if verf {
                                rank_up(&mut self.run.army[m].t);
                            }
                            self.stats.cast += 1;
                            self.come_out_or_wait(m, u);
                        } else {
                            self.buildings[b].casting = Some((k, left));
                        }
                    }
                }
            }
            Class::Swarm => {
                // what each clutch lays this round: a clutch beside a clutch lays one more; beside the Mother's
                // incubator, its level more; Сытая кладка: beside a root-eater, one more; the Mother's incubator hatches
                // its level itself. Запас яиц: each from its wave's store — a wave's rounds of its rate, filled again as
                // a wave is broken: the clutches hatched as fast as a wave felled, and the front stood for hundreds of
                // rounds, the waves piling up behind it; a wave not broken dries them up.
                let lays: Vec<(usize, u32)> = (0..self.buildings.len())
                    .filter_map(|i| Some((i, self.lay_rate(i)?.min(self.eggs_left(i)?))).filter(|x| x.1 > 0))
                    .collect();
                // the bodies bought and owed first (past the limit, as bought), the leader's own ordered with them
                while self.owed > 0 && self.hatch_one().is_some() {
                    self.owed -= 1;
                }
                while let Some(k) = self.queue.first().cloned() {
                    if self.hatch_own(&k).is_none() {
                        break;
                    }
                    self.queue.remove(0);
                    *self.castes.entry(k).or_default() += 1;
                    // (ordered: counted as the Foundry's casts are)
                    self.stats.cast += 1;
                }
                // the own fallen, laid again as their time comes
                let now = self.bt.round;
                let mut i = 0;
                while i < self.relaying.len() {
                    if self.relaying[i].1 <= now && self.hatch_own(&self.relaying[i].0.clone()).is_some() {
                        self.relaying.remove(i);
                    } else {
                        i += 1;
                    }
                }
                let limit = self.run.limit();
                let mut pts = self.swarm_points();
                // the hive's own first, then the clutches' in their order — each its fork's bodies: Скороспелки
                // larvae, Тяжёлая кладка a rank up
                let mut room = true;
                // Кочевой рой (the Mother's way): the hive's own come out round her, twice as many — none while she is
                // fallen; Чумной двор (the Plague's): the hive hatches half
                let nomad = self.way("w_nomad");
                let mother = if nomad { self.leader_unit() } else { None };
                let own = if nomad { 2 * r.hatch * u32::from(mother.is_some()) } else if self.way("w_yard") { r.hatch.div_ceil(2) } else { r.hatch };
                for _ in 0..own {
                    let born = pts < limit
                        && match mother {
                            Some(l) => {
                                let (x, y, f) = (self.bt.units[l].x, self.bt.units[l].y, self.bt.units[l].fp());
                                self.hatch_round(1, x - 1, y + f / 2) > 0
                            }
                            None => self.hatch_one().is_some(),
                        };
                    if !born {
                        room = false;
                        break;
                    }
                    pts += 1;
                }
                for (i, n) in lays {
                    let kind = match self.fork_of(i) {
                        "skoro" => Brood::Larva,
                        "tyazh" => Brood::Big,
                        _ => Brood::Body,
                    };
                    for _ in 0..n {
                        if !room || pts >= limit || self.hatch_one_as(kind).is_none() {
                            room = false;
                            break;
                        }
                        pts += 1;
                        self.buildings[i].laid += 1;
                    }
                }
            }
        }
    }

    /// The buildings' deeds before the round: their own, for their neighbours, and under a blow (an enemy beside).
    pub(super) fn deeds(&mut self) {
        // every body on the field counted first: one put there past the wave (a test's, a new mechanic's) is a corpse
        // for the stomach and the scrap yard too, not past the end of `loot`
        self.track();
        for u in &mut self.bt.units {
            u.aura = 0;
        }
        // Колосс держит ворота (the Father's dock): while it stands, his Colossus holds a cell wider a level of it —
        // not once the forge has woken (Литейня проснулась: he is one of many, no longer the gate)
        self.bt.gate = self.standing("dok").filter(|_| !self.run.forge_awake).and_then(|lv| self.leader_unit().map(|c| (c, (lv as i32).min(GATE_MOST))));
        for b in 0..self.buildings.len() {
            let (key, u, lv) = {
                let bl = &self.buildings[b];
                (bl.key.clone(), bl.unit, bl.level as i32)
            };
            if self.buildings[b].ruined || !self.bt.units[u].present() {
                continue;
            }
            // beside a generator a building does its deed twice
            let times = 1 + i32::from(key != "generator" && self.beside(u, "generator") > 0);
            let near = |d: &Defense, r: i32| -> (Vec<usize>, Vec<usize>) {
                let (mut mine, mut foes) = (vec![], vec![]);
                for k in d.bt.live() {
                    if k == u || !d.bt.units[k].present() || d.bt.dist(u, k) > r {
                        continue;
                    }
                    if d.bt.units[k].side == 0 {
                        mine.push(k);
                    } else {
                        foes.push(k);
                    }
                }
                (mine, foes)
            };
            let (mine, foes) = near(self, 1);
            let golems: Vec<usize> = mine.iter().copied().filter(|&k| machine(&self.bt.units[k].t) && !self.bt.units[k].t.has(Trait::Building)).collect();
            let builds: Vec<usize> = mine.iter().copied().filter(|&k| self.bt.units[k].t.has(Trait::Building)).collect();
            let bodies: Vec<usize> = mine.iter().copied().filter(|&k| !self.bt.units[k].t.has(Trait::Building)).collect();
            match key.as_str() {
                // the foundry: golems beside it mended; an enemy at its doors catches the furnace's heat
                "liteynya" => {
                    for &k in &golems {
                        self.bt.mend(u, k, 2 * lv * times);
                    }
                    for &k in &foes {
                        self.bt.set_burning(k, 2);
                    }
                }
                // the forge: enemies at it burn; its own beside it strike with fire — Калёные ядра: the towers beside it
                // too
                // Домна: its heat and its fire reach two cells; Тигель: no heat (it melts the scrap into modules as a
                // wave is broken, `battle_over`)
                "gorn" => {
                    if self.forked(b, "tigel") {
                        continue;
                    }
                    let (mine, foes) = if self.forked(b, "domna") { near(self, 2) } else { (mine.clone(), foes.clone()) };
                    for &k in &foes {
                        self.bt.set_burning(k, 1 + lv as u32);
                    }
                    for &k in &mine {
                        if !self.bt.units[k].t.has(Trait::Building) || !self.bt.units[k].t.has(Trait::NoAttack) {
                            self.bt.units[k].aura |= AURA_FIRE;
                        }
                    }
                }
                // the gun tower shoots by itself (its body); the shooters beside it reach a cell farther. Картечь:
                // beside a scrap yard, every other round it fires scrap at the nearest enemy within 6 and those round
                // it. Разрядник: beside a generator — or within 2 of the Inventor's tesla tower — a bolt every round at
                // the nearest within 8, leaping on to one within 2 of it
                "bashnya" => {
                    for &k in &bodies {
                        self.bt.units[k].aura |= AURA_REACH;
                    }
                    let nearest = |d: &Defense, from: usize, r: i32, but: Option<usize>| {
                        d.bt.live()
                            .filter(|&k| Some(k) != but && d.bt.units[k].side == 1 && d.bt.units[k].present() && d.bt.dist(from, k) <= r)
                            .min_by_key(|&k| (d.bt.dist(from, k), k))
                    };
                    if self.beside(u, "sklad") > 0 && self.bt.round.is_multiple_of(2) {
                        if let Some(t) = nearest(self, u, 6, None) {
                            let hit: Vec<usize> = std::iter::once(t)
                                .chain(self.bt.live().filter(|&k| k != t && self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.dist(t, k) <= 1).take(3))
                                .collect();
                            for _ in 0..times {
                                for &k in &hit {
                                    let raw = self.rng.damage(6, lv);
                                    self.bt.hurt_by(u, k, raw, Dmg::Blunt);
                                }
                            }
                        }
                    }
                    // Разрядник: fed by a generator beside it or the Inventor's tesla tower within `TESLA_HUB`, the
                    // nearest within 8 bolted and one within 2 of it; Двойное питание — fed by both, twice
                    let tesla = self.buildings.iter().any(|b| !b.ruined && b.key == "tesla" && self.bt.units[b.unit].present() && self.bt.dist(b.unit, u) <= TESLA_HUB);
                    let fed = u32::from(self.beside(u, "generator") > 0) + u32::from(tesla);
                    for _ in 0..fed {
                        if let Some(t) = nearest(self, u, 8, None) {
                            let raw = self.rng.damage(6, lv);
                            self.bt.hurt_by(u, t, raw, Dmg::Shock);
                            if let Some(t2) = nearest(self, t, 2, Some(t)) {
                                let raw = self.rng.damage(6, lv);
                                self.bt.hurt_by(u, t2, raw, Dmg::Shock);
                            }
                        }
                    }
                }
                // Куча хлама: every other round the scrap heap hurls at the nearest enemy within `HEAP_REACH` and
                // `HEAP_SPLASH` within a cell of it — 1–6, its level and a part of its pile one more
                "svalka" if self.bt.round.is_multiple_of(2) => {
                    let Some(t) = self.bt.live().filter(|&k| self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.dist(u, k) <= HEAP_REACH).min_by_key(|&k| (self.bt.dist(u, k), k)) else { continue };
                    let hit: Vec<usize> = std::iter::once(t)
                        .chain(self.bt.live().filter(|&k| k != t && self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.dist(t, k) <= 1).take(HEAP_SPLASH))
                        .collect();
                    let pile = self.buildings[b].grown as i32;
                    for _ in 0..times {
                        for &k in &hit {
                            let raw = self.rng.damage(6, lv + pile);
                            self.bt.hurt_by(u, k, raw, Dmg::Blunt);
                        }
                    }
                }
                // the wall holds (its body); those beside it are under its cover: shots at them half as strong.
                // Штрек: beside a mine, it mends itself from the vein
                "stena" => {
                    for &k in &mine {
                        self.bt.units[k].aura |= AURA_COVER;
                    }
                    if self.beside(u, "shakhta") > 0 {
                        self.bt.mend(u, u, 3 * lv * times);
                    }
                }
                // the scrap yard: takes the trophies off the corpses within 4 and a cell a level — 3 a level a round,
                // half again a level; its neighbours mended from scrap
                // Сортировка: the corpses in metal pay twice, the rest nothing; Перековка, its mirror: the metal is
                // not paid but forged — every `FORGE` of it the lowest module of the army's golems a level up, wherever
                // the golem stands (only a golem beside the yard, it forged next to never: they stand at the front) —
                // and the rest pays as ever (all of it forged, the fork held 11 % fewer waves than the sorting)
                "sklad" => {
                    for &k in &builds {
                        self.bt.mend(u, k, 2 * lv * times);
                    }
                    let (metal, rest) = self.take_trophies(u, 4 + lv, 3 * lv * times, 1.0 + 0.5 * (lv - 1) as f32);
                    if self.forked(b, "sort") {
                        self.pay(2.0 * metal, Src::Loot);
                    } else if self.forked(b, "perekovka") {
                        self.pay(rest, Src::Loot);
                        self.buildings[b].forged += metal;
                        while self.buildings[b].forged >= FORGE {
                            let lowest = |r: &Run, m: usize| (0..r.army[m].mods.len()).map(|j| r.army[m].level(j)).min().unwrap_or(u8::MAX);
                            let at = (0..self.run.army.len()).filter(|&m| self.run.whets(m)).min_by_key(|&m| (lowest(&self.run, m), m));
                            let Some(m) = at else { break };
                            self.run.whet(m);
                            self.buildings[b].forged -= FORGE;
                            self.refit_all();
                        }
                        // nothing left to forge: the scrap is paid after all
                        if self.buildings[b].forged >= FORGE {
                            let f = std::mem::take(&mut self.buildings[b].forged);
                            self.pay(f, Src::Loot);
                        }
                    } else {
                        self.pay(metal + rest, Src::Loot);
                    }
                }
                // the mine: pays as every wave comes (`send_wave`). Плавка: beside a forge, enemies at it burn
                "shakhta" => {
                    if self.beside(u, "gorn") > 0 {
                        for &k in &foes {
                            self.bt.set_burning(k, 2);
                        }
                    }
                }
                // the repair pit: golems beside it mended; under a blow, a mechanic climbs out of it (once)
                // Полевой кран: the golems within 3 mended, not only beside it (the spare parts' — `after_round`, and its
                // mechanic every wave)
                "yama" => {
                    let golems: Vec<usize> = if self.forked(b, "kran") {
                        near(self, 3).0.into_iter().filter(|&k| machine(&self.bt.units[k].t) && !self.bt.units[k].t.has(Trait::Building)).collect()
                    } else {
                        golems.clone()
                    };
                    for &k in &golems {
                        self.bt.mend(u, k, 3 * lv * times);
                    }
                    let half = self.bt.units[u].hp * 2 < self.bt.units[u].t.hp;
                    if half && !self.buildings[b].fired {
                        self.buildings[b].fired = true;
                        let (x, y) = (self.bt.units[u].x, self.bt.units[u].y);
                        if self.bt.arrive(0, data::unit("mekhanik"), x + 2, y, 3).is_some() {
                            self.track();
                        }
                    }
                }
                // the hive: bodies beside it heal; an enemy at it — it throws bodies out at it
                "uley" => {
                    for &k in &bodies {
                        self.bt.mend(u, k, lv * times);
                    }
                    if !foes.is_empty() {
                        for _ in 0..2 {
                            if self.swarm_points() < self.run.limit() {
                                self.hatch_at(u);
                            }
                        }
                    }
                }
                // a nest: the hatching comes out here (`hatch_one`); an enemy at it — a body leaps out at it
                // Подкоп: once a wave, its front come up to the base, a squad out of the ground behind the enemy's back;
                // Засада: once a wave, the first enemy within 2 stunned and bodies out of the ground round him
                "gnezdo" => {
                    if !foes.is_empty() && self.swarm_points() < self.run.limit() {
                        self.hatch_at(u);
                    }
                    if self.forked(b, "podkop") && !self.buildings[b].fired {
                        let front = self.bt.live().any(|k| self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.units[k].x < ZONE + 4);
                        let back = self.bt.live().filter(|&k| self.bt.units[k].side == 1 && self.bt.units[k].present()).max_by_key(|&k| (self.bt.units[k].x, k));
                        if let (true, Some(k)) = (front, back) {
                            self.buildings[b].fired = true;
                            let (x, y) = ((self.bt.units[k].x + 2).min(crate::battle::W - 2), self.bt.units[u].y);
                            self.hatch_round((2 + lv) as u32, x, y);
                        }
                    }
                    if self.forked(b, "zasada") && !self.buildings[b].fired {
                        let (_, mut far) = near(self, 2);
                        far.sort_by_key(|&k| (self.bt.dist(u, k), k));
                        if let Some(&k) = far.first() {
                            self.buildings[b].fired = true;
                            self.bt.stun(k);
                            let (x, y) = (self.bt.units[k].x, self.bt.units[k].y);
                            self.hatch_round((2 + lv) as u32, x, y);
                        }
                    }
                }
                // the feeding chamber: drags the dead within 4 and a cell a level in (they rise no more), 2 a level a
                // round — an enemy's trophies paid, half again a level; its neighbours heal
                // Перегной: every `ROT` corpses, a chamber beside it a level up for nothing; Откорм: no biomass, and every
                // `FATTEN` corpses the whole swarm a health more, for good
                "kormovaya" => {
                    let mult = 1.0 + 0.5 * (lv - 1) as f32;
                    let mut paid = 0.0;
                    let mut dragged = 0;
                    for k in self.carcasses(u, 4 + lv, true).into_iter().take((2 * lv * times) as usize) {
                        self.bt.units[k].spent = true;
                        paid += std::mem::take(&mut self.loot[k]) * mult;
                        dragged += 1;
                    }
                    match self.fork_of(b) {
                        "peregnoy" => {
                            self.pay(paid, Src::Loot);
                            self.buildings[b].fed += dragged;
                            while self.buildings[b].fed >= ROT {
                                let up = (1..self.buildings.len())
                                    .filter(|&c| c != b && !self.buildings[c].ruined && self.buildings[c].level < MAX_LEVEL && self.bt.units[self.buildings[c].unit].present() && self.bt.dist(self.buildings[c].unit, u) <= 1)
                                    .min_by_key(|&c| (self.buildings[c].level, c));
                                let Some(c) = up else {
                                    self.buildings[b].fed = ROT;
                                    break;
                                };
                                self.buildings[b].fed -= ROT;
                                self.buildings[c].level += 1;
                                let body = self.building_body(c);
                                let cu = self.buildings[c].unit;
                                self.bt.refit(cu, body);
                            }
                        }
                        "otkorm" => {
                            self.buildings[b].fed += dragged;
                            while self.buildings[b].fed >= FATTEN {
                                self.buildings[b].fed -= FATTEN;
                                self.fatten();
                            }
                        }
                        _ => self.pay(paid, Src::Loot),
                    }
                    for &k in &builds {
                        self.bt.mend(u, k, 3 * times);
                    }
                }
                // the chitin rampart: it heals itself; its cover halves shots at those beside; it bites who is at it.
                // Засада: beside a nest, an enemy at it — a body leaps out of it. Едкий вал: beside a gland, acid
                // burns everyone at it
                "val" => {
                    self.bt.mend(u, u, 3 * lv * times);
                    for &k in &mine {
                        self.bt.units[k].aura |= AURA_COVER;
                    }
                    if !foes.is_empty() && self.beside(u, "gnezdo") > 0 && self.swarm_points() < self.run.limit() {
                        self.hatch_at(u);
                    }
                    if self.beside(u, "zheleza") > 0 {
                        for &k in &foes {
                            let raw = self.rng.damage(3, 0) * self.bone_eater(k);
                            self.bt.hurt_by(u, k, raw, Dmg::Acid);
                        }
                    }
                    // one bite a round, the most hurt of those at it (a line of walls bit the whole jam before); Полый —
                    // the bodies inside it bite all of them
                    if self.forked(b, "polyy") {
                        for _ in 0..times {
                            for &k in &foes {
                                if self.bt.units[k].alive {
                                    let raw = self.rng.damage(4, 0);
                                    self.bt.hurt_by(u, k, raw, Dmg::Pierce);
                                }
                            }
                        }
                    } else {
                        for _ in 0..times {
                            let Some(k) = foes.iter().copied().filter(|&k| self.bt.units[k].alive).min_by_key(|&k| (self.bt.units[k].hp, k)) else { break };
                            let raw = self.rng.damage(4, 0);
                            self.bt.hurt_by(u, k, raw, Dmg::Pierce);
                        }
                    }
                }
                // the gland: spits acid at the enemies within 3 (Желчь: beside a feeding chamber, within 5); the
                // chambers beside it spit too
                // Струя: the spit runs through the row — the target and all behind it within 6; Разлив: it pours the
                // swarm's slime round the target
                "zheleza" => {
                    let (_, far) = near(self, if self.beside(u, "kormovaya") > 0 { 5 } else { 3 });
                    let (jet, spill) = (self.forked(b, "struya"), self.forked(b, "razliv"));
                    for &k in far.iter().take((2 + lv) as usize) {
                        let mut hit = vec![k];
                        if jet {
                            let (kx, ky, kf) = (self.bt.units[k].x, self.bt.units[k].y, self.bt.units[k].fp());
                            hit.extend(self.bt.live().filter(|&j| {
                                let v = &self.bt.units[j];
                                j != k && v.side == 1 && v.present() && v.x > kx && v.x <= kx + JET && v.y < ky + kf && ky < v.y + v.fp()
                            }));
                        }
                        if spill {
                            let (kx, ky, kf) = (self.bt.units[k].x, self.bt.units[k].y, self.bt.units[k].fp());
                            for y in (ky - 1).max(0)..=(ky + kf).min(H - 1) {
                                for x in (kx - 1).max(0)..=(kx + kf).min(crate::battle::W - 1) {
                                    self.bt.pour(x, y, crate::battle::GOO);
                                }
                            }
                        }
                        for &t in &hit {
                            for _ in 0..times {
                                let raw = self.rng.damage(4, lv) * self.bone_eater(t);
                                self.bt.hurt_by(u, t, raw, Dmg::Acid);
                            }
                        }
                    }
                    for &c in &builds {
                        let target = self.bt.live().filter(|&k| self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.dist(c, k) <= 2).min_by_key(|&k| (self.bt.dist(c, k), k));
                        if let Some(k) = target {
                            let raw = self.rng.damage(3, 0) * self.bone_eater(k);
                            self.bt.hurt_by(u, k, raw, Dmg::Acid);
                        }
                    }
                }
                // Разрядник: the generator bolts the nearest enemy within 3 itself; Аккумулятор: once a wave, as the
                // enemy comes into the zone, a discharge into every enemy in it
                "generator" => {
                    if self.forked(b, "razryadnik") {
                        let (_, mut far) = near(self, 3);
                        far.sort_by_key(|&k| (self.bt.dist(u, k), k));
                        if let Some(&k) = far.first() {
                            let raw = self.rng.damage(8, lv);
                            self.bt.hurt_by(u, k, raw, Dmg::Shock);
                        }
                    }
                    if self.forked(b, "akkum") && !self.buildings[b].fired {
                        let inside: Vec<usize> = self.bt.live().filter(|&k| self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.units[k].x < ZONE).collect();
                        if !inside.is_empty() {
                            self.buildings[b].fired = true;
                            for k in inside {
                                let raw = self.rng.damage(6, 2 * lv);
                                self.bt.hurt_by(u, k, raw, Dmg::Shock);
                            }
                        }
                    }
                }
                // the Father's dock: the Colossus beside it mended (his strength from it is in his body, `member_body`)
                "dok" => {
                    if let Some(c) = self.leader_unit().filter(|&c| self.bt.dist(u, c) <= 2) {
                        self.bt.mend(u, c, 4 * lv * times);
                    }
                }
                // the Architect's bastion: the walls within 3 of it mended
                "bastion" => {
                    let walls: Vec<usize> = self.bt.live().filter(|&k| self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.is_wall(k) && self.bt.dist(u, k) <= 3).collect();
                    for k in walls {
                        self.bt.mend(u, k, 4 * lv * times);
                    }
                }
                // the Hive Mind's psi spire: every third round the enemies nearest it within 4 muddled — they strike
                // their own (not the undead)
                "psi" => {
                    if self.bt.round.is_multiple_of(3) && !self.way("w_dome") {
                        let (_, mut far) = near(self, 4);
                        far.sort_by_key(|&k| (self.bt.dist(u, k), k));
                        for &k in far.iter().take(((2 + 2 * lv) * times) as usize) {
                            self.bt.muddle(k);
                        }
                    }
                }
                // the Devourer's stomach: drags the dead round it in — each a meal for the Devourer, an enemy's
                // trophies paid twice over: it digests clean (beside the feeding chamber it reaches farther; paid once,
                // the Devourer held the fewest waves of the swarm, his metal short from the first). Сытое брюхо: the Devourer grown as
                // far as he grows, a meal of his goes to his swarm — a body hatched at the stomach, under the limit
                // (his growth was the swarm's one way to keep up with the waves, and it stopped at the second stage)
                "zheludok" => {
                    let reach = if self.beside(u, "kormovaya") > 0 { 6 } else { 4 };
                    let dev = self.leader_unit();
                    let mut spare = 0;
                    for k in self.carcasses(u, reach, false).into_iter().take(((1 + lv) * times) as usize) {
                        self.bt.units[k].spent = true;
                        let w = std::mem::take(&mut self.loot[k]);
                        self.pay(2.0 * w, Src::Loot);
                        if let Some(dv) = dev {
                            spare += u32::from(self.bt.grown_full(dv));
                            self.bt.feed(dv);
                        }
                    }
                    for _ in 0..spare {
                        if self.swarm_points() >= self.run.limit() || self.hatch_at(u).is_none() {
                            break;
                        }
                    }
                }
                // the Plague's spore pod: infects the enemies passing within 3
                "sporovnik" => {
                    let (_, mut far) = near(self, 3);
                    far.retain(|&k| self.bt.units[k].infected.is_none() && self.bt.units[k].t.is_army());
                    far.sort_by_key(|&k| (self.bt.dist(u, k), k));
                    for &k in far.iter().take(((1 + lv) * times) as usize) {
                        self.bt.infect(k, 0);
                    }
                }
                _ => {}
            }
        }
        // Пир: the Devourer's swarm eats its fallen where they lie (before the gnawing: a corpse eaten is gnawed too)
        if self.leader() == "pozhiratel" {
            self.banquet();
        }
        // the swarm gnaws the carcasses: a body beside a fallen enemy takes its trophies — `gnaw` of them (the bones
        // stay: they may still rise); the feeding chamber and the stomach take theirs first
        if self.run.class == Class::Swarm && !self.trophies.is_empty() {
            let osob = data::osob().name;
            // the cells the workers stand on: a carcass is gnawed if one is within a cell of it (not every worker
            // against every carcass — hundreds of each late on)
            let mut cells = std::collections::HashSet::new();
            for k in self.bt.live() {
                let v = &self.bt.units[k];
                if v.side == 0 && v.present() && v.t.is_army() && v.t.name == osob {
                    for dx in 0..v.fp() {
                        for dy in 0..v.fp() {
                            cells.insert((v.x + dx, v.y + dy));
                        }
                    }
                }
            }
            let beside = |v: &crate::battle::Unit| (v.x - 1..=v.x + v.fp()).any(|x| (v.y - 1..=v.y + v.fp()).any(|y| cells.contains(&(x, y))));
            let mut paid = 0.0;
            for i in 0..self.trophies.len() {
                let k = self.trophies[i];
                if self.loot[k] > 0.0 && beside(&self.bt.units[k]) {
                    paid += self.loot[k] * data::defense().gnaw;
                    self.loot[k] = 0.0;
                }
            }
            self.pay(paid, Src::Loot);
        }
        // the Architect's masons mend the walls beside them, wherever they stand
        if self.leader() == "zodchiy" {
            let mason = data::unit("kamenshchik").name;
            let masons: Vec<usize> = self.bt.live().filter(|&k| self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.units[k].t.name == mason).collect();
            for m in masons {
                let walls: Vec<usize> = self.bt.live().filter(|&k| self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.is_wall(k) && self.bt.dist(m, k) <= 1).collect();
                for k in walls {
                    self.bt.mend(m, k, 3);
                }
            }
        }
    }

    /// Пир (the Devourer's stomach, his law of the base): while it stands, his swarm eats the fallen where they lie —
    /// a body beside a corpse (an enemy's, or one of its own) eats it and grows a stage, as he does: half its health
    /// more, healed by as much, +2 to its blow; as many stages as the stomach's level, till the wave is broken. What
    /// is eaten is laid again: every `FEAST_EGG` meals a body out of the hive, under the limit. The corpse is gone: it
    /// rises no more, the necromancer has it not; an enemy's trophies on it are paid as gnawed.
    /// He eats at it himself (a meal of his own: healed, grown every second one), and every meal eaten within
    /// `GULLET` cells of him is his too (Одна глотка): the feast round him swells him in the wave. The corpses left are
    /// laid out for the battle (`Battle::larder`): the hungry with no enemy near go to them (Голод ведёт).
    /// (His growth was his alone: his swarm held the fewest waves of the four, its bodies falling faster than the hive
    /// hatched them — through a wave it stood at two thirds of its limit, the Mother's at five sixths. A body ate
    /// about once before it fell, so the stages alone held a tenth more waves; laid again, the meals a fifth. The
    /// swarm held its line while the meat lay ahead of it, where the fight had been — eight bodies of 231 beside a
    /// corpse — and he himself did a twentieth of its harm: so the hunger leads, and the feast is his.)
    fn banquet(&mut self) {
        let Some(stages) = self.standing("zheludok") else {
            self.bt.larder.clear();
            return;
        };
        // the corpses by the cells they lie on
        let mut at: std::collections::HashMap<(i32, i32), usize> = std::collections::HashMap::new();
        for &k in &self.dead {
            if self.bt.corpse(k) {
                let v = &self.bt.units[k];
                for dx in 0..v.fp() {
                    for dy in 0..v.fp() {
                        at.entry((v.x + dx, v.y + dy)).or_insert(k);
                    }
                }
            }
        }
        let devourer = self.bt.live().find(|&k| {
            let u = &self.bt.units[k];
            u.side == 0 && u.present() && u.t.has(Trait::Grows) && u.t.has(Trait::Leader)
        });
        let eaters: Vec<usize> = self.bt.live().filter(|&k| {
            let u = &self.bt.units[k];
            u.side == 0 && u.present() && u.t.is_army() && !u.t.has(Trait::Leader) && !u.t.has(Trait::Thrall) && u.growth < stages
        }).chain(devourer).collect();
        let (mut paid, mut meals) = (0.0, 0);
        for e in eaters {
            let (x, y, f) = (self.bt.units[e].x, self.bt.units[e].y, self.bt.units[e].fp());
            let meal = (x - 1..=x + f).flat_map(|cx| (y - 1..=y + f).map(move |cy| (cx, cy))).find_map(|c| at.get(&c).copied().filter(|&k| self.bt.corpse(k)));
            let Some(k) = meal else { continue };
            paid += std::mem::take(&mut self.loot[k]) * data::defense().gnaw;
            meals += 1;
            if Some(e) == devourer {
                self.bt.devour_corpse(e, k);
                continue;
            }
            // half of its own health a stage, not of what it has eaten already
            let gain = ((self.bt.units[e].t.hp - self.fed[e]) / 2).max(1);
            self.fed[e] += gain;
            self.bt.feast_on(e, k, gain);
            // Одна глотка: eaten beside him, eaten by him
            if let Some(d) = devourer.filter(|&d| self.bt.dist(d, e) <= GULLET) {
                self.bt.feed(d);
            }
        }
        self.pay(paid, Src::Loot);
        // laid again: past the limit, no more than one body waits
        self.feast_eggs += meals;
        while self.feast_eggs >= FEAST_EGG && self.swarm_points() < self.run.limit() && self.hatch_one().is_some() {
            self.feast_eggs -= FEAST_EGG;
        }
        self.feast_eggs = self.feast_eggs.min(FEAST_EGG);
        // what is left, laid out for the hungry
        let mut larder = vec![-1; (crate::battle::W * crate::battle::H) as usize];
        for (&(cx, cy), &k) in &at {
            if self.bt.corpse(k) && (0..crate::battle::W).contains(&cx) && (0..crate::battle::H).contains(&cy) {
                larder[(cy * crate::battle::W + cx) as usize] = k as i32;
            }
        }
        self.bt.larder = larder;
        self.bt.larder_stages = stages;
    }
}
