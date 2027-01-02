//! The defense on the screen (docs/DEFENSE.md, stage 2): one endless battle at the player's base, fought as it is
//! shown. The simulation (sim::defense) steps a round whenever the picture is about to run out of rounds, so an
//! order given now — a building put down, a golem cast, a good bought — is in the very next round. The record keeps
//! only a window of the last rounds (`KEEP`): the battle has no end but the core's fall.
//!
//! On the screen: the field with the base on it; the top — the wave, what holds the army, the money; the bottom —
//! what can be built (a card each, the building in it), the Foundry's casting, «В атаку!», Зов, the trader; a building
//! picked — its panel (its level up, a ruin built again; in the lull's building shift, pulled down). A wave broken
//! stops the picture for the player to build, its account told; after a boss the leader grows and the lull comes
//! (lull.rs): the field dark, the picture waiting for its dawn; the trader's stall opens over the field.

use crate::assets::{Align, Assets};
use crate::gfx::Image;
use crate::playback::{self, Record, State, FR};
use crate::render::{self, Place};
use crate::text::{t, tf};
use crate::ui::{self, At, Key, Rect, Ui, EDGE, GOLD, INK, MUTED, PALE, RED};
use crate::Demo;
use std::sync::mpsc;
use sim::data;
use sim::defense::{Defense, Order, Shift, MAX_LEVEL};
use sim::model::Trait;
use sim::run::{Class, Find, Kind, Target, BOSS_EVERY};

/// Rounds the record keeps: the one shown, the one before it (what still plays out of it), the next.
const KEEP: usize = 3;
/// How long a corpse lies in the picture (rounds): the dead of many waves would cover the field.
const CORPSE: u32 = 16;
/// The waves to hold for the line to count as held (DEFENSE.md: the third boss).
pub const HOLD: u32 = sim::defense::HOLD;
/// The bottom bar's height and the top bar's (the field between them answers the mouse).
pub const BAR: i32 = 104;
const TOP: i32 = 44;

/// What opens over the field (the battle waits under it).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panel {
    None,
    Trader,
    Growth,
    /// The lull after a boss (lull.rs): its deeds, or a deed's page.
    Lull,
    /// Сход broken: the defense won — on for the record, or ended a victory.
    Won,
}

/// The lull's panel: its deeds, or a deed's own page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Deeds,
    Sortie,
    Scout,
    Workshop,
}

/// What the screen asks of the game.
pub enum Do {
    /// The core has fallen and its fall has played out.
    Over,
}

/// A defense put away (defense.json beside the settings): how it began and every order given, with the round it was
/// given in. Its state itself is put away beside it (defense.state, `Game::saver`) and is what is taken up; the
/// orders are the way back when there is no state — the defense is deterministic, fought over without a picture up to
/// `round` it comes where it was, under the rules it was put away with.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    /// The save's make: one of another (the rules changed under it) is not taken up.
    #[serde(default)]
    pub v: u32,
    pub class: Class,
    pub leader: usize,
    pub seed: u64,
    pub heat: u8,
    pub locked: Vec<String>,
    pub orders: Vec<(u32, Order)>,
    /// The round the defense had come to, and its wave (the menu's «Продолжить» names it).
    pub round: u32,
    pub wave: u32,
    /// The frontier defended (frontiers.ron; empty — the open field).
    #[serde(default)]
    pub front: String,
    /// The legacy it began with (DEFENSE.md, «Наследие»: a strain, a blueprint).
    #[serde(default)]
    pub legacy: Option<String>,
    /// The way it went by (ways.ron).
    #[serde(default)]
    pub way: Option<String>,
}

pub struct Live {
    /// The defense. Changed by hand only through `order` and `d_mut` (they let go the round fought ahead).
    pub d: Defense,
    /// How it began (the orders are the defense's own record of them, `Defense::orders`): what a save keeps.
    kept: Saved,
    /// The orders and the waves broken as last saved (a save is due when either moves on).
    saved_mark: (usize, u32),
    /// The next round fought ahead on a copy in another thread while the picture plays this one (a late wave's round
    /// takes up to a tenth of a second); let go if the defense is changed meanwhile.
    ahead: Option<mpsc::Receiver<(Defense, bool)>>,
    /// Rounds let go from the front of the record's window, and every round pushed.
    pub first: u32,
    pushed: u32,
    /// The pushed round each body was first seen dead in.
    died: Vec<Option<u32>>,
    /// The pushed rounds after which the picture stops for the player (a wave broken).
    stops: Vec<u32>,
    /// A building being placed (its key); the building picked (its index in `Defense::buildings`).
    pub placing: Option<String>,
    pub picked: Option<usize>,
    pub panel: Panel,
    /// The trader's good being given a place (its index).
    pub buying: Option<usize>,
    /// The last wave's account while it shows: when it came up, which summary; the trader came with it.
    pub told: Option<(f32, usize, bool)>,
    /// Buildings ordered and not yet in the picture: drawn as they will stand.
    pub fresh: Vec<Place>,
    /// The waves broken as the picture has them (the sim is a round ahead).
    pub shown_broken: u32,
    pub seed: u64,
    /// The lull's page; the sortie's squad as it is chosen (the Foundry's golems, the swarm's brood); the workshop's
    /// module held (a golem, its cell); the find being given a place.
    pub page: Page,
    pub squad: Vec<usize>,
    pub brood: u8,
    pub held: Option<(usize, usize)>,
    pub taking: Option<usize>,
    /// The lull's field open under it (its building shift, a look): no panel back over it until asked.
    pub field: bool,
    /// The frontier taken in this defense (its 15th wave broken in the picture): the frontiers it opened.
    pub front_taken: Option<Vec<String>>,
    /// The victory's panel shown (Сход broken in the picture), once.
    pub won_told: bool,
}

/// A defense's score: the waves broken, each level of Heat adding a tenth (Heat V — ×1.5).
pub fn score(broken: u32, heat: u8) -> u32 {
    broken * (10 + heat as u32) / 10
}

/// The make of a defense's orders (`Saved::v`): up by one whenever the rules change so that old orders would play
/// another defense (its state is taken up under any rules: a field the sim gained since is as a new defense has it).
pub const SAVE_V: u32 = 9;

impl Live {
    #[allow(clippy::too_many_arguments)]
    pub fn new(class: Class, leader: usize, seed: u64, heat: u8, locked: Vec<String>, front: &str, legacy: Option<&str>, way: Option<&str>) -> Live {
        let kept = Saved { v: SAVE_V, class, leader, seed, heat, locked: locked.clone(), orders: vec![], round: 0, wave: 0, front: front.to_string(), legacy: legacy.map(str::to_string), way: way.map(str::to_string) };
        let mut d = Defense::for_game(class, leader, seed, heat, locked, front);
        if let Some(k) = legacy {
            d.inherit(k);
        }
        if let Some(k) = way {
            d.take_way(k);
        }
        d.strategy = sim::defense::Strategy::Mixed;
        Live {
            d,
            kept,
            saved_mark: (0, 0),
            ahead: None,
            first: 0,
            pushed: 0,
            died: vec![],
            stops: vec![],
            placing: None,
            picked: None,
            panel: Panel::None,
            buying: None,
            told: None,
            front_taken: None,
            won_told: false,
            fresh: vec![],
            shown_broken: 0,
            seed,
            page: Page::Deeds,
            squad: vec![],
            brood: 2,
            held: None,
            taking: None,
            field: false,
        }
    }

    /// The lull's panel opened on its deeds.
    pub fn open_lull(&mut self) {
        self.panel = Panel::Lull;
        self.page = Page::Deeds;
        self.held = None;
        self.taking = None;
        self.field = false;
        self.placing = None;
    }

    pub fn class(&self) -> Class {
        self.d.run.class
    }

    /// The defense as it is now, to be put away.
    pub fn saved(&self) -> Saved {
        Saved { orders: self.d.orders.clone(), round: self.d.bt.round, wave: self.d.wave, ..self.kept.clone() }
    }

    /// A save is due: an order given, or a wave broken, since the last.
    pub fn save_due(&mut self) -> bool {
        let m = (self.d.orders.len(), self.d.broken);
        m != std::mem::replace(&mut self.saved_mark, m)
    }

    /// A defense put away, taken up again: from its state as it stood (defense.state — under any rules since), else
    /// fought over from its orders if they still play the same defense; neither — none. `begin` puts it in the
    /// picture.
    pub fn take_up(s: &Saved, state: Option<Defense>, done: &std::sync::atomic::AtomicU32) -> Option<Live> {
        match state {
            Some(d) => {
                let mut l = Live::new(s.class, s.leader, s.seed, s.heat, s.locked.clone(), &s.front, s.legacy.as_deref(), s.way.as_deref());
                l.d = d;
                Some(l.taken_up())
            }
            None if s.v == SAVE_V => Some(Live::resume(s, done)),
            None => None,
        }
    }

    /// A defense put away with no state, fought over again from its orders without a picture up to where it was
    /// (`done`: the round it has come to, for the screen that waits) — only under the rules it was put away with.
    pub fn resume(s: &Saved, done: &std::sync::atomic::AtomicU32) -> Live {
        let mut l = Live::new(s.class, s.leader, s.seed, s.heat, s.locked.clone(), &s.front, s.legacy.as_deref(), s.way.as_deref());
        let mut orders = s.orders.iter().peekable();
        loop {
            while let Some((_, o)) = orders.next_if(|(r, _)| *r <= l.d.bt.round) {
                l.d.order(o.clone());
            }
            if l.d.bt.round >= s.round || l.d.over {
                break;
            }
            let round = l.d.bt.round;
            l.d.step();
            if l.d.bt.round == round {
                break;
            }
            if let Some(g) = l.d.bt.log.as_mut() {
                g.clear();
            }
            done.store(l.d.bt.round, std::sync::atomic::Ordering::Relaxed);
        }
        l.taken_up()
    }

    /// A defense taken up, made ready for the picture: the long dead stay out of it; a growth chosen after a boss and
    /// not yet taken is offered again, the lull's panel opened again.
    fn taken_up(mut self) -> Live {
        let l = &mut self;
        l.d.pause = false;
        l.saved_mark = (l.d.orders.len(), l.d.broken);
        l.died = l.d.bt.units.iter().map(|u| (!u.alive).then_some(0)).collect();
        l.pushed = CORPSE + 1;
        l.first = CORPSE + 1;
        l.shown_broken = l.d.broken;
        l.won_told = l.d.won;
        if !l.d.growth.is_empty() {
            l.panel = Panel::Growth;
        } else if l.d.lull.is_some() {
            l.open_lull();
        }
        self
    }

    /// The picture begun: an empty record, the first round fought.
    pub fn begin(&mut self, demo: &mut Demo) {
        let mut rec = Record::live(&self.d.bt, self.seed);
        rec.veins = self.d.veins.iter().map(|&(x, y, _)| (x, y)).collect();
        demo.rec = rec;
        demo.sparks = (vec![], vec![]);
        demo.cues = vec![];
        demo.view.frame = 0.0;
        demo.view.paused = false;
        demo.view.end = None;
        demo.view.place = None;
        demo.view.picked = None;
        demo.view.fresh.clear();
        self.step(demo);
    }

    /// The states as the picture shows them: a building's level, a ruin built again gone (it stands in a new body),
    /// the long dead let go.
    fn patch(&self, sts: &mut [State]) {
        for b in &self.d.buildings {
            if let Some(s) = sts.get_mut(b.unit) {
                s.level = b.level;
            }
        }
        for (u, s) in sts.iter_mut().enumerate() {
            let Some(unit) = self.d.bt.units.get(u) else { continue };
            if unit.t.has(Trait::Building) {
                if !s.alive && !self.d.buildings.iter().any(|b| b.unit == u) {
                    s.present = false;
                }
                continue;
            }
            if self.died.get(u).copied().flatten().is_some_and(|r| self.pushed > r + CORPSE) {
                s.present = false;
            }
        }
    }

    /// One round of the defense fought and put in the picture.
    fn step(&mut self, demo: &mut Demo) {
        let mut before = playback::states(&self.d.bt);
        self.patch(&mut before);
        // (the lull — a defense taken up in it: the field as it stands, the round not fought till the dawn)
        let (going, laid) = match self.ahead.take().and_then(|rx| rx.recv().ok()) {
            Some((d, going)) => {
                self.d = d;
                (going, true)
            }
            None if self.d.lull.is_some() => (true, false),
            None => (self.d.step(), false),
        };
        self.pushed += 1;
        self.died.resize(self.d.bt.units.len(), None);
        for (u, unit) in self.d.bt.units.iter().enumerate() {
            if !unit.alive && self.died[u].is_none() {
                self.died[u] = Some(self.pushed);
            }
        }
        let mut after = playback::states(&self.d.bt);
        self.patch(&mut after);
        let rec = &mut demo.rec;
        let r = rec.push(&self.d.bt, before, after, 0) / FR;
        if let Some(l) = self.d.bt.log.as_mut() {
            l.clear();
        }
        if !going {
            rec.outcome = sim::Outcome { winner: Some(1), rounds: self.pushed, hp_left: [0.0, 1.0] };
        }
        let (nums, fx) = rec.sparks_in(r as usize..r as usize + 1);
        demo.sparks.0.extend(nums);
        demo.sparks.1.extend(fx);
        demo.cues.extend(rec.cues_in(r as usize..r as usize + 1));
        // a wave broken: the picture stops at the end of this round for the player to build
        if std::mem::take(&mut self.d.pause) {
            self.stops.push(self.pushed);
        }
        self.fresh.clear();
        if !laid {
            render::lay_ahead(&demo.assets, &demo.rec);
        }
        self.think_ahead(demo);
    }

    /// The next round started on a copy in another thread; the ground it leaves laid there too, for the picture (the
    /// record runs only a few frames ahead of it).
    fn think_ahead(&mut self, demo: &Demo) {
        if self.ahead.is_some() || self.d.over || self.d.lull.is_some() {
            return;
        }
        let mut d = self.d.clone();
        let lay = render::LayAhead::new(&demo.assets, &demo.rec);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let going = d.step();
            let job = lay.and_then(|l| l.claim(playback::Lying::of(&d.bt)));
            let _ = tx.send((d, going));
            if let Some(job) = job {
                job.lay();
            }
        });
        self.ahead = Some(rx);
    }

    /// The defense to be changed by hand: the round fought ahead on it as it was is let go.
    pub fn d_mut(&mut self) -> &mut Defense {
        self.ahead = None;
        &mut self.d
    }

    /// Before a tick: the record runs ahead of the picture by at least a round (none past the core's fall).
    pub fn feed(&mut self, demo: &mut Demo) {
        self.think_ahead(demo);
        // (the lull waits for its dawn: no rounds)
        while !self.d.over && self.d.lull.is_none() && demo.view.frame as i32 + demo.view.speed as i32 + 2 >= demo.rec.frames() {
            self.step(demo);
        }
    }

    /// After a tick: the oldest round let go once the picture is past it; the picture stopped where a wave was broken;
    /// the end once the core's fall has played out.
    pub fn after(&mut self, demo: &mut Demo, now: f32) -> Option<Do> {
        while demo.rec.rounds.len() > KEEP && demo.view.frame as i32 >= 2 * FR {
            demo.rec.drop_first();
            self.first += 1;
            demo.view.frame -= FR as f32;
            for n in &mut demo.sparks.0 {
                n.start -= FR;
                n.end -= FR;
            }
            demo.sparks.0.retain(|n| n.end > -FR);
            for e in &mut demo.sparks.1 {
                e.start -= FR;
            }
            demo.sparks.1.retain(|e| e.start > -2 * FR);
            for c in &mut demo.cues {
                c.frame -= FR;
            }
            demo.cues.retain(|c| c.frame > -FR);
        }
        // the round a stop is after: pushed round k is the record's k - first - 1
        if let Some(&s) = self.stops.first() {
            let end = (s as i32 - self.first as i32) * FR - 1;
            if demo.view.frame as i32 >= end {
                self.stops.remove(0);
                demo.view.frame = end as f32;
                demo.view.paused = true;
                self.shown_broken = self.d.broken;
                if let Some(i) = self.d.summaries.len().checked_sub(1) {
                    self.told = Some((now, i, self.d.shop.is_some() && self.d.trader_until > self.d.bt.round));
                }
                if self.d.won && !self.won_told {
                    self.won_told = true;
                    self.panel = Panel::Won;
                } else if !self.d.growth.is_empty() {
                    self.panel = Panel::Growth;
                } else if self.d.lull.is_some() {
                    self.open_lull();
                }
            }
        }
        // the lull: the picture waits at its stop for the dawn
        if self.d.lull.is_some() && self.stops.is_empty() {
            demo.view.paused = true;
        }
        if self.d.over && demo.view.frame as i32 >= demo.rec.frames() + 20 {
            return Some(Do::Over);
        }
        None
    }

    /// The cell under a point of the field (its art pixels), and a building of footprint `f` centred on it.
    pub fn cell_at(fx: f32, fy: f32, f: i32) -> (i32, i32) {
        let cx = (fx - playback::X0) / playback::CW;
        let cy = (fy - playback::Y0) / playback::CH;
        ((cx - f as f32 / 2.0 + 0.5).floor() as i32, (cy - f as f32 / 2.0 + 0.5).floor() as i32)
    }

    /// The building standing (or fallen) under a point of the field.
    pub fn building_at(&self, fx: f32, fy: f32) -> Option<usize> {
        let (cx, cy) = (((fx - playback::X0) / playback::CW).floor() as i32, ((fy - playback::Y0) / playback::CH).floor() as i32);
        self.d.buildings.iter().enumerate().rev().find_map(|(b, bl)| {
            let u = &self.d.bt.units[bl.unit];
            (cx >= u.x && cx < u.x + u.fp() && cy >= u.y && cy < u.y + u.fp()).then_some(b)
        })
    }

    /// The body (not a building, a wall, a cloud or a ghost) under a point of the field as the picture shows it now:
    /// its index in the battle.
    pub fn body_at(&self, demo: &Demo, fx: f32, fy: f32) -> Option<usize> {
        let (cx, cy) = (((fx - playback::X0) / playback::CW).floor() as i32, ((fy - playback::Y0) / playback::CH).floor() as i32);
        let rec = &demo.rec;
        let f = (demo.view.frame as i32).clamp(0, rec.frames() - 1);
        let round = rec.rounds.get((f / FR) as usize)?;
        // where it is drawn: past the round's middle, nearer where it walks to
        let at = |id: usize| if f % FR >= FR / 2 { round.after[id] } else { round.before[id] };
        let shown = |id: usize| {
            let info = &rec.units[id];
            let s = rec.state_at(id, f);
            info.building.is_none() && !info.wall && !info.cloud && !info.ghost && id < self.d.bt.units.len() && s.present && s.alive
        };
        // the biggest first: a leader over the bodies round its feet
        (0..round.before.len().min(round.after.len()).min(rec.units.len()))
            .filter(|&id| {
                let s = at(id);
                shown(id) && cx >= s.x && cx < s.x + s.fp.max(1) && cy >= s.y && cy < s.y + s.fp.max(1)
            })
            .max_by_key(|&id| (at(id).fp, rec.units[id].leader, std::cmp::Reverse(id)))
    }

    /// Every body of `u`'s side on the field as the picture shows it now, as a roster (the leader first, the rest a
    /// row a kind and size), with how each of them alone in its row stands; and the row of `u`.
    pub fn side_sheet(&self, demo: &Demo, u: usize) -> (String, Vec<crate::screens::SheetItem>, usize) {
        use crate::screens::SheetItem;
        let rec = &demo.rec;
        let f = (demo.view.frame as i32).clamp(0, rec.frames() - 1);
        let Some(round) = rec.rounds.get((f / FR) as usize) else { return (String::new(), vec![], 0) };
        let side = rec.units[u].side;
        let foe = side != 0;
        let mut ids: Vec<usize> = (0..round.before.len().min(rec.units.len()).min(self.d.bt.units.len()))
            .filter(|&id| {
                let (s, info) = (rec.state_at(id, f), &rec.units[id]);
                info.side == side && s.present && s.alive && info.building.is_none() && !info.wall && !info.cloud && !info.ghost
            })
            .collect();
        ids.sort_by_key(|&id| (!rec.units[id].leader, std::cmp::Reverse(rec.units[id].max_hp), id));
        // (row, its bodies)
        let mut rows: Vec<(SheetItem, Vec<usize>)> = vec![];
        for id in ids {
            let body = &self.d.bt.units[id].t;
            let member = self.d.member_of(id).filter(|&m| m < self.d.run.army.len());
            // a golem is a row of its own (its modules its own); the rest by kind and size
            let alone = body.golem || rec.units[id].leader;
            if !alone {
                if let Some(r) = rows.iter_mut().find(|(it, ids)| !ids.iter().any(|&j| rec.units[j].leader || self.d.bt.units[j].t.golem) && it.t.name == body.name && it.t.hp == body.hp) {
                    r.0.n += 1;
                    r.1.push(id);
                    continue;
                }
            }
            let mut it = SheetItem::of(body, 1, foe);
            if let Some(m) = member {
                it.carried = crate::screens::sheet_lines(&self.d.run, &self.d.run.army[m]);
            }
            rows.push((it, vec![id]));
        }
        let mut sel = 0;
        for (k, (it, ids)) in rows.iter_mut().enumerate() {
            if ids.contains(&u) {
                sel = k;
            }
            // how it stands: the one looked at, or one alone in its row
            let who = if ids.contains(&u) { Some(u) } else if ids.len() == 1 { Some(ids[0]) } else { None };
            if let Some(id) = who {
                // (its health at most as the battle has it now: a body grown at the feast has more than it came with)
                let hp = rec.state_at(id, f).hp.max(0);
                let max = self.d.bt.units.get(id).map_or(rec.units[id].max_hp, |u| u.t.hp).max(hp).max(1);
                let col = if hp * 3 < max { RED } else if hp * 3 < max * 2 { GOLD } else { INK };
                let st = rec.state_at(id, f);
                let mut now = tf("sheet.now", &[("hp", &hp.to_string()), ("max", &max.to_string())]);
                // Пир: a body grown on the field says so
                if st.growth > 0 && !rec.units[id].leader {
                    now += &tf("sheet.fed", &[("n", &st.growth.to_string())]);
                }
                it.state = Some((now, col));
            }
        }
        let title = if foe { t("inspect.enemy") } else { t("army.title") };
        (title, rows.into_iter().map(|(it, _)| it).collect(), sel)
    }

    /// The ghost of the building being placed at a point of the field.
    pub fn ghost(&self, fx: f32, fy: f32) -> Option<Place> {
        let key = self.placing.as_ref()?;
        let f = sim::battle::footprint(data::building(key).body.size);
        let (x, y) = Self::cell_at(fx, fy, f);
        Some(Place { key: key.clone(), x, y, fp: f, ok: self.d.can_build(key, x, y), zone: sim::battle::ZONE })
    }

    /// An order given: true if it was taken.
    pub fn order(&mut self, o: Order) -> bool {
        let place = match &o {
            Order::Build { key, x, y } => Some(Place { key: key.clone(), x: *x, y: *y, fp: sim::battle::footprint(data::building(key).body.size), ok: true, zone: 0 }),
            _ => None,
        };
        let ok = self.d_mut().order(o);
        if let (true, Some(p)) = (ok, place) {
            self.fresh.push(p);
        }
        ok
    }

    /// The wave the screen speaks of: the one on the field (or last sent), and the one to come.
    pub fn wave_line(&mut self) -> (String, String) {
        let c = self.d.coming();
        let kind = |k: Kind| t(match k {
            Kind::Boss => "def.kind.boss",
            Kind::Elite => "def.kind.elite",
            _ => "def.kind.fight",
        });
        let n = self.d.wave;
        if let Some(lull) = &self.d.lull {
            let sub = tf("lull.line", &[("n", &lull.left), ("f", &t(&format!("faction.{}", c.faction)))]);
            return (t("lull.title"), sub);
        }
        if n == 0 {
            let sub = tf("def.first", &[("f", &t(&format!("faction.{}", c.faction))), ("r", &self.d.next_wave.saturating_sub(self.d.bt.round))]);
            return (t("def.calm"), sub);
        }
        let k = match n % BOSS_EVERY {
            0 => Kind::Boss,
            sim::defense::ELITE_AT => Kind::Elite,
            _ => Kind::Fight,
        };
        if n == HOLD {
            return (t("def.final"), t("def.final.sub"));
        }
        let act = ((n - 1) / BOSS_EVERY) as usize;
        let f = self.d.run.acts.get(act).cloned().unwrap_or_default();
        let mut sub = format!("{} · {}", t(&format!("faction.{f}")), kind(k));
        if let Some(dk) = &self.d.design {
            sub.push_str(&format!(" · {}", t(&format!("design.{f}.{dk}"))));
        }
        let _ = c;
        (tf("def.wave", &[("n", &n)]), sub)
    }
}

// ---------------------------------------------------------------- the screen

/// What the defense screen asks for (the game does it).
pub enum Act {
    Place(String),
    Build(String, i32, i32),
    Pick(Option<usize>),
    Upgrade(usize),
    /// A building's fork taken at II (its first or second way).
    Fork(usize, u8),
    Restore(usize),
    Cast(String),
    Charge,
    Call,
    Panel(Panel),
    Buy(usize, Option<Target>),
    Choose(usize),
    BuyArtifact(usize),
    Reroll,
    Grow(String),
    Pause,
    Speed,
    /// The lull: a deed taken, a deed done opened again, a page, the field under it, the dawn.
    Shift(Shift),
    Open(Shift),
    Page(Page),
    Field,
    Dawn,
    /// The scouting's road; the sortie's squad (a golem in or out, the brood), its option.
    Road(usize),
    Squad(usize),
    Brood(u8),
    Sortie(usize),
    /// A find: asked where it goes, taken (an index past them — left).
    ChooseFind(usize),
    TakeFind(usize, Option<Target>),
    /// The workshop's cell clicked (a golem, its cell); the molt's mutation digested.
    Socket(usize, usize),
    Digest(String),
    /// The lull's building shift: a building pulled down.
    Demolish(usize),
    /// A body on the field looked at: its side's roster (its title, its rows, the row of the body).
    Look(String, Vec<crate::screens::SheetItem>, usize),
    /// The victory: on for the record (true) or the defense ended a victory.
    GoOn(bool),
}

fn ci(c: Class) -> usize {
    match c {
        Class::Foundry => 0,
        Class::Swarm => 1,
    }
}

fn currency_icon(c: Class) -> &'static str {
    match c {
        Class::Foundry => "glyph/металл",
        Class::Swarm => "glyph/биомасса",
    }
}

fn accent(c: Class) -> [u8; 3] {
    match c {
        Class::Foundry => [255, 190, 110],
        Class::Swarm => ui::ACID2,
    }
}

/// A building's picture at half its size, for its card (made once a key).
fn thumb(a: &Assets, key: &str) -> Option<Image> {
    let s = a.sprites.get(&render::building_sprite(key, 1, false))?;
    Some(s.img.halved())
}

/// The top of the screen: the wave on the left; the money, what holds the army and the speed to the right.
/// The defense put away being fought over again: the field dark, how far it has come.
fn resuming(cv: &mut Image, a: &Assets, r: &crate::game::Resuming) {
    let (x, y, w, h) = cv.all();
    cv.fill(x, y, w, h, [8, 6, 10, 255]);
    let done = r.done.load(std::sync::atomic::Ordering::Relaxed).min(r.to);
    let p = (done as u64 * 100 / r.to.max(1) as u64) as u32;
    a.fonts["text16"].draw(cv, &tf("def.loading", &[("p", &p)]), 480, 236, PALE, Some(EDGE), Align::Center, 1.0);
    let bar = Rect::new(330, 266, 300, 8);
    cv.fill(bar.x, bar.y, bar.w, bar.h, [40, 30, 34, 255]);
    cv.fill(bar.x, bar.y, bar.w * p as i32 / 100, bar.h, [196, 150, 82, 255]);
}

/// The hero's trials not yet passed (`open` — the ways the profile has), under the top bar on the left: the way each
/// opens and how far its deed is done this defense; under the mouse, the deed in words and what the way gives.
fn trials(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live, open: &[String]) {
    ui.at(cv, At::TopLeft);
    let d = &l.d;
    let mut y = TOP + 8;
    for w in data::ways_of(d.leader()) {
        if open.contains(&w.key) {
            continue;
        }
        let (have, need) = d.trial(w);
        let met = have >= need;
        let name = t(&format!("way.{}", w.key));
        let s = if met { tf("def.trial.met", &[("w", &name)]) } else { tf("def.trial", &[("w", &name), ("n", &have.min(need)), ("all", &need)]) };
        let tw = a.fonts["text16"].width(&s);
        let r = Rect::new(8, y - 3, tw + 16, 24);
        let (hot, _) = ui.hot(&format!("d_trial_{}", w.key), r);
        cv.fill(r.x, r.y, r.w, r.h, [20, 16, 20, if hot { 230 } else { 170 }]);
        ui::text(cv, a, &s, r.x + 8, y, if met { GOLD } else { MUTED }, Align::Left);
        if hot {
            let trial = tf(&format!("way.{}.trial", w.key), &[("n", &w.n)]);
            ui.tooltip(vec![
                (name.clone(), GOLD),
                (tf("map.way.trial.now", &[("t", &trial)]), INK),
                (t(&format!("way.{}.l", w.key)), MUTED),
                (t(if met { "def.trial.tip.met" } else { "def.trial.tip" }), MUTED),
            ]);
        }
        y += 28;
    }
    ui.at(cv, At::Top);
}

fn top(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &mut Live, paused: bool, speed: u32) -> Option<Act> {
    let cls = l.class();
    ui.at(cv, At::TopLeft);
    match cls {
        Class::Foundry => ui.piece(cv, a, "foundry/wing", Rect::new(0, 0, cv.w, TOP), 1.0),
        Class::Swarm => render::across(cv, a, "swarm/wing", 0),
    }
    let mut act = None;
    ui.at(cv, At::TopRight);
    // the speed: the pause and ×1/×2/×4
    let pr = Rect::new(904, 8, 46, 28);
    let (po, _) = ui.hot("d_pause", pr);
    cv.fill(pr.x, pr.y, pr.w, pr.h, if paused { [120, 60, 30, 230] } else { [20, 16, 20, if po { 240 } else { 190 }] });
    if paused {
        // a play triangle, drawn (the fonts have no ▶)
        let c = if po { GOLD } else { INK };
        let (x0, mid) = (pr.cx() - 4, pr.y + pr.h / 2);
        for col in 0..9 {
            let half = 7 - col * 7 / 9;
            cv.fill(x0 + col - 1, mid - half - 1, 1, 2 * half + 3, [EDGE[0], EDGE[1], EDGE[2], 255]);
        }
        for col in 0..8 {
            let half = 6 - col * 6 / 8;
            cv.fill(x0 + col, mid - half, 1, 2 * half + 1, [c[0], c[1], c[2], 255]);
        }
    } else {
        a.fonts["title16"].draw(cv, "II", pr.cx(), pr.y + 5, if po { GOLD } else { INK }, Some(EDGE), Align::Center, 1.0);
    }
    if ui.clicked(pr) {
        act = Some(Act::Pause);
    }
    if po {
        ui.tooltip(vec![(t("def.pause.tip"), INK)]);
    }
    let sr = Rect::new(852, 8, 46, 28);
    let (so, _) = ui.hot("d_speed", sr);
    cv.fill(sr.x, sr.y, sr.w, sr.h, [20, 16, 20, if so { 240 } else { 190 }]);
    a.fonts["title16"].draw(cv, &format!("×{speed}"), sr.cx(), sr.y + 5, if so { GOLD } else { INK }, Some(EDGE), Align::Center, 1.0);
    if ui.clicked(sr) {
        act = Some(Act::Speed);
    }
    if so {
        ui.tooltip(vec![(t("def.speed.tip"), INK)]);
    }
    let mut x = 838;
    // the line: the waves broken of fifteen, then the record
    // (Сход broken — the defense won; waves after it broken while it stands — not yet)
    let won = l.d.won && l.shown_broken >= HOLD;
    let held = if won {
        tf("def.record", &[("n", &l.shown_broken)])
    } else if l.shown_broken >= HOLD {
        tf("def.final.stands", &[("n", &l.shown_broken)])
    } else {
        tf("def.held", &[("n", &l.shown_broken), ("all", &HOLD)])
    };
    ui::text(cv, a, &held, x, 14, if won { GOLD } else { MUTED }, Align::Right);
    let hw = a.fonts["text16"].width(&held);
    if ui.hot("d_held", Rect::new(x - hw, 8, hw, 28)).0 {
        ui.tooltip(vec![(t("def.held.tip"), INK)]);
    }
    x -= hw + 20;
    // what holds the army: the Foundry's power and leadership, the swarm's limit
    let d = &l.d;
    let mut holds: Vec<(String, String, bool)> = vec![];
    match cls {
        Class::Foundry => {
            let all = data::defense().power - if d.run.burdened(sim::run::Burden::Lean) { 2 } else { 0 };
            let gen: i32 = d.buildings.iter().filter(|b| !b.ruined && d.power_of(&b.key) < 0).map(|b| -d.power_of(&b.key)).sum();
            holds.push((tf("def.power", &[("n", &d.power_free()), ("all", &(all + gen))]), t("def.power.tip"), d.power_free() <= 0));
            // the Father: his leadership welded onto the Colossus (Наплавка); a count of golems only with his foundry
            // awake (the golems it casts take theirs off him)
            let father = data::defense().no_cast.iter().any(|k| k == d.leader());
            if !father || d.run.forge_awake {
                holds.push((tf("bar.lead", &[("n", &d.run.lead_used()), ("all", &d.run.lead_cap())]), t("bar.lead.tip"), d.run.lead_used() >= d.run.lead_cap()));
            }
            if father {
                holds.push((tf("bar.weld", &[("n", &d.welded())]), t("bar.weld.tip"), false));
            }
        }
        Class::Swarm => {
            let n = d.bt.points_of(0);
            holds.push((tf("bar.limit", &[("n", &n), ("all", &d.run.limit())]), t("def.limit.tip"), n >= d.run.limit()));
        }
    }
    for (i, (s, tip, full)) in holds.iter().enumerate() {
        ui::text(cv, a, s, x, 14, if *full { GOLD } else { MUTED }, Align::Right);
        let w = a.fonts["text16"].width(s);
        if ui.hot(&format!("d_hold{i}"), Rect::new(x - w, 8, w, 28)).0 {
            ui.tooltip(vec![(tip.clone(), INK)]);
        }
        x -= w + 20;
    }
    let m = d.run.money.to_string();
    a.fonts["title16"].draw(cv, &m, x, 13, GOLD, Some(EDGE), Align::Right, 1.0);
    ui.money_at = (x - a.fonts["title16"].width(&m) / 2 + ui.ox, 30 + ui.oy);
    x -= a.fonts["title16"].width(&m) + 26;
    ui.icon(cv, a, currency_icon(cls), x, 12, 2, 1.0);
    if ui.hot("d_money", Rect::new(x, 8, 26 + a.fonts["title16"].width(&m), 28)).0 {
        ui.tooltip(vec![(t(&format!("cur.{}", ci(cls))), GOLD), (t(&format!("def.money.tip.{}", ci(cls))), INK)]);
    }
    // the wave's title and line on the left, in what the right leaves them: a long title smaller, the line cut short
    // (whole in its tip)
    let right = x + ui.ox;
    ui.at(cv, At::TopLeft);
    let room = right - ui.ox - 16 - 16;
    let (title, sub) = l.wave_line();
    let c = match cls {
        Class::Foundry => ui::TITLE_F,
        Class::Swarm => ui::TITLE_S,
    };
    // the big title if the whole line goes beside it, else the smaller one (the line says what matters: the faction,
    // the rounds to the wave)
    let sw = a.fonts["text16"].width(&sub);
    let px = if a.fonts["title24"].width(&title) + 16 + sw <= room { 24 } else { 16 };
    let w = a.fonts[if px == 24 { "title24" } else { "title16" }].width(&title);
    ui::heading(cv, a, &title, 16, if px == 24 { 8 } else { 13 }, px, c, Align::Left);
    let short = cut_to(a, &sub, room - w - 16);
    ui::text(cv, a, &short, 16 + w + 16, 14, accent(cls), Align::Left);
    if short != sub && ui.hot("d_title", Rect::new(16, 8, w + 16 + a.fonts["text16"].width(&short), 28)).0 {
        ui.tooltip(vec![(title.clone(), GOLD), (sub.clone(), INK)]);
    }
    act
}

/// `s` as much of it as goes into `w` pixels of the text font, cut with «…» (nothing, if not even that goes).
fn cut_to(a: &Assets, s: &str, w: i32) -> String {
    let f = &a.fonts["text16"];
    if f.width(s) <= w {
        return s.to_string();
    }
    let mut cs: Vec<char> = s.chars().collect();
    while !cs.is_empty() {
        cs.pop();
        let t: String = cs.iter().collect::<String>().trim_end().to_string() + "…";
        if f.width(&t) <= w {
            return t;
        }
    }
    String::new()
}

/// The words of a building: its name, what it does, what it costs and eats, where it may go.
fn building_tip(l: &Live, key: &str) -> Vec<(String, [u8; 3])> {
    let def = data::building(key);
    let cls = l.class();
    let mut v = vec![(t(&format!("bld.{key}")), GOLD), (t(&format!("bld.{key}.l")), INK)];
    let cur = t(&format!("cur.gen.{}", ci(cls)));
    let mut line = tf("def.price", &[("n", &l.d.price(key)), ("cur", &cur)]);
    let pw = l.d.power_of(key);
    if cls == Class::Foundry && pw != 0 {
        line.push_str(" · ");
        line.push_str(&if pw > 0 { tf("def.eats", &[("n", &pw)]) } else { tf("def.gives", &[("n", &-pw)]) });
    }
    v.push((line, MUTED));
    if def.mine {
        v.push((t("def.on_vein"), [230, 190, 110]));
    }
    if def.leader.is_some() {
        v.push((t("def.own"), [196, 160, 240]));
    }
    if cls == Class::Swarm {
        v.push((t("def.grown"), MUTED));
    }
    v
}

/// The bottom: a card for each building that can be built, the Foundry's casting, the orders.
fn bottom(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live, thumbs: &mut Vec<(String, Image)>) -> Option<Act> {
    let cls = l.class();
    ui.at(cv, At::BottomLeft);
    let y0 = crate::render::H - BAR;
    let bar = Rect::new(0, y0, cv.w, BAR);
    cv.fill(bar.x, bar.y, bar.w, bar.h, [14, 10, 16, 232]);
    cv.fill(bar.x, bar.y, bar.w, 2, match cls {
        Class::Foundry => [150, 104, 54, 255],
        Class::Swarm => [96, 150, 52, 255],
    });
    let mut act = None;
    let d = &l.d;
    let mut x = 10;
    // the cards squeezed to leave the orders' column room (the layout's, pressed to the right edge)
    let kinds = d.castable();
    let (nb, nc) = (d.buildable().len() as i32, kinds.len() as i32);
    let room = cv.w - (960 - 784) - 8;
    let need = 10 + nb * 60 + if nc > 0 { 10 + nc * 44 } else { 0 };
    let (bstep, cstep) = if need <= room {
        (60, 44)
    } else {
        let k = room as f32 / need as f32;
        (((60.0 * k) as i32).max(46), ((44.0 * k) as i32).max(34))
    };
    for def in d.buildable() {
        let key = def.key.as_str();
        let r = Rect::new(x, y0 + 10, bstep - 4, 86);
        let price = d.price(key);
        let money = d.run.money >= price;
        let power = cls != Class::Foundry || d.power_free() >= d.power_of(key);
        let own_up = def.leader.is_some() && d.buildings.iter().any(|b| !b.ruined && b.key == key);
        let on = money && power && !own_up && !d.over;
        let chosen = l.placing.as_deref() == Some(key);
        let (over, _, hit) = ui.card(cv, a, cls, &format!("b_{key}"), r, if chosen { "hi" } else if on { "normal" } else { "locked" }, on);
        if !thumbs.iter().any(|(k, _)| k == key) {
            if let Some(img) = thumb(a, key) {
                thumbs.push((key.to_string(), img));
            }
        }
        if let Some((_, img)) = thumbs.iter().find(|(k, _)| k == key) {
            // the building in the card, its foot on the card's floor, a big one cut at the top
            let (iw, ih) = (img.w.min(r.w - 6), img.h.min(r.h - 24));
            let sx = (img.w - iw) / 2;
            let sy = img.h - ih;
            cv.blit_region(img, sx, sy, iw, ih, r.cx() - iw / 2, r.y + r.h - 22 - ih, false, if on { 1.0 } else { 0.45 });
        }
        let ps = price.to_string();
        let pw = a.fonts["text16"].width(&ps) + 20;
        ui.icon(cv, a, currency_icon(cls), r.cx() - pw / 2, r.y + r.h - 19, 1, if on { 1.0 } else { 0.5 });
        a.fonts["text16"].draw(cv, &ps, r.cx() - pw / 2 + 14, r.y + r.h - 21, if money { GOLD } else { RED }, Some(EDGE), Align::Left, 1.0);
        if cls == Class::Foundry && d.power_of(key) != 0 {
            let p = d.power_of(key);
            let pw = if p > 0 { format!("−{p}") } else { format!("+{}", -p) };
            a.fonts["text16"].draw(cv, &pw, r.x + r.w - 5, r.y + 3, if power { [150, 200, 255] } else { RED }, Some(EDGE), Align::Right, 1.0);
        }
        if over {
            let mut tip = building_tip(l, key);
            if !money {
                tip.push((tf("def.no_money", &[("cur", &t(&format!("cur.gen.{}", ci(cls))))]), RED));
            } else if !power {
                tip.push((t("def.no_power"), RED));
            } else if own_up {
                tip.push((t("def.own_up"), RED));
            }
            ui.tooltip(tip);
        }
        if hit {
            act = Some(Act::Place(key.to_string()));
        }
        x += bstep;
    }
    // the Foundry's casting, the swarm's hatching for metal: a body each — the faction's shared (the Foundry's five
    // frames; not the Father's while his foundry sleeps) and the leader's own — its price, the queue
    if !kinds.is_empty() {
        x += 10;
        let font = &a.fonts["text16"];
        font.draw(cv, &t(if cls == Class::Foundry { "def.cast" } else { "def.hatch" }), x, y0 + 6, MUTED, Some(EDGE), Align::Left, 1.0);
        if cls == Class::Foundry && (!d.queue.is_empty() || d.buildings.iter().any(|b| b.casting.is_some())) {
            let n = d.queue.len() + d.buildings.iter().filter(|b| b.casting.is_some()).count();
            font.draw(cv, &tf("def.queue", &[("n", &n)]), x + nc * cstep - 4, y0 + 6, GOLD, Some(EDGE), Align::Right, 1.0);
        }
        let own = sim::defense::own_units(d.leader());
        for (i, key) in kinds.iter().enumerate() {
            let key = key.as_str();
            let r = Rect::new(x + i as i32 * cstep, y0 + 26, cstep - 4, 70);
            let on = d.can_cast(key);
            let body = data::unit(key);
            let mine = own.iter().any(|k| k == key);
            let (over, _, hit) = ui.card(cv, a, cls, &format!("c_{key}"), r, if on { "normal" } else { "locked" }, on);
            let mut pic = Image::clear(r.w - 6, r.h - 22);
            let (pw, ph) = (pic.w, pic.h);
            crate::screens::small(&mut pic, a, &body, pw / 2, ph - 2, false, !on);
            cv.blit(&pic, r.x + 3, r.y + 3, false, 1.0);
            let p = d.cast_price(key);
            a.fonts["text16"].draw(cv, &p.to_string(), r.cx(), r.y + r.h - 20, if d.run.money >= p { GOLD } else { RED }, Some(EDGE), Align::Center, 1.0);
            // a leader's own marked on its card: a notch of his colour in the corner
            if mine {
                cv.fill(r.x + r.w - 9, r.y + 3, 6, 6, [214, 170, 80, 255]);
                cv.fill(r.x + r.w - 8, r.y + 4, 4, 4, [120, 40, 30, 255]);
            }
            if over {
                let mut tip = vec![(crate::text::name(&body.name), GOLD)];
                if mine {
                    tip.push((tf("def.own", &[("who", &crate::text::name(&data::unit(d.leader()).name))]), MUTED));
                    tip.push((t(&format!("own.{key}.l")), INK));
                }
                tip.push(match cls {
                    Class::Foundry => (tf("def.cast.tip", &[("n", &p), ("cur", &t("cur.gen.0")), ("lead", &sim::run::Run::lead_cost(&body))]), INK),
                    Class::Swarm => (
                        tf("def.hatch.tip", &[("n", &p), ("cur", &t("cur.gen.1")), ("pts", &sim::battle::body_points(&body)), ("have", &d.own_count(key)), ("most", &data::defense().own_most)]),
                        INK,
                    ),
                });
                ui.tooltip(tip);
            }
            if hit {
                act = Some(Act::Cast(key.to_string()));
            }
        }
    }
    // the orders, a column pressed to the right
    ui.at(cv, At::BottomRight);
    let font = &a.fonts["text16"];
    let mut by = y0 + 8;
    let mut button = |ui: &mut Ui, cv: &mut Image, id: &str, label: &str, on: bool, lit: bool, tip: Vec<(String, [u8; 3])>| -> bool {
        let r = Rect::new(784, by, 166, 28);
        by += 32;
        let (over, k) = ui.hot(id, r);
        let base: [u8; 4] = if !on {
            [30, 26, 30, 200]
        } else if lit {
            [120, 52, 26, 240]
        } else {
            [44, 32, 30, (220.0 + 30.0 * k) as u8]
        };
        cv.fill(r.x, r.y, r.w, r.h, base);
        cv.fill(r.x, r.y + r.h - 2, r.w, 2, if on { [200, 140, 70, 255] } else { [60, 54, 56, 255] });
        font.draw(cv, label, r.cx(), r.y + 5, if !on { PALE } else if over { GOLD } else { INK }, Some(EDGE), Align::Center, 1.0);
        if over {
            ui.tooltip(tip);
        }
        on && ui.clicked(r)
    };
    let cr = d.charge_ready.saturating_sub(d.bt.round);
    let charge_tip = vec![(t("def.charge.tip"), INK)];
    let label = if d.charging() || cr == 0 { t("def.charge") } else { tf("def.charge.wait", &[("n", &cr)]) };
    if button(ui, cv, "d_charge", &label, d.can_charge(), d.charging(), charge_tip) {
        act = Some(Act::Charge);
    }
    let gain = d.call_gain();
    let pay = (gain as f32 * data::defense().call_pay).round() as i32;
    if button(ui, cv, "d_call", &tf("def.call", &[("n", &pay)]), gain > 0, false, vec![(t("def.call.tip"), INK)]) {
        act = Some(Act::Call);
    }
    if d.shop.is_some() {
        let left = d.trader_until.saturating_sub(d.bt.round);
        let label = tf(&format!("def.trader.{}", ci(cls)), &[("n", &left)]);
        if button(ui, cv, "d_trader", &label, true, l.panel == Panel::Trader, vec![(t(&format!("def.trader.tip.{}", ci(cls))), INK)]) {
            act = Some(Act::Panel(if l.panel == Panel::Trader { Panel::None } else { Panel::Trader }));
        }
    }
    // the placing's words over the bar
    if let Some(key) = &l.placing {
        ui.at(cv, At::BottomLeft);
        let s = tf("def.placing", &[("name", &t(&format!("bld.{key}")))]);
        let w = a.fonts["text16"].width(&s) + 24;
        cv.fill(10, y0 - 30, w, 24, [14, 10, 16, 220]);
        a.fonts["text16"].draw(cv, &s, 22, y0 - 27, INK, Some(EDGE), Align::Left, 1.0);
    }
    ui.at(cv, At::Middle);
    act
}

/// The building picked: its name, level, health, its words; its level up, or the ruin built again.
fn picked_panel(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live, b: usize) -> Option<Act> {
    let d = &l.d;
    let bl = d.buildings.get(b)?;
    let cls = l.class();
    let def = data::building(&bl.key);
    ui.at(cv, At::BottomRight);
    let font = &a.fonts["text16"];
    // its fork's words after its own; at I, a line over the two forks to choose from
    let fork = d.fork_of(b);
    let choose = !bl.ruined && bl.level == 1 && def.forks.len() == 2;
    let mut said = t(&format!("bld.{}.l", bl.key));
    if !fork.is_empty() {
        said = format!("{said} {}", t(&format!("bld.{}.f.{fork}.l", bl.key)));
    }
    // Куча хлама: what the Maniac's heap has piled up to hurl
    if bl.key == "svalka" {
        said = format!("{said} {}", tf("def.heap", &[("n", &bl.grown), ("max", &sim::defense::HEAP_MAX)]));
    }
    // the words whole: the panel grows up by the lines past three
    let words = font.wrap(&said, 290 - 32);
    let extra = 18 * (words.len() as i32 - 3).max(0) + if choose { 20 } else { 0 };
    let r = Rect::new(960 - 300, crate::render::H - BAR - 178 - extra, 290, 170 + extra);
    ui::plate(ui, cv, a, cls, r);
    let title = if fork.is_empty() {
        format!("{} {}", t(&format!("bld.{}", bl.key)), crate::screens::roman(bl.level))
    } else {
        format!("{} {} · {}", t(&format!("bld.{}", bl.key)), crate::screens::roman(bl.level), t(&format!("bld.{}.f.{fork}", bl.key)))
    };
    let tf_ = if a.fonts["title16"].width(&title) <= r.w - 32 { &a.fonts["title16"] } else { font };
    tf_.draw(cv, &title, r.x + 16, r.y + 12, accent(cls), Some(EDGE), Align::Left, 1.0);
    let u = &d.bt.units[bl.unit];
    let mut state = if bl.ruined { t("def.ruin") } else { tf("def.hp", &[("n", &u.hp.max(0)), ("all", &u.t.hp)]) };
    // a clutch's store of eggs till a wave is broken
    if let Some(n) = d.eggs_left(b) {
        state = format!("{state} · {}", tf("def.eggs", &[("n", &n)]));
    }
    font.draw(cv, &state, r.x + 16, r.y + 34, if bl.ruined { RED } else { MUTED }, Some(EDGE), Align::Left, 1.0);
    let mut y = r.y + 56;
    for line in words {
        font.draw(cv, &line, r.x + 16, y, INK, Some(EDGE), Align::Left, 1.0);
        y += 18;
    }
    let mut act = None;
    let cur = t(&format!("cur.gen.{}", ci(cls)));
    // the lull's building shift: pulled down for what was paid
    if d.can_demolish(b) {
        let dr = Rect::new(r.x + r.w - 120, r.y + 30, 104, 22);
        let (over, k) = ui.hot("d_demolish", dr);
        cv.fill(dr.x, dr.y, dr.w, dr.h, [70, 30, 26, (210.0 + 40.0 * k) as u8]);
        font.draw(cv, &tf("def.demolish", &[("n", &d.demolish_back(b))]), dr.cx(), dr.y + 2, if over { GOLD } else { INK }, Some(EDGE), Align::Center, 1.0);
        if over {
            ui.tooltip(vec![(t("def.demolish.tip"), INK)]);
        }
        if ui.clicked(dr) {
            act = Some(Act::Demolish(b));
        }
    }
    let by = r.y + r.h - 44;
    // level II is one of two ways: a button each, what it does under the mouse
    if choose {
        let p = d.upgrade_price(b);
        let can = d.run.money >= p && !d.over;
        font.draw(cv, &tf("def.fork", &[("n", &p), ("cur", &cur)]), r.x + 16, by - 20, if can { MUTED } else { RED }, Some(EDGE), Align::Left, 1.0);
        let half = (r.w - 32 - 8) / 2;
        for (i, f) in def.forks.iter().enumerate() {
            let fr = Rect::new(r.x + 16 + i as i32 * (half + 8), by, half, 30);
            let (over, k) = ui.hot(&format!("d_fork{i}"), fr);
            cv.fill(fr.x, fr.y, fr.w, fr.h, if can { [60, 40, 28, (220.0 + 30.0 * k) as u8] } else { [30, 26, 30, 200] });
            cv.fill(fr.x, fr.y + fr.h - 2, fr.w, 2, if can { [200, 140, 70, 255] } else { [60, 54, 56, 255] });
            let name = t(&format!("bld.{}.f.{f}", bl.key));
            font.draw(cv, &name, fr.cx(), fr.y + 6, if !can { PALE } else if over { GOLD } else { INK }, Some(EDGE), Align::Center, 1.0);
            if over {
                let mut tip = vec![(name.clone(), GOLD), (t(&format!("bld.{}.f.{f}.l", bl.key)), INK)];
                if !can {
                    tip.push((tf("def.no_money", &[("cur", &cur)]), RED));
                }
                ui.tooltip(tip);
            }
            if can && ui.clicked(fr) {
                act = Some(Act::Fork(b, i as u8 + 1));
            }
        }
        ui.at(cv, At::Middle);
        return act;
    }
    let br = Rect::new(r.x + 16, by, r.w - 32, 30);
    let (label, on, a2, why) = if bl.ruined {
        let p = d.restore_price(b);
        let can = d.restorable(b) && d.run.money >= p;
        let why = if !d.restorable(b) {
            t(if d.run.way == "w_scrap" || !d.allowed(&bl.key) { "def.no_restore.way" } else { "def.no_restore" })
        } else if d.run.money < p {
            tf("def.no_money", &[("cur", &cur)])
        } else {
            String::new()
        };
        (tf("def.restore", &[("n", &p)]), can, Act::Restore(b), why)
    } else if bl.level < MAX_LEVEL && !def.core {
        let p = d.upgrade_price(b);
        let can = d.run.money >= p && !d.over;
        (tf("def.upgrade", &[("n", &p), ("lv", &crate::screens::roman(bl.level + 1))]), can, Act::Upgrade(b), if can { String::new() } else { tf("def.no_money", &[("cur", &cur)]) })
    } else {
        (t(if def.core { "def.core" } else { "def.max" }), false, Act::Pick(None), String::new())
    };
    let (over, k) = ui.hot("d_up", br);
    cv.fill(br.x, br.y, br.w, br.h, if on { [60, 40, 28, (220.0 + 30.0 * k) as u8] } else { [30, 26, 30, 200] });
    cv.fill(br.x, br.y + br.h - 2, br.w, 2, if on { [200, 140, 70, 255] } else { [60, 54, 56, 255] });
    font.draw(cv, &label, br.cx(), br.y + 6, if !on { PALE } else if over { GOLD } else { INK }, Some(EDGE), Align::Center, 1.0);
    if over && !why.is_empty() {
        ui.tooltip(vec![(why, RED)]);
    }
    if on && ui.clicked(br) {
        act = Some(a2);
    }
    ui.at(cv, At::Middle);
    act
}

/// The last wave's account, for a few seconds under the top: broken, what it cost and paid; the trader, if he came.
fn told(cv: &mut Image, a: &Assets, l: &Live, now: f32) {
    let Some((t0, i, trader)) = l.told else { return };
    let age = now - t0;
    if age > 7.0 {
        return;
    }
    let Some(s) = l.d.summaries.get(i) else { return };
    let alpha = (7.0 - age).clamp(0.0, 1.0);
    let cls = l.class();
    let head = tf("def.broken", &[("n", &s.wave)]);
    let mut line = tf("def.sum", &[("k", &s.kills), ("l", &s.lost), ("e", &s.earned), ("cur", &t(&format!("cur.gen.{}", ci(cls))))]);
    if s.lost_buildings > 0 {
        line.push_str(&tf("def.sum.b", &[("n", &s.lost_buildings)]));
    }
    let font = &a.fonts["text16"];
    let w = font.width(&line).max(a.fonts["title16"].width(&head)) + 40;
    let (x, y) = (480 - w / 2, TOP + 10);
    let h = if trader { 70 } else { 50 };
    cv.fill(x, y, w, h, [12, 8, 14, (220.0 * alpha) as u8]);
    cv.fill(x, y + h - 2, w, 2, [200, 150, 70, (255.0 * alpha) as u8]);
    a.fonts["title16"].draw(cv, &head, 480, y + 6, GOLD, Some(EDGE), Align::Center, alpha);
    font.draw(cv, &line, 480, y + 27, INK, Some(EDGE), Align::Center, alpha);
    if trader {
        font.draw(cv, &t(&format!("def.trader.came.{}", ci(cls))), 480, y + 47, accent(cls), Some(EDGE), Align::Center, alpha);
    }
    // the frontier taken with this wave: under the account, gold
    if let (Some(opened), true) = (&l.front_taken, s.wave == HOLD) {
        let name = t(&format!("front.{}", l.d.front));
        let mut line = tf("def.end.front.taken", &[("f", &name)]);
        if !opened.is_empty() {
            let what: Vec<String> = opened.iter().map(|k| t(&format!("front.{k}"))).collect();
            line = format!("{line} · {}", tf("def.end.front.opened", &[("what", &what.join(", "))]));
        }
        let w = font.width(&line) + 40;
        cv.fill(480 - w / 2, y + h + 4, w, 26, [12, 8, 14, (220.0 * alpha) as u8]);
        font.draw(cv, &line, 480, y + h + 9, GOLD, Some(EDGE), Align::Center, alpha);
    }
}

/// The trader's stall over the field: the goods (a module or a mutation asks where it goes), the artifacts.
fn trader(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live) -> Option<Act> {
    let d = &l.d;
    let shop = d.shop.as_ref()?;
    let run = &d.run;
    let cls = l.class();
    ui.at(cv, At::Middle);
    let r = Rect::new(40, 52, 880, 372);
    ui::plate(ui, cv, a, cls, r);
    let c = match cls {
        Class::Foundry => ui::TITLE_F,
        Class::Swarm => ui::TITLE_S,
    };
    ui::heading(cv, a, &t("shop.title"), r.x + 20, r.y + 14, 24, c, Align::Left);
    let left = d.trader_until.saturating_sub(d.bt.round);
    ui::text(cv, a, &tf("def.trader.left", &[("n", &left)]), r.x + r.w - 52, r.y + 20, MUTED, Align::Right);
    let mut act = None;
    let (cw, gap) = (196, 14);
    for (i, (o, sold)) in shop.offers.iter().enumerate() {
        let cr = Rect::new(r.x + 20 + i as i32 * (cw + gap), r.y + 54, cw, 226);
        let can = !sold && run.money >= o.price;
        let (_, hit) = crate::screens::offer_card(ui, cv, a, run, &format!("d_off{i}"), cr, o, "normal", !sold);
        if *sold {
            crate::screens::sold_stamp(ui, cv, a, cr);
        } else {
            crate::screens::price_tag(ui, cv, a, cls, cr.cx(), cr.y + cr.h + 6, o.price, can);
        }
        if hit && can {
            let targets = run.targets(o);
            act = Some(match (&o.find, targets.len()) {
                (Find::Module(_) | Find::Mutation(_), n) if n > 1 => Act::Choose(i),
                _ => Act::Buy(i, targets.first().cloned()),
            });
        }
    }
    // the artifacts and the new goods along the bottom
    let y2 = r.y + r.h - 56;
    let mut x = r.x + 20;
    for (i, (art, price, sold)) in shop.artifacts.iter().enumerate() {
        let ar = Rect::new(x, y2, 220, 42);
        let can = !sold && run.money >= *price;
        let (over, k) = ui.hot(&format!("d_art{i}"), ar);
        cv.fill(ar.x, ar.y, ar.w, ar.h, [24, 18, 22, (200.0 + 40.0 * k) as u8]);
        crate::screens::artifact_icon(ui, cv, a, *art, ar.x + 6, ar.y + 5, 2);
        let name = t(&format!("art.{}", art.key()));
        a.fonts["text16"].draw(cv, &name, ar.x + 46, ar.y + 4, if *sold { PALE } else { INK }, Some(EDGE), Align::Left, 1.0);
        let ps = if *sold { t("shop.sold") } else { price.to_string() };
        a.fonts["text16"].draw(cv, &ps, ar.x + 46, ar.y + 22, if *sold { PALE } else if can { GOLD } else { RED }, Some(EDGE), Align::Left, 1.0);
        if over {
            ui.tooltip(crate::screens::artifact_tip(run, *art));
        }
        if can && ui.clicked(ar) {
            act = Some(Act::BuyArtifact(i));
        }
        x += 230;
    }
    let rr = Rect::new(r.x + r.w - 190, y2 + 4, 170, 34);
    let p = run.reroll_price(shop);
    let can = run.money >= p;
    let (over, k) = ui.hot("d_reroll", rr);
    cv.fill(rr.x, rr.y, rr.w, rr.h, if can { [44, 32, 30, (220.0 + 30.0 * k) as u8] } else { [30, 26, 30, 200] });
    a.fonts["text16"].draw(cv, &format!("{} · {p}", t("shop.reroll")), rr.cx(), rr.y + 8, if !can { PALE } else if over { GOLD } else { INK }, Some(EDGE), Align::Center, 1.0);
    if can && ui.clicked(rr) {
        act = Some(Act::Reroll);
    }
    // a good with several places to go: where
    if let Some(i) = l.buying {
        if let Some((o, _)) = shop.offers.get(i) {
            let targets = run.targets(o);
            let tr = Rect::new(300, 120, 360, 40 + targets.len() as i32 * 30);
            cv.fill(tr.x, tr.y, tr.w, tr.h, [10, 8, 12, 240]);
            cv.fill(tr.x, tr.y, tr.w, 2, [200, 150, 70, 255]);
            let head = t(if matches!(o.find, Find::Module(_)) { "target.module" } else { "target.mutation" });
            a.fonts["title16"].draw(cv, &head, tr.cx(), tr.y + 8, GOLD, Some(EDGE), Align::Center, 1.0);
            for (j, tg) in targets.iter().enumerate() {
                let row = Rect::new(tr.x + 10, tr.y + 34 + j as i32 * 30, tr.w - 20, 26);
                let name = match tg {
                    Target::Member(m) => {
                        let mb = &run.army[*m];
                        let n = run.army[..*m].iter().filter(|x| x.t.name == mb.t.name).count() + 1;
                        format!("{} {n} · {}", crate::text::name(&mb.t.name), tf("def.mods", &[("n", &mb.mods.len())]))
                    }
                    Target::Form(f) => f.clone(),
                };
                let (ov, _) = ui.hot(&format!("d_tg{j}"), row);
                cv.fill(row.x, row.y, row.w, row.h, if ov { [60, 40, 28, 240] } else { [26, 20, 24, 220] });
                a.fonts["text16"].draw(cv, &name, row.x + 10, row.y + 4, if ov { GOLD } else { INK }, Some(EDGE), Align::Left, 1.0);
                if ui.clicked(row) {
                    act = Some(Act::Buy(i, Some(tg.clone())));
                }
            }
        }
    }
    let close = Rect::new(r.x + r.w - 40, r.y + 10, 28, 28);
    let (co, _) = ui.hot("d_close", close);
    a.fonts["title16"].draw(cv, "×", close.cx(), close.y + 4, if co { GOLD } else { MUTED }, Some(EDGE), Align::Center, 1.0);
    if ui.clicked(close) {
        act = Some(Act::Panel(Panel::None));
    }
    act
}

/// After a boss: the leader grows — one of two (or three), for good.
fn growth(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live) -> Option<Act> {
    let d = &l.d;
    if d.growth.is_empty() {
        return None;
    }
    let cls = l.class();
    ui.at(cv, At::Middle);
    let c = match cls {
        Class::Foundry => ui::TITLE_F,
        Class::Swarm => ui::TITLE_S,
    };
    ui::heading(cv, a, &t("growth.title"), 480, 70, 24, c, Align::Center);
    ui::text(cv, a, &t("growth.sub"), 480, 102, accent(cls), Align::Center);
    let n = d.growth.len() as i32;
    let (cw, gap) = (230, 24);
    let x0 = 480 - (n * cw + (n - 1) * gap) / 2;
    let mut act = None;
    for (i, key) in d.growth.iter().enumerate() {
        let r = Rect::new(x0 + i as i32 * (cw + gap), 130, cw, 300);
        if crate::screens::growth_card(ui, cv, a, &d.run, &format!("d_gr{i}"), r, key) {
            act = Some(Act::Grow(key.clone()));
        }
    }
    act
}

/// Сход broken: the defense won — the three lords down; on for the record, or ended here.
fn won(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live) -> Option<Act> {
    let cls = l.class();
    ui.at(cv, At::Middle);
    ui::motes(cv, ui.t, Rect::new(0, 100, 960, 400), 30, cls, 0.8);
    let c = match cls {
        Class::Foundry => ui::TITLE_F,
        Class::Swarm => ui::TITLE_S,
    };
    ui::heading(cv, a, &t("def.won"), 480, 104, 24, c, Align::Center);
    let r = Rect::new(250, 146, 460, 140);
    ui::plate(ui, cv, a, cls, r);
    let font = &a.fonts["text16"];
    let mut y = r.y + 24;
    for line in font.wrap(&t("def.won.l"), r.w - 60) {
        ui::text(cv, a, &line, 480, y, INK, Align::Center);
        y += 22;
    }
    y += 8;
    for line in font.wrap(&tf("def.won.on", &[("n", &l.d.broken)]), r.w - 60) {
        ui::text(cv, a, &line, 480, y, MUTED, Align::Center);
        y += 22;
    }
    let mut act = None;
    if ui.action(cv, a, cls, "d_won_on", 480 - 150, 304, &t("def.won.go"), true) || ui.key(Key::Enter) {
        act = Some(Act::GoOn(true));
    }
    if ui.minor(cv, a, cls, "d_won_end", 480 - 70, 372, &t("def.won.end"), true) {
        act = Some(Act::GoOn(false));
    }
    act
}

impl crate::game::Game {
    /// The defense's screen: the bars, the panels; the field's own clicks (placing, picking).
    pub fn defense_screen(&mut self, cv: &mut Image) {
        let Some(l) = self.live.as_deref_mut() else {
            if let Some(r) = &self.resuming {
                resuming(cv, &self.demo.assets, r);
            }
            return;
        };
        let a = &self.demo.assets;
        let ui = &mut self.ui;
        let (paused, speed) = (self.demo.view.paused, self.demo.view.speed);
        let mut act = top(ui, cv, a, l, paused, speed);
        let now = ui.t;
        ui.at(cv, At::Top);
        if l.panel != Panel::Lull {
            trials(ui, cv, a, l, &self.profile.ways);
        }
        // the wave's account under no panel (the growth's and the trader's headings stand where it does)
        if l.panel == Panel::None {
            told(cv, a, l, now);
        }
        let mut thumbs = std::mem::take(&mut self.thumbs);
        if l.panel != Panel::Lull {
            if let Some(x) = bottom(ui, cv, a, l, &mut thumbs) {
                act = Some(x);
            }
        }
        self.thumbs = thumbs;
        let Some(l) = self.live.as_deref_mut() else { return };
        let a = &self.demo.assets;
        let ui = &mut self.ui;
        if let Some(b) = l.picked {
            if let Some(x) = picked_panel(ui, cv, a, l, b) {
                act = Some(x);
            }
        }
        let over_panel = l.panel != Panel::None;
        match l.panel {
            Panel::Trader => {
                let (x, y, w, h) = cv.all();
                cv.fill(x, y + TOP, w, h - TOP - BAR, [6, 4, 8, 120]);
                if let Some(x) = trader(ui, cv, a, l) {
                    act = Some(x);
                }
                if l.d.shop.is_none() {
                    l.panel = Panel::None;
                }
            }
            Panel::Growth => {
                let (x, y, w, h) = cv.all();
                cv.fill(x, y + TOP, w, h - TOP - BAR, [6, 4, 8, 150]);
                if let Some(x) = growth(ui, cv, a, l) {
                    act = Some(x);
                }
                if l.d.growth.is_empty() {
                    l.panel = Panel::None;
                }
            }
            Panel::Lull => {
                crate::lull::dusk(cv, TOP);
                if let Some(x) = crate::lull::panel(ui, cv, a, l) {
                    act = Some(x);
                }
            }
            Panel::Won => {
                let (x, y, w, h) = cv.all();
                cv.fill(x, y + TOP, w, h - TOP - BAR, [6, 4, 8, 170]);
                if let Some(x) = won(ui, cv, a, l) {
                    act = Some(x);
                }
            }
            Panel::None => {}
        }
        // a panel closed in the lull: back to it (the field under it only when asked)
        if l.d.lull.is_some() && l.panel == Panel::None && !l.field {
            l.open_lull();
        }
        if l.d.lull.is_none() && l.panel == Panel::Lull {
            l.panel = Panel::None;
        }
        // the field in the lull: the evening over it, its words and the way back to the lull
        if l.d.lull.is_some() && l.panel == Panel::None {
            ui.at(cv, At::Top);
            let s = t(if l.d.building_works() { "lull.build.bar" } else { "lull.field.bar" });
            let font = &a.fonts["text16"];
            let w = font.width(&s) + 190;
            let r = Rect::new(480 - w / 2, TOP + 6, w, 30);
            cv.fill(r.x, r.y, r.w, r.h, [10, 14, 34, 226]);
            cv.fill(r.x, r.y + r.h - 2, r.w, 2, [120, 140, 220, 255]);
            font.draw(cv, &s, r.x + 12, r.y + 6, [190, 200, 240], Some(EDGE), Align::Left, 1.0);
            let br = Rect::new(r.x + r.w - 168, r.y + 3, 160, 24);
            let (over, k) = ui.hot("lull_to", br);
            cv.fill(br.x, br.y, br.w, br.h, [40, 44, 80, (200.0 + 50.0 * k) as u8]);
            font.draw(cv, &t("lull.to"), br.cx(), br.y + 3, if over { GOLD } else { INK }, Some(EDGE), Align::Center, 1.0);
            if ui.clicked(br) {
                act = Some(Act::Page(Page::Deeds));
            }
        }
        // the field: the ghost of the building being placed; a click puts it down or picks a building
        ui.at(cv, At::TopLeft);
        let (gx, gy) = (ui.gx, ui.gy);
        let on_field = !over_panel && !ui.blocked && gy > TOP && gy < ui.ch - BAR && !(l.picked.is_some() && gx > ui.cw - 310 && gy > ui.ch - BAR - 190);
        let ghost = self.field_mouse.filter(|_| on_field).and_then(|(fx, fy)| l.ghost(fx, fy));
        if on_field && ui.released {
            if let Some(g) = &ghost {
                if g.ok {
                    act = Some(Act::Build(g.key.clone(), g.x, g.y));
                } else {
                    ui.sound("toggle");
                }
            } else if let Some((fx, fy)) = self.field_mouse {
                act = Some(Act::Pick(l.building_at(fx, fy)));
            }
        }
        if on_field && ui.rreleased_at() {
            if l.placing.is_some() || l.picked.is_some() {
                l.placing = None;
                l.picked = None;
                ui.sound("toggle");
            } else if let Some(u) = self.field_mouse.and_then(|(fx, fy)| l.body_at(&self.demo, fx, fy)) {
                // a body on the field looked at: its side's roster, it picked
                let (title, items, sel) = l.side_sheet(&self.demo, u);
                act = Some(Act::Look(title, items, sel));
            }
        }
        self.demo.view.place = ghost;
        self.demo.view.fresh.clone_from(&l.fresh);
        self.demo.view.picked = l.picked.and_then(|b| l.d.buildings.get(b)).map(|b| b.unit);
        // the keys: the pause, the speed, the camera
        if !ui.blocked {
            if ui.keys.contains(&Key::Space) {
                act = Some(Act::Pause);
            }
            if ui.keys.contains(&Key::Tab) {
                act = Some(Act::Speed);
            }
        }
        ui.at(cv, At::Middle);
        if let Some(x) = act {
            self.defense_act(x);
        }
        self.camera_keys();
        // the keys are the screen's only when nothing is over it (Enter puts a hint over it away)
        if !self.ui.blocked {
            self.ui.keys.clear();
        }
    }

    pub(crate) fn defense_act(&mut self, x: Act) {
        if let Act::Look(title, items, sel) = x {
            if !items.is_empty() {
                self.demo.ui_sound("toggle");
                self.open_inspect(title, items, sel);
            }
            return;
        }
        if let Act::GoOn(on) = x {
            self.demo.ui_sound("toggle");
            if !on {
                self.finish_defense();
                return;
            }
            if let Some(l) = self.live.as_deref_mut() {
                l.panel = Panel::None;
                if !l.d.growth.is_empty() {
                    l.panel = Panel::Growth;
                } else if l.d.lull.is_some() {
                    l.open_lull();
                }
            }
            return;
        }
        let Some(l) = self.live.as_deref_mut() else { return };
        let view = &mut self.demo.view;
        let mut snd = "click";
        match x {
            Act::Place(k) => {
                l.placing = if l.placing.as_deref() == Some(k.as_str()) { None } else { Some(k) };
                l.picked = None;
                snd = "toggle";
            }
            Act::Build(k, x, y) => {
                if l.order(Order::Build { key: k.clone(), x, y }) {
                    // still enough for another: the placing goes on
                    let def = data::building(&k);
                    let more = l.d.run.money >= l.d.price(&k) && (l.class() != Class::Foundry || l.d.power_free() >= l.d.power_of(&k)) && def.leader.is_none();
                    if !more {
                        l.placing = None;
                    }
                    snd = "click";
                } else {
                    snd = "toggle";
                }
            }
            Act::Pick(b) => {
                l.picked = if b == l.picked { None } else { b };
                snd = "toggle";
            }
            Act::Upgrade(b) => {
                if !l.order(Order::Upgrade { b }) {
                    snd = "toggle";
                }
            }
            Act::Fork(b, f) => {
                if !l.order(Order::Fork { b, f }) {
                    snd = "toggle";
                }
            }
            Act::Restore(b) => {
                if !l.order(Order::Restore { b }) {
                    snd = "toggle";
                }
            }
            Act::Cast(k) => {
                if !l.order(Order::Cast { key: k }) {
                    snd = "toggle";
                }
            }
            Act::Charge => {
                l.order(Order::Charge);
            }
            Act::Call => {
                l.order(Order::Call);
            }
            Act::Panel(p) => {
                l.panel = p;
                l.buying = None;
                snd = "toggle";
            }
            Act::Choose(i) => {
                l.buying = Some(i);
                snd = "toggle";
            }
            Act::Buy(i, to) => {
                l.buying = None;
                if !l.order(Order::Buy { i, to }) {
                    snd = "toggle";
                }
            }
            Act::BuyArtifact(i) => {
                l.order(Order::BuyArtifact { i });
            }
            Act::Reroll => {
                l.order(Order::Reroll);
            }
            Act::Grow(k) => {
                l.order(Order::Grow { key: k });
                l.panel = Panel::None;
                if !l.d.growth.is_empty() {
                    l.panel = Panel::Growth;
                } else if l.d.lull.is_some() {
                    l.open_lull();
                }
            }
            Act::Pause => {
                // (the lull waits for its dawn)
                if l.d.lull.is_none() {
                    view.paused = !view.paused;
                }
                snd = "toggle";
            }
            Act::Speed => {
                view.speed = match view.speed {
                    1 => 2,
                    2 => 4,
                    _ => 1,
                };
                view.paused = l.d.lull.is_some();
                snd = "toggle";
            }
            Act::Shift(sh) => {
                if l.order(Order::Shift { s: sh }) {
                    Self::open_deed(l, sh);
                    snd = if sh == Shift::Rest { "heal" } else { "click" };
                } else {
                    snd = "toggle";
                }
            }
            Act::Open(sh) => {
                Self::open_deed(l, sh);
                snd = "toggle";
            }
            Act::Page(p) => {
                l.open_lull();
                l.page = p;
                snd = "toggle";
            }
            Act::Field => {
                l.panel = Panel::None;
                l.field = true;
                snd = "toggle";
            }
            Act::Dawn => {
                if l.order(Order::Dawn) {
                    l.panel = Panel::None;
                    l.page = Page::Deeds;
                    l.squad.clear();
                    l.field = false;
                    l.picked = None;
                    view.paused = false;
                }
            }
            Act::Road(i) => {
                l.order(Order::Road { i });
                snd = "toggle";
            }
            Act::Squad(m) => {
                if let Some(k) = l.squad.iter().position(|&x| x == m) {
                    l.squad.remove(k);
                } else if l.squad.len() < 3 {
                    l.squad.push(m);
                }
                snd = "toggle";
            }
            Act::Brood(b) => {
                l.brood = b;
                snd = "toggle";
            }
            Act::Sortie(o) => {
                let (golems, brood) = (l.squad.clone(), l.brood);
                if l.order(Order::Sortie { option: o, golems, brood }) {
                    l.squad.clear();
                    let lucky = l.d.lull.as_ref().and_then(|x| x.sortie_done.as_ref()).and_then(|x| x.1.lucky);
                    snd = if lucky == Some(false) { "die" } else { "heal" };
                } else {
                    snd = "toggle";
                }
            }
            Act::ChooseFind(i) => {
                l.taking = Some(i);
                snd = "toggle";
            }
            Act::TakeFind(i, to) => {
                l.taking = None;
                if !l.order(Order::Take { i, to }) {
                    snd = "toggle";
                }
            }
            Act::Socket(m, j) => {
                snd = Self::socket(l, m, j);
            }
            Act::Digest(k) => {
                if !l.order(Order::Digest { key: k }) {
                    snd = "toggle";
                }
            }
            Act::Demolish(b) => {
                if l.order(Order::Demolish { b }) {
                    l.picked = None;
                    snd = "die";
                } else {
                    snd = "toggle";
                }
            }
            Act::Look(..) | Act::GoOn(_) => {}
        }
        self.demo.ui_sound(snd);
    }
}

impl crate::game::Game {
    /// A deed of the lull opened: its page, the field (the building shift), the trader's stall (the night).
    fn open_deed(l: &mut Live, sh: Shift) {
        match sh {
            Shift::Build => {
                l.panel = Panel::None;
                l.field = true;
            }
            Shift::Night => {
                if l.d.shop.is_some() {
                    l.panel = Panel::Trader;
                }
            }
            Shift::Sortie => {
                l.open_lull();
                l.page = Page::Sortie;
                // a squad to begin with: the first two who can go (the swarm: a fifth)
                l.squad = l.d.squad_golems().into_iter().take(2).collect();
                l.brood = 2;
            }
            Shift::Scout => {
                l.open_lull();
                l.page = Page::Scout;
            }
            Shift::Workshop => {
                l.open_lull();
                l.page = Page::Workshop;
            }
            Shift::Rest => {}
        }
    }

    /// The workshop's cell clicked: a module picked up, put in a free cell, melted into another of the frame; a core
    /// picked up or swapped (each an order). The sound it makes.
    fn socket(l: &mut Live, m: usize, j: usize) -> &'static str {
        use crate::screens::CORE;
        let Some(member) = l.d.run.army.get(m) else { return "toggle" };
        if j == CORE {
            match l.held {
                Some(h) if h == (m, j) => l.held = None,
                Some((hm, CORE)) => {
                    if !l.order(Order::SwapCores { a: hm, b: m }) {
                        return "toggle";
                    }
                    l.held = None;
                }
                _ if member.t.golem => l.held = Some((m, CORE)),
                _ => return "toggle",
            }
            return "toggle";
        }
        let filled = j < member.mods.len();
        match l.held {
            None if filled => l.held = Some((m, j)),
            None => return "toggle",
            Some(h) if h == (m, j) => l.held = None,
            Some((hm, hj)) if !filled && hj != CORE => {
                if !l.order(Order::MoveModule { from: hm, j: hj, to: m }) {
                    return "toggle";
                }
                l.held = None;
            }
            Some((hm, hj)) if hj != CORE && l.d.run.can_melt(hm, hj, m, j) => {
                l.order(Order::Melt { from: hm, j: hj, to: m, k: j });
                l.held = None;
                return "heal";
            }
            Some(_) => l.held = filled.then_some((m, j)),
        }
        "toggle"
    }
}

/// The defense's end: the line held or not, the waves broken, what was built and lost, what it brought.
pub fn end(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live, ending: Option<&crate::game::Ending>) -> Option<crate::screens::Act> {
    let cls = l.class();
    let d = &l.d;
    let held = d.won;
    if !held {
        cv.fill(0, 0, 960, 540, [20, 30, 50, 70]);
    }
    ui::motes(cv, ui.t, Rect::new(0, 100, 960, 400), if held { 40 } else { 12 }, cls, if held { 1.0 } else { 0.4 });
    let plate_name = match (cls, held) {
        (Class::Foundry, true) => "foundry/end_plate_win",
        (Class::Foundry, false) => "foundry/end_plate_lose",
        (Class::Swarm, true) => "swarm/end_plate_win",
        (Class::Swarm, false) => "swarm/end_plate_lose",
    };
    if let Some(p) = a.ui.get(plate_name) {
        cv.blit(&p.img, 480 - p.img.w / 2, 70, false, 1.0);
        let title = t(if held { "def.end.held" } else { "def.end.fell" });
        let c = if held { (GOLD, [140, 90, 40]) } else { ([190, 192, 200], [70, 72, 84]) };
        ui::heading(cv, a, &title, 480, 70 + p.img.h / 2 - 14, 24, c, Align::Center);
    }
    let record = ending.and_then(|e| e.record);
    let panel = Rect::new(250, 150, 460, if record.is_some() { 224 } else { 186 });
    ui::plate(ui, cv, a, cls, panel);
    let c = ci(cls);
    let mut rows = vec![
        (t("def.end.waves"), d.broken.to_string(), MUTED),
        (t("end.kills"), d.stats.kills.to_string(), MUTED),
        (format!("{} ({})", t("end.earned"), t(&format!("cur.{c}"))), d.stats.earned.to_string(), MUTED),
        (t("def.end.built"), d.stats.built.to_string(), MUTED),
        (t("def.end.lost"), (d.stats.lost + d.stats.lost_buildings).to_string(), MUTED),
    ];
    if let Some((score, best, new)) = record {
        let heat = d.run.heat;
        let label = if heat > 0 { tf("def.end.score.heat", &[("m", &format!("{},{}", 1 + heat / 10, heat % 10))]) } else { t("def.end.score") };
        rows.push((label, score.to_string(), MUTED));
        rows.push(if new { (t("def.end.best.new"), best.to_string(), ui::ACID2) } else { (t("def.end.best"), best.to_string(), MUTED) });
    }
    for (i, (k, v, kc)) in rows.iter().enumerate() {
        let y = panel.y + 22 + i as i32 * 26 + if i >= 5 { 8 } else { 0 };
        if i == 5 {
            cv.fill(panel.x + 26, y - 8, panel.w - 52, 1, [180, 140, 70, 255]);
        }
        ui::text(cv, a, k, panel.x + 30, y, *kc, Align::Left);
        a.fonts["title16"].draw(cv, v, panel.x + panel.w - 30, y, GOLD, Some(EDGE), Align::Right, 1.0);
    }
    if let Some(e) = ending {
        let line = tf("end.xp", &[("n", &e.xp)]);
        a.fonts["title16"].draw(cv, &line, 480, panel.y + panel.h + 10, GOLD, Some(EDGE), Align::Center, 1.0);
        let mut y = panel.y + panel.h + 32;
        let mut said: Vec<String> = e.opened.iter().map(|k| crate::screens::unlock_name(k)).collect();
        if let Some(h) = e.heat_up {
            said.push(tf("heat.name", &[("n", &crate::screens::roman(h))]));
        }
        if !said.is_empty() {
            let all = tf("end.opened", &[("what", &said.join(", "))]);
            let line = if a.fonts["text16"].width(&all) <= 700 { all } else { tf("end.opened.n", &[("n", &said.len())]) };
            ui::text(cv, a, &line, 480, y, ui::ACID2, Align::Center);
            y += 22;
        }
        // the frontier: taken now, or its record; the ones it opened
        if let Some((k, best, taken, opened)) = &e.front {
            let name = t(&format!("front.{k}"));
            let mut line = if *taken { tf("def.end.front.taken", &[("f", &name)]) } else { tf("def.end.front.best", &[("f", &name), ("n", best), ("all", &HOLD)]) };
            if !opened.is_empty() {
                let what: Vec<String> = opened.iter().map(|k| t(&format!("front.{k}"))).collect();
                line = format!("{line} · {}", tf("def.end.front.opened", &[("what", &what.join(", "))]));
            }
            ui::text(cv, a, &line, 480, y, if *taken { GOLD } else { ui::PALE }, Align::Center);
            y += 22;
        }
        // the legacy left to the leader's next defense
        if let Some(k) = &e.legacy {
            let line = tf(&format!("def.end.legacy.{}", ci(cls)), &[("what", &crate::screens::unlock_name(k))]);
            ui::text(cv, a, &line, 480, y, accent(cls), Align::Center);
            y += 22;
        }
        // the trials met: their ways open
        if !e.ways.is_empty() {
            let what: Vec<String> = e.ways.iter().map(|k| t(&format!("way.{k}"))).collect();
            ui::text(cv, a, &tf("def.end.ways", &[("what", &what.join(", "))]), 480, y, GOLD, Align::Center);
        }
    }
    crate::screens::bottom(ui, cv, a, cls);
    let mut act = None;
    if crate::screens::on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "menu", 20, 482, &t("end.menu"), true)) {
        act = Some(crate::screens::Act::ToMenu);
    }
    if crate::screens::on_sill(ui, cv, At::BottomRight, |ui, cv| ui.action(cv, a, cls, "again", 652, 478, &t("def.end.again"), true)) || ui.key(Key::Enter) {
        // again: the map of the frontiers, the same leader
        act = Some(crate::screens::Act::ToMap(cls, d.run.leader));
    }
    act
}
