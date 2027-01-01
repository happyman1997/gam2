//! The battle as the game shows it: the simulation runs it round by round (sim: two armies and a seed in, events
//! out), and the playback turns each round into frames — first everyone walks, then the blows land one after
//! another, each with its effect and its number; the killed lie where they fell.

use sim::data::{start_izobretatel, start_pozhiratel};
use sim::model::{Template, Trait, Weather};
use crate::text::t as t_;
use sim::{Battle, Event, Outcome};

pub const FR: i32 = 30; // frames a round takes at ×1 (24 fps)
pub const MOVE: i32 = 10; // of them, walking
pub const CW: f32 = 50.0;
pub const CH: f32 = 34.0;
/// Where cell (0, 0) begins on the field's picture (render::FW×FH): the 36×30 cells in the middle of its width.
pub const X0: f32 = 60.0;
pub const Y0: f32 = 46.0;

#[derive(Clone)]
pub struct UnitInfo {
    pub name: String,
    pub side: u8,
    pub fp: i32,
    /// The simulation's size: in one cell stand four of size 1 or two of size 2, never mixed.
    pub size: u32,
    pub max_hp: i32,
    pub leader: bool,
    /// A body of the Foundry (a golem, a leader of the forge), not of the swarm: it walks heavily, rings, breaks.
    pub machine: bool,
    /// A midge cloud (Мошкара): no body, no corpse, not counted as the army.
    pub cloud: bool,
    /// A ghost of the Hive Mind's mirage: see-through, not counted.
    pub ghost: bool,
    /// A fallen machine worked by larvae (Кукловод): sickly, not counted.
    pub puppet: bool,
    /// The modules on a golem with their levels (finds.ron keys): drawn over its body.
    pub mods: Vec<(String, u8)>,
    /// A wall of the Architect's: a block of masonry, not a body.
    pub wall: bool,
    /// How it sounds: its blow, its death.
    pub voice: Voice,
    /// A building of the defense's base (defense.ron key): drawn as its building, its level from `State::level`.
    pub building: Option<String>,
}

/// How a fighter sounds in battle (`Record::cues`): the swarm's jaws, the golems' iron, and each faction of the world
/// its own — the Order steel and men's cries, the Graveyard dry bone and wailing, the Thicket beasts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Voice {
    /// The swarm: chitin jaws, a wet squish and a rattle.
    Swarm,
    /// The Foundry: a heavy blow; it rings under a blow and breaks.
    Machine,
    /// The Order: steel, a man's cry; in plate, so a blow on it rings.
    Order,
    /// The Order's crossbowman: a bolt thuds home.
    Bolt,
    /// The Graveyard's dead: a knock of dry bone, a heap of bones.
    Bones,
    /// The Mourner, no body: a wail.
    Wail,
    /// The Thicket's wolves and boars: a snarl.
    Beast,
    /// The Thicket's big ones, the bear and its Master: a roar.
    Big,
    /// The crows: a caw.
    Crow,
}

impl Voice {
    fn of(t: &Template, machine: bool) -> Voice {
        if machine {
            return Voice::Machine;
        }
        match sim::data::faction_of_unit(&t.name).map(|f| f.key.as_str()) {
            Some("order") if sim::data::unit_key(&t.name) == Some("arbaletchik") => Voice::Bolt,
            Some("order") => Voice::Order,
            Some("graveyard") if t.has(Trait::Incorporeal) => Voice::Wail,
            Some("graveyard") => Voice::Bones,
            Some("thicket") if t.has(Trait::Flyer) => Voice::Crow,
            Some("thicket") if t.size >= 5 => Voice::Big,
            Some("thicket") => Voice::Beast,
            _ => Voice::Swarm,
        }
    }

    /// In steel: a blow on it rings.
    fn rings(self) -> bool {
        matches!(self, Voice::Machine | Voice::Order | Voice::Bolt)
    }
}

#[derive(Clone, Copy, Default)]
pub struct State {
    pub x: i32,
    pub y: i32,
    pub present: bool,
    pub alive: bool,
    pub hp: i32,
    pub growth: u32,
    /// Its footprint now (the grown Devourer takes more ground).
    pub fp: i32,
    /// What is on it now, `S_*` bits: burning, poisoned, stunned… (drawn as glyphs over its head, fire on its body).
    pub flags: u16,
    /// A building's level now (I–III; 0 — no building).
    pub level: u8,
}

pub const S_BURN: u16 = 1;
pub const S_POISON: u16 = 1 << 1;
pub const S_STUN: u16 = 1 << 2;
pub const S_FEAR: u16 = 1 << 3;
pub const S_MARK: u16 = 1 << 4;
pub const S_INFECT: u16 = 1 << 5;
pub const S_HOOK: u16 = 1 << 6;
pub const S_BLIND: u16 = 1 << 7;
pub const S_GLUE: u16 = 1 << 8;
pub const S_WEB: u16 = 1 << 9;
pub const S_SHRED: u16 = 1 << 10;
pub const S_STALL: u16 = 1 << 11;
pub const S_HUNGRY: u16 = 1 << 12;
/// Пир: a body of the Devourer's swarm grown a stage on the field — flushed with blood, no glyph over its head (a fed
/// swarm is a third of the field: a bone over every head was noise); the Devourer's growth is his sprite.
pub const S_FED: u16 = 1 << 13;
/// What is not shown by a glyph over the head but on the body itself.
pub const S_ON_BODY: u16 = S_FED;
/// The most glyphs over one head (or one pack): the two that matter most; the rest is in the sheet.
pub const GLYPHS_OVER: usize = 2;
/// The glyph of each state, in the order of how much it matters to the player (the first `GLYPHS_OVER` of a body's
/// stand over its head): out of the fight first (stunned, hooked, afraid, stuck, blind), then what burns and marks it,
/// the Devourer starving, then what wears it down; the fed body's glyph is kept for the sheet's legend.
pub const STATUS_GLYPHS: [(u16, &str); 14] = [
    (S_STUN, "status/stun"),
    (S_HOOK, "status/hook"),
    (S_FEAR, "status/fear"),
    (S_GLUE, "status/glued"),
    (S_WEB, "status/web"),
    (S_BLIND, "status/blind"),
    (S_BURN, "status/burn"),
    (S_MARK, "status/mark"),
    (S_HUNGRY, "status/hunger"),
    (S_POISON, "status/poison"),
    (S_INFECT, "status/infected"),
    (S_SHRED, "status/shred"),
    (S_STALL, "status/stall"),
    (S_FED, "status/fed"),
];

pub struct Round {
    pub before: Vec<State>,
    pub after: Vec<State>,
    pub events: Vec<Event>,
    /// The web and the honey on the field as the round ends, cell by cell (`y * W + x`): whose, -1 none; empty when
    /// the field has none.
    pub web: Vec<i8>,
    pub honey: Vec<i8>,
    /// What each side's swarm has taken up from the machines it broke (Мимикрия), `sim::battle::MIMIC_*`.
    pub mimic: [u8; 2],
    /// The ground as the round ends, cell by cell: spilt oil and slime (`sim::battle::OIL`, `GOO`), how long the oil
    /// still burns, the earthquake's cracks (1); empty when the field has none.
    pub ground: Vec<u8>,
    pub flames: Vec<u8>,
    pub rift: Vec<u8>,
    /// The frontier's rock and water (`Battle::land`; empty on an open field).
    pub land: Vec<u8>,
}

pub struct Record {
    pub units: Vec<UnitInfo>,
    pub rounds: Vec<Round>,
    pub outcome: Outcome,
    pub seed: u64,
    /// The frame each unit was killed on (for a corpse's age).
    pub died_at: Vec<Option<i32>>,
    /// The frame a construction golem deployed on: from then on its building stands unfolded round it.
    pub deployed_at: Vec<Option<i32>>,
    /// What the battle did to side 0's army (who of it fell, by its place in the army) and how many of side 1 fell.
    pub dead0: Vec<usize>,
    pub kills1: u32,
    /// How many each unit killed in the battle (for its summary).
    pub kills: Vec<u32>,
    /// The ground it is fought on: 0 an ordinary fight's, 1 an elite's, 2 a boss's.
    pub ground: usize,
    /// What the leaders take from it for the run (Память роя, Ты — то, что ты ешь): `run::BattleResult`'s.
    pub foe_kills: Vec<(u8, u32)>,
    pub eaten: Vec<u8>,
    /// What the player's artifacts did in it, toward their awakening (`run::BattleResult::marks`).
    pub marks: Vec<u32>,
    /// The sky over it.
    pub weather: Weather,
    /// What its elite enemy is besides its numbers (set by the run's road).
    pub affix: sim::model::Affix,
    /// A second one (Heat: elites with two).
    pub affix2: sim::model::Affix,
    /// The side it is heard from (its end's jingle, a win or a loss): the player's, 0, in a run; the demo is watched
    /// from the swarm's, 1.
    pub mine: u8,
    /// The defense's: the veins of ore under the field (cells), drawn on its ground.
    pub veins: Vec<(i32, i32)>,
    /// Recorded as it is fought (the defense): the rounds are a window that moves on, the battle has no end but the
    /// core's fall (`outcome.winner` stays None till then).
    pub live: bool,
}

/// One round of a battle as it went: `before` and `after` its step (`states`), the log from `n0` on.
fn round_of(bt: &Battle, mut before: Vec<State>, after: Vec<State>, n0: usize) -> Round {
    while before.len() < after.len() {
        let mut s = after[before.len()]; // born this round: it appears where it hatched
        s.present = false;
        before.push(s);
    }
    let events = bt.log.as_ref().map(|l| l[n0..].to_vec()).unwrap_or_default();
    // the battle notes what any side would take up from a machine; only a side with Мимикрия does
    let mimic = |side: u8| if bt.units.iter().any(|u| u.side == side && u.t.has(Trait::Mimic)) { bt.mimicry(side) } else { 0 };
    let Lying { web, honey, ground, rift, land } = Lying::of(bt);
    Round {
        before,
        after,
        events,
        web,
        honey,
        mimic: [mimic(0), mimic(1)],
        ground,
        flames: bytes(bt.flames()),
        rift,
        land,
    }
}

fn bytes(l: &[u8]) -> Vec<u8> {
    if l.iter().any(|&c| c != 0) { l.to_vec() } else { vec![] }
}

/// What lies on the ground as a round ends: the web and the honey, the slime and oil, the cracks — as the round keeps
/// them (empty where the field has none).
#[derive(Hash)]
pub struct Lying {
    pub web: Vec<i8>,
    pub honey: Vec<i8>,
    pub ground: Vec<u8>,
    pub rift: Vec<u8>,
    pub land: Vec<u8>,
}

impl Lying {
    pub fn of(bt: &Battle) -> Lying {
        let layer = |l: &[i8]| if l.iter().any(|&c| c != -1) { l.to_vec() } else { vec![] };
        let rift: Vec<u8> = bt.rift().iter().map(|&c| c as u8).collect();
        Lying { web: layer(bt.web()), honey: layer(bt.honey()), ground: bytes(bt.ground()), rift: bytes(&rift), land: bytes(bt.land()) }
    }

    pub fn of_round(r: &Round) -> Lying {
        Lying { web: r.web.clone(), honey: r.honey.clone(), ground: r.ground.clone(), rift: r.rift.clone(), land: r.land.clone() }
    }
}

pub fn states(bt: &Battle) -> Vec<State> {
    let r = bt.round;
    bt.units
        .iter()
        .enumerate()
        .map(|(i, u)| {
            let mut flags = 0;
            for (on, bit) in [
                (u.burn > 0, S_BURN),
                (u.poison > 0, S_POISON),
                (u.stunned, S_STUN),
                (u.fleeing, S_FEAR),
                (bt.marked(i), S_MARK),
                (u.infected.is_some(), S_INFECT),
                (u.hooked.is_some(), S_HOOK),
                // the timed ones hold through the round they were set for (0: never set)
                (u.blind_until >= r && u.blind_until > 0, S_BLIND),
                (u.glued_until >= r && u.glued_until > 0, S_GLUE),
                (u.struggling, S_WEB),
                // corrosion is for the rest of the battle: the round it last bit, MAX if never
                (u.corroded != u32::MAX, S_SHRED),
                (u.silenced_until >= r && u.silenced_until > 0, S_STALL),
                (bt.starving(i), S_HUNGRY),
                (u.growth > 0 && !u.t.has(Trait::Leader), S_FED),
            ] {
                if on && u.alive {
                    flags |= bit;
                }
            }
            State { x: u.x, y: u.y, present: u.on_field, alive: u.alive, hp: u.hp, growth: u.growth, fp: u.fp(), flags, level: 0 }
        })
        .collect()
}

pub fn infos(bt: &Battle) -> Vec<UnitInfo> {
    bt.units
        .iter()
        .map(|u| {
            let machine = u.t.golem || matches!(u.t.name.as_ref(), "Изобретатель" | "Маньяк" | "Зодчий" | "Отец колосса");
            UnitInfo {
                name: u.t.name.to_string(),
                side: u.side,
                fp: u.fp(),
                size: u.t.size,
                max_hp: u.t.hp,
                // the leaders; the Foundry's human leaders also by name, as older records may lack the trait
                leader: u.t.has(Trait::Leader) || matches!(u.t.name.as_ref(), "Изобретатель" | "Маньяк" | "Зодчий" | "Отец колосса"),
                machine,
                cloud: u.t.has(Trait::Cloud),
                ghost: u.t.has(Trait::Ghost),
                puppet: u.t.has(Trait::Puppet),
                mods: u.t.mods.clone(),
                wall: u.t.has(Trait::Wall),
                voice: Voice::of(&u.t, machine),
                // a building by its name among the base's (the building Горн and the golem Горн share a name: only a
                // body that is a building is looked up)
                building: u
                    .t
                    .has(Trait::Building)
                    .then(|| sim::data::defense().buildings.iter().find(|b| b.body.name == u.t.name).map(|b| b.key.clone()))
                    .flatten(),
            }
        })
        .collect()
}

/// The demo's battle: the Inventor's start (left) against the Devourer's (right).
pub fn record(seed: u64) -> Record {
    Record { mine: 1, ..record_of(seed, &start_izobretatel(), &start_pozhiratel()) }
}

/// A battle of army `a` (left) against army `b` (right), round by round.
pub fn record_of(seed: u64, a: &[Template], b: &[Template]) -> Record {
    record_in(seed, a, b, Weather::Clear)
}

/// The same under a sky (a road's weather).
pub fn record_in(seed: u64, a: &[Template], b: &[Template], weather: Weather) -> Record {
    let mut bt = Battle::new(seed).with_log().with_weather(weather);
    bt.add_armies(a, b);
    let mut rounds = vec![];
    let outcome = loop {
        let before = states(&bt);
        let n0 = bt.log.as_ref().map(|l| l.len()).unwrap_or(0);
        let done = bt.step();
        rounds.push(round_of(&bt, before, states(&bt), n0));
        if let Some(o) = done {
            break o;
        }
    };
    // the rounds before a unit was summoned don't know it: there it is not on the field yet
    for r in &mut rounds {
        r.before.resize(bt.units.len(), State::default());
        r.after.resize(bt.units.len(), State::default());
    }
    let res = sim::run::result_of(&bt, outcome.winner);
    let kills = bt.units.iter().map(|u| u.kills).collect();
    let mut rec = Record {
        units: infos(&bt),
        rounds,
        outcome,
        seed,
        died_at: vec![],
        deployed_at: vec![],
        dead0: res.dead,
        kills1: res.kills,
        kills,
        ground: 0,
        foe_kills: res.foe_kills,
        eaten: res.eaten,
        marks: res.marks,
        weather,
        affix: sim::model::Affix::None,
        affix2: sim::model::Affix::None,
        mine: 0,
        veins: vec![],
        live: false,
    };
    rec.died_at = vec![None; rec.units.len()];
    rec.deployed_at = vec![None; rec.units.len()];
    for r in 0..rec.rounds.len() {
        rec.note_round(r);
    }
    rec
}

impl Record {
    /// A record to be filled as the battle is fought (the defense): no rounds yet.
    pub fn live(bt: &Battle, seed: u64) -> Record {
        let units = infos(bt);
        let n = units.len();
        Record {
            units,
            rounds: vec![],
            outcome: Outcome { winner: None, rounds: 0, hp_left: [1.0, 1.0] },
            seed,
            died_at: vec![None; n],
            deployed_at: vec![None; n],
            dead0: vec![],
            kills1: 0,
            kills: vec![0; n],
            ground: 0,
            foe_kills: vec![],
            eaten: vec![],
            marks: vec![],
            weather: bt.weather,
            affix: sim::model::Affix::None,
            affix2: sim::model::Affix::None,
            mine: 0,
            veins: vec![],
            live: true,
        }
    }

    /// The round just fought appended (`before` its step, `after` it, the log from `n0`): the units as they are now
    /// (bodies refitted, the new ones), the older rounds' states grown to them. Its first frame back.
    pub fn push(&mut self, bt: &Battle, before: Vec<State>, after: Vec<State>, n0: usize) -> i32 {
        self.units = infos(bt);
        let n = self.units.len();
        self.died_at.resize(n, None);
        self.deployed_at.resize(n, None);
        self.kills = bt.units.iter().map(|u| u.kills).collect();
        self.weather = bt.weather;
        for r in &mut self.rounds {
            r.before.resize(n, State::default());
            r.after.resize(n, State::default());
        }
        let mut round = round_of(bt, before, after, n0);
        round.before.resize(n, State::default());
        round.after.resize(n, State::default());
        self.rounds.push(round);
        let r = self.rounds.len() - 1;
        self.note_round(r);
        r as i32 * FR
    }

    /// The window's oldest round let go: every frame counted from it moves a round back (the caller shifts its own).
    pub fn drop_first(&mut self) {
        if self.rounds.len() < 2 {
            return;
        }
        self.rounds.remove(0);
        for d in self.died_at.iter_mut().chain(self.deployed_at.iter_mut()).flatten() {
            *d -= FR;
        }
    }

    /// What a round tells of each unit for good: the frame it was killed on, the frame it deployed on.
    fn note_round(&mut self, r: usize) {
        for m in self.moments(r) {
            match m.ev {
                Event::Kill { t } => {
                    self.died_at[t].get_or_insert(m.frame);
                }
                Event::Cast { u, kind: sim::Cast::Deploy, .. } => {
                    self.deployed_at[u].get_or_insert(m.frame);
                }
                _ => {}
            }
        }
    }
}

/// What a frame shows of one unit.
pub struct Shown {
    pub id: usize,
    pub x: f32,
    pub y: f32,
    pub pose: Pose,
    /// The cell it stands in at the end of the round (small ones share a cell, spread over its four places).
    pub cell: (i32, i32),
    /// The frame it was killed on, if that was this round (the fall is still playing).
    pub dead_at: Option<i32>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pose {
    Idle,
    Attack,
    Dead,
    /// Walking: a running step count; the drawing picks the frame of the walk from it.
    Walk(u8),
}

/// Something that happens at a moment in a round: a blow, a kill, a heal, a summon...
pub struct Moment {
    pub frame: i32,
    pub ev: Event,
}

#[derive(Clone, Copy, PartialEq)]
pub enum NumStyle {
    Hit,
    Crit,
    Hurt,
    Heal,
    Poison,
    Miss,
    /// A state put on it (оглушён): its own line, not merged with the blows' numbers.
    Status,
}

pub struct Number {
    pub text: String,
    pub style: NumStyle,
    /// The ground point of the unit it is about (the drawing puts it over the head, clear of the body).
    pub x: f32,
    pub y: f32,
    pub start: i32,
    /// The unit it is about.
    pub t: usize,
    /// Its place among the numbers over the same unit at the same time (0, 1, 2…): they stack, not cover each other.
    pub k: i32,
    /// The damage it shows (blows on one unit in quick succession add up into one number).
    pub value: i32,
    /// The frame it is gone by at the latest (when the next blow's sum takes its place).
    pub end: i32,
}

pub struct Cue {
    pub frame: i32,
    pub name: &'static str,
    pub gain: f32,
    pub x: f32,
}

pub struct Effect {
    pub name: &'static str,
    pub x: f32,
    pub y: f32,
    pub start: i32,
    /// A bolt: from whom to whom (drawn from the attacker's emit point to the target's body, not a sheet).
    pub link: Option<(usize, usize)>,
    /// Faces left (a sheet drawn facing right, mirrored).
    pub flip: bool,
    /// A missile: it flies from here to (x, y) over `FLY` frames from `start` (the fireball, the gob, the stone).
    pub from: Option<(f32, f32)>,
}

/// Frames a missile is in the air.
pub const FLY: i32 = 8;

impl Record {
    pub fn frames(&self) -> i32 {
        self.rounds.len() as i32 * FR
    }

    /// When each event of a round lands: the walk first, then the blows one after another.
    pub fn moments(&self, r: usize) -> Vec<Moment> {
        let evs: Vec<&Event> = self.rounds[r].events.iter().filter(|e| !matches!(e, Event::Round(_) | Event::Move { .. })).collect();
        let n = evs.len().max(1) as i32;
        let span = FR - MOVE - 4;
        evs.into_iter()
            .enumerate()
            .map(|(k, e)| Moment { frame: r as i32 * FR + MOVE + 2 + span * k as i32 / n, ev: e.clone() })
            .collect()
    }

    /// The ground point of a unit standing at (x, y) with footprint fp.
    pub fn spot(x: i32, y: i32, fp: i32) -> (f32, f32) {
        (X0 + (x as f32 + fp as f32 / 2.0) * CW, Y0 + (y as f32 + fp as f32 * 0.72) * CH)
    }

    /// Every unit as frame `ff` shows it: where it stands (walking in the first part of a round, between frames
    /// too, for a smooth video), its pose; the killed lie where they fell, the fled are gone.
    pub fn shown(&self, ff: f32) -> Vec<Shown> {
        let f = (ff as i32).clamp(0, self.frames() - 1);
        let r = (f / FR) as usize;
        let ph = f % FR;
        let round = &self.rounds[r];
        let ms = self.moments(r);
        let mut out = vec![];
        let walked = if ff as i32 == f { ff - (r as i32 * FR) as f32 } else { ph as f32 };
        let t = (walked / MOVE as f32).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - t) * (1.0 - t);
        // the round's moments by the body they befall, each the first of its kind (a long defense has thousands of
        // bodies and moments: looked up, not searched)
        use std::collections::HashMap;
        let (mut killed, mut born, mut gone): (HashMap<usize, i32>, HashMap<usize, i32>, HashMap<usize, i32>) = Default::default();
        let mut jumps: HashMap<usize, (i32, i32, i32, bool)> = HashMap::new();
        let mut hits: HashMap<usize, Vec<i32>> = HashMap::new();
        for m in &ms {
            match m.ev {
                Event::Kill { t } => {
                    killed.entry(t).or_insert(m.frame);
                }
                // summoned, or out of the belly that swallowed it: it appears there and then
                Event::Summon { u: t } | Event::Burst { t } => {
                    born.entry(t).or_insert(m.frame);
                }
                // swallowed, or pupated into another: gone at that moment, no corpse
                Event::Swallow { t, .. } | Event::Morph { from: t, .. } => {
                    gone.entry(t).or_insert(m.frame);
                }
                // hurled, or swapped in a flash: where it stood when it happened, and when
                Event::Thrown { t, fx, fy, .. } => {
                    jumps.entry(t).or_insert((m.frame, fx, fy, true));
                }
                Event::Swap { a, ax, ay, b, bx, by } => {
                    jumps.entry(a).or_insert((m.frame, ax, ay, false));
                    jumps.entry(b).or_insert((m.frame, bx, by, false));
                }
                Event::Hit { a, .. } => hits.entry(a).or_default().push(m.frame),
                _ => {}
            }
        }
        for (id, info) in self.units.iter().enumerate() {
            let (b, a) = (round.before[id], round.after[id]);
            if !b.present && !a.present {
                continue; // fled off the field, or not summoned yet
            }
            let killed_at = killed.get(&id).copied();
            let born_at = born.get(&id).copied();
            let gone_at = gone.get(&id).copied();
            let jump = jumps.get(&id).copied();
            if !b.alive && !a.alive {
                let (x, y) = Self::spot(a.x, a.y, a.fp); // killed earlier: it lies where it fell
                out.push(Shown { id, x, y, pose: Pose::Dead, cell: (a.x, a.y), dead_at: None });
                continue;
            }
            if let Some(bf) = born_at {
                if f < bf {
                    continue;
                }
            }
            if let Some(g) = gone_at {
                if f >= g {
                    continue;
                }
            }
            let (bx, by) = Self::spot(b.x, b.y, b.fp);
            let (ax, ay) = Self::spot(a.x, a.y, a.fp);
            let (mut x, mut y) = if born_at.is_some() { (ax, ay) } else { (bx + (ax - bx) * e, by + (ay - by) * e) };
            if let Some((jf, jx, jy, thrown)) = jump {
                // it walks to where it is grabbed (or swapped from), then flies in an arc (or is just there)
                let (gx, gy) = Self::spot(jx, jy, info.fp);
                if f < jf {
                    (x, y) = (bx + (gx - bx) * e, by + (gy - by) * e);
                } else if thrown && f < jf + FLY {
                    let q = (f - jf) as f32 / FLY as f32;
                    (x, y) = (gx + (ax - gx) * q, gy + (ay - gy) * q - 90.0 * 4.0 * q * (1.0 - q));
                } else {
                    (x, y) = (ax, ay);
                }
            }
            let morphed = gone_at.is_some() && !a.alive;
            let dead = !morphed && (killed_at.map(|k| f >= k).unwrap_or(false) || (!a.alive && killed_at.is_none() && ph >= MOVE));
            if !a.present && !dead && ph >= MOVE && gone_at.is_none() {
                continue;
            }
            let attacking = hits.get(&id).is_some_and(|v| v.iter().any(|&k| (f - k).abs() <= 4));
            let walking = (b.x, b.y) != (a.x, a.y) && walked < MOVE as f32;
            let pose = if dead {
                Pose::Dead
            } else if attacking {
                Pose::Attack
            } else if walking {
                Pose::Walk(((ff / 1.25) as i32).rem_euclid(8) as u8)
            } else {
                Pose::Idle
            };
            out.push(Shown { id, x, y, pose, cell: (a.x, a.y), dead_at: killed_at.filter(|_| dead) });
        }
        out
    }

    /// The hp and growth of a unit as frame f shows them (after the round's blows once they have landed).
    pub fn state_at(&self, id: usize, f: i32) -> State {
        let f = f.clamp(0, self.frames() - 1);
        let r = (f / FR) as usize;
        if f % FR >= FR - 4 {
            self.rounds[r].after[id]
        } else {
            self.rounds[r].before[id]
        }
    }

    /// The sounds of the whole battle, each with its frame: blows by who strikes (`Voice`: a creature's jaws, a
    /// golem's blow crunching a body, the Order's steel and bolts, the dead's dry bone and wailing, the beasts' snarls
    /// and roars, a discharge, the mortar's blast — once a volley) and steel ringing under them, the killed (a wet
    /// squish and a rattle for a creature, a mechanical blast for a golem, a man's cry, a heap of bones, a beast's
    /// yelp; a beast or a man turning to flight cries out too), a heal (steam, the Order's chime, the Graveyard's drawn breath), a miss; the prayers, roots and calls;
    /// the golems' heavy steps when they walk; the enemy's omen as the battle begins (a howl from the Thicket, a wail
    /// from the Graveyard, the Order's bell); the jingle at the end. The swarm's chirring under it all is a loop
    /// (audio.rs), not a cue.
    pub fn cues(&self) -> Vec<Cue> {
        self.cues_in(0..self.rounds.len())
    }

    /// The sounds of rounds `rs` (the omen with the first round, the end's jingle with the last of a finished battle).
    pub fn cues_in(&self, rs: std::ops::Range<usize>) -> Vec<Cue> {
        let mut out = vec![];
        let omen = self.units.iter().find_map(|u| match u.voice {
            Voice::Beast | Voice::Big | Voice::Crow => Some("howl"),
            Voice::Bones | Voice::Wail => Some("wail"),
            Voice::Order | Voice::Bolt => Some("chime"),
            _ => None,
        });
        if let Some(name) = omen.filter(|_| rs.start == 0 && !self.live) {
            out.push(Cue { frame: 3, name, gain: -2.0, x: 480.0 });
        }
        let last = rs.end >= self.rounds.len();
        for r in rs {
            let round = &self.rounds[r];
            let walked = self.units.iter().enumerate().any(|(i, u)| {
                u.machine && round.before[i].alive && (round.before[i].x, round.before[i].y) != (round.after[i].x, round.after[i].y)
            });
            if walked {
                out.push(Cue { frame: r as i32 * FR + 1, name: "step", gain: 0.0, x: 200.0 });
                out.push(Cue { frame: r as i32 * FR + 6, name: "step", gain: -2.0, x: 220.0 });
            }
            let mut last_volley: Option<(usize, i32)> = None;
            for m in self.moments(r) {
                let at = |id: usize| Self::spot(round.after[id].x, round.after[id].y, round.after[id].fp).0;
                match m.ev {
                    Event::Hit { a, t, dmg } => {
                        let att = &self.units[a];
                        if matches!(att.name.as_str(), "Мудрец" | "Изобретатель") {
                            // the discharge sounds as the bolt leaves the staff (it flies three frames), hit or miss
                            out.push(Cue { frame: m.frame - 3, name: "zap", gain: 0.0, x: (at(a) + at(t)) / 2.0 });
                            continue;
                        }
                        let name = if dmg <= 0 {
                            "miss"
                        } else {
                            match att.name.as_str() {
                                "Орудие" => {
                                    if last_volley.map(|(v, fr)| v == a && (m.frame - fr) < 6).unwrap_or(false) {
                                        continue;
                                    }
                                    last_volley = Some((a, m.frame));
                                    // the barrel fires as the gun rears up, the shell bursts a moment later
                                    out.push(Cue { frame: m.frame - 4, name: "shot", gain: 0.0, x: at(a) });
                                    "blast"
                                }
                                _ => match att.voice {
                                    Voice::Swarm => "bite",
                                    // a golem's blow on the dead cracks bone, on a body crunches it
                                    Voice::Machine if matches!(self.units[t].voice, Voice::Bones | Voice::Wail) => "bones",
                                    Voice::Machine => "hit_flesh",
                                    Voice::Order => "steel",
                                    Voice::Bolt => "bolt",
                                    Voice::Bones => "bones",
                                    Voice::Wail => "wail",
                                    Voice::Beast => "growl",
                                    Voice::Big => "roar",
                                    Voice::Crow => "caw",
                                },
                            }
                        };
                        let gain = if name == "wail" { -3.0 } else { 0.0 };
                        out.push(Cue { frame: m.frame, name, gain, x: at(t) });
                        let tv = &self.units[t];
                        if dmg > 0 && att.voice != Voice::Machine && tv.voice.rings() && !(tv.machine && tv.leader) {
                            // the blow lands on metal: a golem or the Order's plate rings (the Foundry's leaders are men)
                            out.push(Cue { frame: m.frame + 1, name: "hit_metal", gain: 0.0, x: at(t) });
                        }
                    }
                    Event::Kill { t } => match self.units[t].voice {
                        Voice::Swarm => {
                            out.push(Cue { frame: m.frame, name: "squish", gain: 0.0, x: at(t) });
                            out.push(Cue { frame: m.frame + 2, name: "death_rattle", gain: 0.0, x: at(t) });
                        }
                        v => {
                            let name = match v {
                                Voice::Order | Voice::Bolt => "man_down",
                                Voice::Bones => "undead_down",
                                Voice::Wail => "wail",
                                Voice::Beast | Voice::Big => "beast_down",
                                Voice::Crow => "caw",
                                _ => "break",
                            };
                            out.push(Cue { frame: m.frame, name, gain: 0.0, x: at(t) });
                        }
                    },
                    // a beast turned to flight yelps, a man shouts as he runs
                    Event::Flee { t } => {
                        let name = match self.units[t].voice {
                            Voice::Beast | Voice::Big => "beast_down",
                            Voice::Crow => "caw",
                            Voice::Order | Voice::Bolt => "man_down",
                            _ => continue,
                        };
                        out.push(Cue { frame: m.frame, name, gain: -4.0, x: at(t) });
                    }
                    Event::Heal { u, t, .. } => {
                        let name = match self.units[u].voice {
                            Voice::Order | Voice::Bolt => "chime",
                            Voice::Bones | Voice::Wail => "drain",
                            _ => "heal",
                        };
                        out.push(Cue { frame: m.frame, name, gain: 0.0, x: at(t) });
                    }
                    // the world's habits: a prayer, the martyr, the roots, the call of the woods, the dead raised
                    Event::Cast { u, kind, .. } => {
                        let name = match kind {
                            sim::Cast::Pray | sim::Cast::Martyr => "chime",
                            sim::Cast::Roots => "creak",
                            sim::Cast::Call => "howl",
                            sim::Cast::Raise => "wail",
                            // an artifact at work: the tar's squelch, the trap's jaws, the rest a chime
                            sim::Cast::Relic { a: sim::model::Artifact::Smola } => "squish",
                            sim::Cast::Relic { a: sim::model::Artifact::Kapkan } => "bite",
                            sim::Cast::Relic { .. } => "chime",
                            // the Foundry's machinery: iron groans, tar hisses, the press comes down
                            sim::Cast::Magnet | sim::Cast::Deploy | sim::Cast::Crane => "creak",
                            sim::Cast::Repel | sim::Cast::Breaker | sim::Cast::Press | sim::Cast::Crush => "blast",
                            sim::Cast::Reflect => "steel",
                            sim::Cast::SawCut => "hit_metal",
                            sim::Cast::Cauldron | sim::Cast::Douse => "squish",
                            sim::Cast::Tower => "zap",
                            sim::Cast::Forge => "heal",
                            // the frame pools': the jolt and the blades crackle, the whistle shrieks, the firebox gulps,
                            // the oil squelches, the weld rings, the crane groans, the shot is lost in the smoke
                            sim::Cast::Discharge | sim::Cast::Blades => "zap",
                            sim::Cast::Whistle => "wail",
                            sim::Cast::Gulp => "bite",
                            sim::Cast::Grease | sim::Cast::Oil => "squish",
                            sim::Cast::Weld => "hit_metal",
                            sim::Cast::Hoist => "creak",
                            sim::Cast::Smoke => "miss",
                            sim::Cast::Bomb => "shot",
                            // the rare modules: the jet roars, the ball rings off, the storm and the boiler blow, the
                            // dome rings, the poker clangs
                            sim::Cast::Nozzles | sim::Cast::Storm | sim::Cast::CoreBlast => "blast",
                            sim::Cast::Bounce | sim::Cast::Poker => "hit_metal",
                            sim::Cast::Dome => "steel",
                            _ => continue,
                        };
                        out.push(Cue { frame: m.frame, name, gain: 0.0, x: at(u) });
                    }
                    Event::Absorbed { t } => out.push(Cue { frame: m.frame, name: "miss", gain: 0.0, x: at(t) }),
                    // the hurled one comes down with a crash
                    Event::Thrown { t, .. } => out.push(Cue { frame: m.frame + FLY, name: "blast", gain: 0.0, x: at(t) }),
                    Event::Arc { a, .. } | Event::Swap { a, .. } => out.push(Cue { frame: m.frame, name: "zap", gain: -4.0, x: at(a) }),
                    Event::Swallow { u, .. } => out.push(Cue { frame: m.frame, name: "bite", gain: 0.0, x: at(u) }),
                    Event::Burst { t } | Event::Morph { to: t, .. } => out.push(Cue { frame: m.frame, name: "squish", gain: 0.0, x: at(t) }),
                    // the sky splits: the crack of a strike, the thunder after it
                    Event::Strike { t } => {
                        out.push(Cue { frame: m.frame, name: "zap", gain: 2.0, x: at(t) });
                        out.push(Cue { frame: m.frame + 2, name: "blast", gain: -2.0, x: at(t) });
                    }
                    Event::Rift { .. } => out.push(Cue { frame: m.frame, name: "blast", gain: 0.0, x: 480.0 }),
                    Event::Bump { b, .. } => out.push(Cue { frame: m.frame, name: "hit_flesh", gain: -2.0, x: at(b) }),
                    Event::Surge { t } => out.push(Cue { frame: m.frame, name: "zap", gain: 0.0, x: at(t) }),
                    Event::Phase { u } => out.push(Cue { frame: m.frame, name: "blast", gain: 2.0, x: at(u) }),
                    // the habits: time turned back, a cocoon spun, the banner raised, the bell rung
                    Event::Rewind { t } | Event::Banner { u: t } => out.push(Cue { frame: m.frame, name: "heal", gain: 0.0, x: at(t) }),
                    Event::Cocoon { t } => out.push(Cue { frame: m.frame, name: "squish", gain: 0.0, x: at(t) }),
                    Event::Bell { u } => out.push(Cue { frame: m.frame, name: "zap", gain: -2.0, x: at(u) }),
                    // Бомба с фитилём: the burst
                    Event::Bomb { x, y, left: 0 } => out.push(Cue { frame: m.frame, name: "blast", gain: 0.0, x: Self::spot(x, y, 1).0 }),
                    // Огненный смерч: its roar each round it roams
                    Event::Storm { x, y, .. } => out.push(Cue { frame: m.frame, name: "roar", gain: -6.0, x: Self::spot(x, y, 1).0 }),
                    _ => {}
                }
            }
        }
        let end = if self.outcome.winner == Some(self.mine) { "win" } else { "lose" };
        if last && (!self.live || self.outcome.rounds > 0) {
            out.push(Cue { frame: self.frames() + 2, name: end, gain: 0.0, x: 480.0 });
        }
        out.sort_by_key(|c| c.frame);
        // a volley that kills five at once: two deaths are heard, the rest would only be a wall of noise; a second
        // blow of a kind within a third of a second comes a little quieter
        let cap = |n: &str| match n {
            "chime" | "creak" | "howl" | "drain" => 1,
            "squish" | "death_rattle" | "break" | "miss" | "blast" | "shot" | "man_down" | "undead_down" | "beast_down"
            | "wail" | "roar" | "caw" => 2,
            "bite" | "hit_metal" | "hit_flesh" | "zap" | "steel" | "bolt" | "bones" | "growl" => 3,
            _ => usize::MAX,
        };
        let mut kept: Vec<Cue> = vec![];
        for c in out {
            let near = kept.iter().rev().take_while(|k| c.frame - k.frame < 8).filter(|k| k.name == c.name).count();
            if near >= cap(c.name) {
                continue;
            }
            kept.push(Cue { gain: c.gain - 3.0 * near as f32, ..c });
        }
        kept
    }

    /// The numbers and effects of the whole battle, each with the frame it starts on.
    pub fn sparks(&self) -> (Vec<Number>, Vec<Effect>) {
        self.sparks_in(0..self.rounds.len())
    }

    /// The numbers and effects of rounds `rs`.
    pub fn sparks_in(&self, rs: std::ops::Range<usize>) -> (Vec<Number>, Vec<Effect>) {
        let mut nums = vec![];
        let mut fx = vec![];
        for r in rs {
            let after = &self.rounds[r].after;
            let mut last_volley: Option<(usize, i32)> = None;
            // who cast something this round: its hits are shown by the cast's own effect, not a spark each
            let mut cast_by: Vec<usize> = vec![];
            // the Inventor's net has run this round: his hits from now on are its jolts, not bolts from his glove
            let mut netted: Vec<usize> = vec![];
            for m in self.moments(r) {
                let at = |id: usize| {
                    let s = after[id];
                    Self::spot(s.x, s.y, s.fp)
                };
                match m.ev {
                    Event::Hit { a, t, dmg } => {
                        // a blow inside a belly: nothing to show where it is digested
                        if !after[t].present && after[t].alive {
                            continue;
                        }
                        let (x, y) = at(t);
                        let att = &self.units[a];
                        let swarm_hits = !att.machine;
                        let style = if dmg <= 0 {
                            NumStyle::Miss
                        } else if swarm_hits && dmg >= 10 {
                            NumStyle::Crit
                        } else if swarm_hits {
                            NumStyle::Hit
                        } else {
                            NumStyle::Hurt
                        };
                        // blows on one unit in quick succession: one number that grows and pops again with each
                        // (a second miss replaces the first)
                        let kin = |p: NumStyle| p == style || matches!((p, style), (NumStyle::Hit, NumStyle::Crit) | (NumStyle::Crit, NumStyle::Hit));
                        let prev = nums.iter().rposition(|n: &Number| n.t == t && n.end > m.frame && m.frame - n.start < 14 && kin(n.style));
                        if let Some(j) = prev {
                            nums[j].end = m.frame;
                        }
                        let (value, style) = match prev {
                            Some(j) if style != NumStyle::Miss => {
                                (nums[j].value + dmg, if nums[j].style == NumStyle::Crit { NumStyle::Crit } else { style })
                            }
                            _ => (dmg.max(0), style),
                        };
                        // a sum never shows more than the unit had: three shells into one ant are not "−86"
                        let value = value.min(self.units[t].max_hp.max(1));
                        let text = match style {
                            NumStyle::Miss => t_("num.miss"),
                            NumStyle::Crit => format!("{value}!"),
                            NumStyle::Hurt => format!("-{value}"),
                            _ => format!("{value}"),
                        };
                        nums.push(Number { text, style, x, y, start: m.frame, t, k: 0, value, end: i32::MAX });
                        if cast_by.contains(&a) {
                            continue;
                        }
                        if netted.contains(&a) {
                            fx.push(Effect { name: "zap-hit", x, y: y - 14.0, start: m.frame, link: None, flip: false, from: None });
                            continue;
                        }
                        let name: &'static str = match att.name.as_str() {
                            "Мудрец" | "Изобретатель" => {
                                fx.push(Effect { name: "bolt", x, y, start: m.frame, link: Some((a, t)), flip: false, from: None });
                                "zap-hit"
                            }
                            "Орудие" => {
                                // a volley: one blast over the cell for all the hits it makes at once
                                if last_volley.map(|(v, fr)| v == a && (m.frame - fr) < 6).unwrap_or(false) {
                                    continue;
                                }
                                last_volley = Some((a, m.frame));
                                "small-explosion"
                            }
                            // the swarm with a Sage's or an Inventor's current in its bite (Мимикрия): its bites crackle
                            _ if !att.machine && self.rounds[r].mimic[att.side as usize % 2] & sim::battle::MIMIC_SHOCK != 0 && (a + t) % 3 == 0 => "zap-hit",
                            _ => "hit-spark",
                        };
                        fx.push(Effect { name, x, y: if name == "hit-spark" { y - 14.0 } else { y }, start: m.frame, link: None, flip: false, from: None });
                    }
                    Event::Cast { u, kind, t } => {
                        use sim::Cast;
                        // what the cast's own effect shows in place of a spark a blow (a fireball's burst, a shell's,
                        // the quake's, a bolt, the grapeshot, the trample); the rest go off besides its blows
                        if matches!(kind, Cast::Fireball | Cast::Volley | Cast::Quake | Cast::Bolt | Cast::PointBlank | Cast::Trample | Cast::Rockets | Cast::Piledriver) {
                            cast_by.push(u);
                        }
                        let (tx, ty) = at(t);
                        let (ux, uy) = at(u);
                        let left = tx < ux;
                        let fx_at = |name, x, y, start, flip| Effect { name, x, y, start, link: None, flip, from: None };
                        match kind {
                            Cast::Fireball => {
                                fx.push(Effect { name: "fireball", x: tx, y: ty - 16.0, start: m.frame, link: None, flip: left, from: Some((ux, uy - 40.0)) });
                                fx.push(fx_at("small-explosion", tx, ty, m.frame + FLY, false));
                            }
                            Cast::Volley => fx.push(fx_at("small-explosion", tx, ty, m.frame + 2, false)),
                            Cast::Quake => fx.push(fx_at("ground-slam", ux, uy, m.frame, false)),
                            Cast::Overload | Cast::Tinker => {
                                fx.push(Effect { name: "bolt", x: tx, y: ty, start: m.frame, link: Some((u, t)), flip: false, from: None });
                                fx.push(fx_at("zap-hit", tx, ty - 20.0, m.frame, false));
                            }
                            Cast::Flash => fx.push(fx_at("mana-burst", ux, uy, m.frame, false)),
                            Cast::Spit => {
                                fx.push(Effect { name: "gob", x: tx, y: ty - 8.0, start: m.frame, link: None, flip: left, from: Some((ux, uy - 10.0)) });
                                fx.push(fx_at("acid-splash", tx, ty, m.frame + FLY, false));
                            }
                            Cast::Bolt => {
                                if (tx - ux).abs() + (ty - uy).abs() > 1.6 * CW {
                                    // the catapult's stone, thrown in an arc
                                    fx.push(Effect { name: "stone", x: tx, y: ty - 10.0, start: m.frame, link: None, flip: left, from: Some((ux, uy - 50.0)) });
                                    fx.push(fx_at("hit-spark", tx, ty - 14.0, m.frame + FLY, false));
                                } else {
                                    fx.push(Effect { name: "bolt", x: tx, y: ty, start: m.frame, link: Some((u, t)), flip: false, from: None });
                                    fx.push(fx_at("zap-hit", tx, ty - 20.0, m.frame, false));
                                }
                            }
                            Cast::PointBlank => fx.push(fx_at("muzzle-shotgun", ux, uy - 6.0, m.frame, left)),
                            // the Devourer's jaws close on the fallen: blood where it lay
                            Cast::Devour => fx.push(fx_at("devour-splash", tx, ty, m.frame + 2, false)),
                            // its third stage: one blow, and all the small ones round it are under its feet
                            Cast::Trample => fx.push(fx_at("ground-slam", ux, uy, m.frame, false)),
                            // the Forge breathes its heat on the one it sets alight
                            Cast::Kindle => fx.push(fx_at("fire-breath", ux, uy - 34.0, m.frame, left)),
                            // the hurled one comes down: the ground bursts where it lands
                            Cast::Hurl => fx.push(fx_at("ground-slam", tx, ty, m.frame + FLY, false)),
                            // a part torn off the fallen, bolted on the golem with a spark
                            Cast::Trophy => {
                                fx.push(Effect { name: "bolt", x: tx, y: ty, start: m.frame, link: Some((u, t)), flip: false, from: None });
                                fx.push(fx_at("hit-spark", tx, ty - 20.0, m.frame, false));
                                nums.push(Number { text: t_("num.trophy"), style: NumStyle::Status, x: tx, y: ty, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                            }
                            // the sickness passes on: a green puff on the newly infected
                            Cast::Contagion => fx.push(fx_at("acid-splash", tx, ty - 6.0, m.frame, false)),
                            // a wall rises: a mason's with a thud of its own, the blueprint's all at once, with dust
                            Cast::Lay if self.units[u].name == "Каменщик" => fx.push(fx_at("ground-slam", tx, ty, m.frame, false)),
                            Cast::Lay => fx.push(fx_at("hit-spark", tx, ty - 10.0, m.frame, false)),
                            // the Necromancer's call: a cold burst where the dead get up
                            Cast::Raise => fx.push(fx_at("mana-burst", tx, ty - 8.0, m.frame, false)),
                            // a wolf out of the woods: the brush bursts where it comes
                            Cast::Call => fx.push(fx_at("ground-slam", tx, ty, m.frame, false)),
                            // the chaplain's prayer: a light round it
                            Cast::Pray => fx.push(fx_at("mana-burst", ux, uy - 10.0, m.frame, false)),
                            // the chaplain falls: a light where he lay, his own round him healed
                            Cast::Martyr => fx.push(fx_at("heal", ux, uy - 8.0, m.frame, false)),
                            // the Hive Mind's capture: a burst of thought over the one taken
                            Cast::Capture => fx.push(fx_at("mana-burst", tx, ty - 10.0, m.frame, false)),
                            // the roots break the ground round the Master of the Thicket
                            Cast::Roots => fx.push(fx_at("ground-slam", ux, uy, m.frame, false)),
                            // the shoulder turret's shot: a flash at the muzzle (the hit shows its own spark)
                            Cast::Turret => fx.push(fx_at("muzzle-shotgun", ux, uy - 30.0, m.frame, left)),
                            // the claw lifts the one it grabs: a spark at the grip
                            Cast::Claw => fx.push(fx_at("hit-spark", tx, ty - 18.0, m.frame, false)),
                            // a rocket off the back, in an arc, and its burst of fire
                            Cast::Rockets => {
                                fx.push(Effect { name: "fireball", x: tx, y: ty - 16.0, start: m.frame, link: None, flip: left, from: Some((ux, uy - 50.0)) });
                                fx.push(fx_at("small-explosion", tx, ty, m.frame + FLY, false));
                            }
                            // the harpooned one lands at the golem's side (its flight is the throw before)
                            Cast::Harpoon => fx.push(fx_at("hit-spark", tx, ty - 14.0, m.frame + FLY, false)),
                            // the pile-drive: the ground jumps under the one struck
                            Cast::Piledriver => fx.push(fx_at("ground-slam", tx, ty, m.frame, false)),
                            // the magnet: a crackle between it and the one it drags in
                            Cast::Magnet => {
                                fx.push(Effect { name: "bolt", x: tx, y: ty, start: m.frame, link: Some((u, t)), flip: false, from: None });
                                fx.push(fx_at("hit-spark", tx, ty - 14.0, m.frame, false));
                            }
                            // the push-back: the ground bursts round it
                            Cast::Repel => fx.push(fx_at("ground-slam", ux, uy, m.frame, false)),
                            // the reflected blow: a flash on the plate, and its name over it
                            Cast::Reflect => {
                                fx.push(fx_at("hit-spark", ux, uy - 24.0, m.frame, false));
                                nums.push(Number { text: t_("num.reflect"), style: NumStyle::Status, x: ux, y: uy, start: m.frame, t: u, k: 0, value: 0, end: i32::MAX });
                            }
                            // crushed against what stands behind it
                            Cast::Breaker => {
                                fx.push(fx_at("ground-slam", tx, ty, m.frame, false));
                                nums.push(Number { text: t_("num.crushed"), style: NumStyle::Status, x: tx, y: ty, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                            }
                            // the saw legs bite as it rolls past
                            Cast::SawCut => fx.push(fx_at("hit-spark", tx, ty - 8.0, m.frame, !left)),
                            // the tracks roll over the small ones
                            Cast::Crush => fx.push(fx_at("ground-slam", tx, ty, m.frame, false)),
                            // a construction golem deploys: dust where it digs in, and the word over it
                            Cast::Deploy => {
                                fx.push(fx_at("ground-slam", ux, uy, m.frame, false));
                                nums.push(Number { text: t_("num.deploy"), style: NumStyle::Status, x: ux, y: uy, start: m.frame, t: u, k: 0, value: 0, end: i32::MAX });
                            }
                            // boiling tar before the cauldron
                            Cast::Cauldron => fx.push(fx_at("acid-splash", tx, ty - 4.0, m.frame, false)),
                            Cast::Press => fx.push(fx_at("ground-slam", tx, ty, m.frame, false)),
                            Cast::Tower => {
                                fx.push(Effect { name: "bolt", x: tx, y: ty, start: m.frame, link: Some((u, t)), flip: false, from: None });
                                fx.push(fx_at("zap-hit", tx, ty - 20.0, m.frame, false));
                            }
                            // the crane sets the lifted one down: dust where it lands
                            Cast::Crane => fx.push(fx_at("ground-slam", tx, ty, m.frame + 2, false)),
                            Cast::Forge => fx.push(fx_at("hit-spark", tx, ty - 20.0, m.frame, false)),
                            // the frame pools': the ground jolts round the Sage; the wall of fire (its flames are on
                            // the ground) bursts up where it is laid; the blades glow on the golem
                            Cast::Discharge => fx.push(fx_at("zap-hit", ux, uy - 6.0, m.frame, false)),
                            Cast::Firewall => fx.push(fx_at("fire-breath", tx, ty - 20.0, m.frame, left)),
                            Cast::Blades => {
                                fx.push(Effect { name: "bolt", x: tx, y: ty, start: m.frame, link: Some((u, t)), flip: false, from: None });
                                fx.push(fx_at("burn-body", tx, ty - 20.0, m.frame, false));
                            }
                            // the whistle's steam; the maw's fire; the firebox swallowing the burning one
                            Cast::Whistle => fx.push(fx_at("mana-burst", ux, uy - 40.0, m.frame, false)),
                            Cast::Breath => fx.push(fx_at("fire-breath", ux, uy - 30.0, m.frame, left)),
                            Cast::Gulp => fx.push(fx_at("fire-breath", tx, ty - 10.0, m.frame, !left)),
                            // the bomb thrown in an arc (its fuse and its burst are `Event::Bomb`)
                            Cast::Bomb => fx.push(Effect { name: "stone", x: tx, y: ty - 6.0, start: m.frame, link: None, flip: left, from: Some((ux, uy - 40.0)) }),
                            // the oil can, the weld, the oil tank's gob
                            Cast::Grease => fx.push(fx_at("hit-spark", tx, ty - 10.0, m.frame, false)),
                            Cast::Weld => {
                                fx.push(fx_at("hit-spark", tx, ty - 16.0, m.frame, false));
                                fx.push(fx_at("hit-spark", tx, ty - 6.0, m.frame + 2, true));
                            }
                            Cast::Oil => {
                                fx.push(Effect { name: "gob", x: tx, y: ty - 8.0, start: m.frame, link: None, flip: left, from: Some((ux, uy - 10.0)) });
                                nums.push(Number { text: t_("num.oil"), style: NumStyle::Status, x: tx, y: ty, start: m.frame + FLY, t, k: 0, value: 0, end: i32::MAX });
                            }
                            // the crane catches the falling one
                            Cast::Hoist => {
                                fx.push(fx_at("ground-slam", tx, ty, m.frame + 2, false));
                                nums.push(Number { text: t_("num.hoist"), style: NumStyle::Status, x: tx, y: ty, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                            }
                            // the shot lost in the smoke: a puff where it went
                            Cast::Smoke => {
                                fx.push(fx_at("mana-burst", tx, ty - 10.0, m.frame, false));
                                nums.push(Number { text: t_("num.smoke"), style: NumStyle::Status, x: tx, y: ty, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                            }
                            // the hot ball rolls on: sparks where it leaves the one it hit
                            Cast::Hotshot => fx.push(fx_at("small-explosion", tx, ty, m.frame + FLY, false)),
                            // the dash's jet; the ball off one enemy to the next; the fires gathering into the storm
                            Cast::Nozzles => fx.push(fx_at("fire-breath", ux, uy - 20.0, m.frame, !left)),
                            Cast::Bounce => {
                                fx.push(Effect { name: "stone", x: tx, y: ty - 6.0, start: m.frame + FLY, link: None, flip: left, from: Some((ux, uy - 10.0)) });
                                fx.push(fx_at("burn-body", tx, ty - 16.0, m.frame + 2 * FLY, false));
                            }
                            Cast::Storm => fx.push(fx_at("fireball", ux, uy - 10.0, m.frame, false)),
                            // the shot rings off the dome
                            Cast::Dome => {
                                fx.push(fx_at("mana-burst", ux, uy - 50.0, m.frame, false));
                                nums.push(Number { text: t_("num.dome"), style: NumStyle::Status, x: ux, y: uy, start: m.frame, t: u, k: 0, value: 0, end: i32::MAX });
                            }
                            // the poker flings the enemy into the fire
                            Cast::Poker => {
                                fx.push(fx_at("hit-spark", tx, ty - 14.0, m.frame, false));
                                fx.push(fx_at("burn-body", tx, ty - 16.0, m.frame + 2, false));
                            }
                            // the boiler-bomb goes up
                            Cast::CoreBlast => {
                                fx.push(fx_at("fireball", ux, uy - 10.0, m.frame, false));
                                nums.push(Number { text: t_("num.blast"), style: NumStyle::Status, x: ux, y: uy, start: m.frame, t: u, k: 0, value: 0, end: i32::MAX });
                            }
                            // the firebox doused: steam, and the word over it
                            Cast::Douse => {
                                fx.push(fx_at("mana-burst", ux, uy - 30.0, m.frame, false));
                                nums.push(Number { text: t_("num.doused"), style: NumStyle::Status, x: ux, y: uy, start: m.frame, t: u, k: 0, value: 0, end: i32::MAX });
                            }
                            // an artifact at work: its name over the one it worked on, and a flash of its own
                            Cast::Relic { a } => {
                                use sim::model::Artifact as A;
                                match a {
                                    A::Baraban | A::Zerkalo => fx.push(fx_at("mana-burst", tx, ty - 8.0, m.frame, false)),
                                    A::Kapkan => fx.push(fx_at("ground-slam", tx, ty, m.frame, false)),
                                    A::Tsep => fx.push(fx_at("hit-spark", tx, ty - 14.0, m.frame, false)),
                                    _ => {}
                                }
                                // the mirror goes off only as the glint (its pair with the spyglass): named so
                                let text = if a == A::Zerkalo { t_("pair.glint") } else { t_(&format!("art.{}", a.key())) };
                                nums.push(Number { text, style: NumStyle::Status, x: tx, y: ty, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                            }
                        }
                    }
                    // Огненный смерч: the storm where it roams this round
                    Event::Storm { x, y, .. } => {
                        let (sx, sy) = Self::spot(x, y, 1);
                        fx.push(Effect { name: "fire-breath", x: sx, y: sy - 18.0, start: m.frame, link: None, flip: false, from: None });
                        fx.push(Effect { name: "burn-body", x: sx, y: sy - 8.0, start: m.frame + 2, link: None, flip: true, from: None });
                    }
                    // Бомба с фитилём: the fuse hisses on the cell; then it bursts
                    Event::Bomb { x, y, left } => {
                        let (sx, sy) = Self::spot(x, y, 1);
                        let (name, dy) = if left == 0 { ("small-explosion", 0.0) } else { ("hit-spark", 8.0) };
                        fx.push(Effect { name, x: sx, y: sy - dy, start: m.frame, link: None, flip: false, from: None });
                    }
                    Event::Arc { a, b } => {
                        netted.push(a);
                        netted.push(b);
                        // the Inventor's hits after the net are its jolts (he is one of its ends or not)
                        if let Some(inv) = self.units.iter().position(|u| u.name == "Изобретатель" && u.side == self.units[a].side) {
                            netted.push(inv);
                        }
                        let (x, y) = at(b);
                        fx.push(Effect { name: "tesla", x, y, start: m.frame, link: Some((a, b)), flip: false, from: None });
                    }
                    Event::Swallow { u, t } => {
                        let b = self.rounds[r].before[t];
                        let (x, y) = Self::spot(b.x, b.y, b.fp);
                        let _ = u;
                        fx.push(Effect { name: "devour-splash", x, y, start: m.frame, link: None, flip: false, from: None });
                        nums.push(Number { text: t_("num.swallowed"), style: NumStyle::Status, x, y, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                    }
                    Event::Burst { t } => {
                        let (x, y) = at(t);
                        fx.push(Effect { name: "devour-splash", x, y, start: m.frame, link: None, flip: false, from: None });
                    }
                    Event::Morph { from, .. } => {
                        let st = self.rounds[r].before[from];
                        let (x, y) = Self::spot(st.x, st.y, st.fp);
                        fx.push(Effect { name: "acid-splash", x, y: y - 4.0, start: m.frame, link: None, flip: false, from: None });
                    }
                    // lightning from the sky, its number on the one it struck
                    Event::Strike { t } => {
                        let (x, y) = at(t);
                        fx.push(Effect { name: "sky", x, y, start: m.frame, link: None, flip: false, from: None });
                        fx.push(Effect { name: "zap-hit", x, y: y - 14.0, start: m.frame + 1, link: None, flip: false, from: None });
                    }
                    Event::Nature { t, dmg } => {
                        let (x, y) = at(t);
                        nums.push(Number { text: format!("-{dmg}"), style: NumStyle::Hurt, x, y, start: m.frame, t, k: 0, value: dmg, end: i32::MAX });
                    }
                    // the earth splits along a column: dust bursting up all along it
                    Event::Rift { x } => {
                        for row in (0..sim::battle::H).step_by(4) {
                            let (sx, sy) = Self::spot(x, row, 1);
                            fx.push(Effect { name: "ground-slam", x: sx, y: sy, start: m.frame + row / 4, link: None, flip: false, from: None });
                        }
                    }
                    // Кегли: a thump where they crash, and a word for it
                    Event::Bump { b, .. } => {
                        let (x, y) = at(b);
                        fx.push(Effect { name: "hit-spark", x, y: y - 10.0, start: m.frame, link: None, flip: false, from: None });
                        nums.push(Number { text: t_("num.bump"), style: NumStyle::Status, x, y, start: m.frame, t: b, k: 0, value: 0, end: i32::MAX });
                    }
                    Event::Surge { t } => {
                        let (x, y) = at(t);
                        fx.push(Effect { name: "zap-hit", x, y: y - 6.0, start: m.frame, link: None, flip: false, from: None });
                    }
                    // a boss's second phase: a burst round it and a word for it
                    Event::Phase { u } => {
                        let (x, y) = at(u);
                        fx.push(Effect { name: "mana-burst", x, y: y - 20.0, start: m.frame, link: None, flip: false, from: None });
                        fx.push(Effect { name: "ground-slam", x, y, start: m.frame + 2, link: None, flip: false, from: None });
                        nums.push(Number { text: t_("num.phase"), style: NumStyle::Status, x, y, start: m.frame, t: u, k: 0, value: 0, end: i32::MAX });
                    }
                    Event::Defy { t } => {
                        let (x, y) = at(t);
                        nums.push(Number { text: t_("num.defy"), style: NumStyle::Status, x, y, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                    }
                    // Песочные часы: its time turns back
                    Event::Rewind { t } => {
                        let (x, y) = at(t);
                        fx.push(Effect { name: "mana-burst", x, y: y - 10.0, start: m.frame, link: None, flip: false, from: None });
                        nums.push(Number { text: t_("num.rewind"), style: NumStyle::Status, x, y, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                    }
                    // Кокон: the Plague pupates
                    Event::Cocoon { t } => {
                        let (x, y) = at(t);
                        fx.push(Effect { name: "acid-splash", x, y: y - 6.0, start: m.frame, link: None, flip: false, from: None });
                        nums.push(Number { text: t_("num.cocoon"), style: NumStyle::Status, x, y, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                    }
                    // Знамя: the banner rises over the one that picked it up
                    Event::Banner { u } => {
                        let (x, y) = at(u);
                        fx.push(Effect { name: "mana-burst", x, y: y - 20.0, start: m.frame, link: None, flip: false, from: None });
                        nums.push(Number {
                            text: t_("num.banner"),
                            style: NumStyle::Status,
                            x,
                            y,
                            start: m.frame,
                            t: u,
                            k: 0,
                            value: 0,
                            end: i32::MAX,
                        });
                    }
                    // Помутнение: a word over the muddled
                    Event::Muddled { t } => {
                        let (x, y) = at(t);
                        nums.push(Number { text: t_("num.muddled"), style: NumStyle::Status, x, y, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                    }
                    // Колокол: a ring of sound round the leader
                    Event::Bell { u } => {
                        let (x, y) = at(u);
                        fx.push(Effect { name: "ground-slam", x, y, start: m.frame, link: None, flip: false, from: None });
                        nums.push(Number {
                            text: t_("num.bell"),
                            style: NumStyle::Status,
                            x,
                            y,
                            start: m.frame,
                            t: u,
                            k: 0,
                            value: 0,
                            end: i32::MAX,
                        });
                    }
                    Event::Swap { a, b, ax, ay, bx, by } => {
                        for (id, ox, oy) in [(a, ax, ay), (b, bx, by)] {
                            let (x, y) = Self::spot(ox, oy, self.units[id].fp);
                            fx.push(Effect { name: "mana-burst", x, y, start: m.frame, link: None, flip: false, from: None });
                            let (nx, ny) = at(id);
                            fx.push(Effect { name: "mana-burst", x: nx, y: ny, start: m.frame + 1, link: None, flip: false, from: None });
                        }
                        let (x, y) = at(b);
                        nums.push(Number { text: t_("num.swapped"), style: NumStyle::Status, x, y, start: m.frame, t: b, k: 0, value: 0, end: i32::MAX });
                    }
                    Event::Heal { t, amount, .. } => {
                        let (x, y) = at(t);
                        nums.push(Number { text: format!("+{amount}"), style: NumStyle::Heal, x, y, start: m.frame, t, k: 0, value: amount, end: i32::MAX });
                        fx.push(Effect { name: "heal", x, y, start: m.frame, link: None, flip: false, from: None });
                    }
                    Event::Poison { t, dmg } | Event::Burn { t, dmg } => {
                        let (x, y) = at(t);
                        nums.push(Number { text: format!("{dmg}"), style: NumStyle::Poison, x, y, start: m.frame, t, k: 0, value: dmg, end: i32::MAX });
                    }
                    Event::Absorbed { t } => {
                        let (x, y) = at(t);
                        if let Some(j) = nums.iter().rposition(|n: &Number| n.t == t && n.style == NumStyle::Miss && m.frame - n.start < 14) {
                            nums[j].end = m.frame;
                        }
                        nums.push(Number { text: t_("num.miss"), style: NumStyle::Miss, x, y, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                    }
                    Event::Stun { t } => {
                        let (x, y) = at(t);
                        nums.push(Number { text: t_("num.stun"), style: NumStyle::Status, x, y, start: m.frame, t, k: 0, value: 0, end: i32::MAX });
                    }
                    _ => {}
                }
            }
        }
        // numbers over one unit close in time take the next place up
        for i in 0..nums.len() {
            let busy = (0..i)
                .filter(|&j| nums[j].t == nums[i].t && nums[i].start - nums[j].start < 14 && nums[j].end > nums[i].start)
                .map(|j| nums[j].k)
                .collect::<Vec<_>>();
            nums[i].k = (0..).find(|k| !busy.contains(k)).unwrap_or(0);
        }
        (nums, fx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::data;

    /// A swarm without Мимикрия takes nothing up from the machines it breaks: no weapon under its count, no crackle in
    /// its bites; with it, it does.
    #[test]
    fn mimicry_only_for_a_swarm_that_has_it() {
        let forges: Vec<Template> = (0..4).map(|_| data::gorn()).collect();
        let plain = record_of(5, &forges, &data::start_matka());
        assert!(plain.rounds.iter().all(|r| r.mimic == [0, 0]), "a swarm without Мимикрия took a weapon up");
        let mut mimics = data::start_matka();
        for t in &mut mimics {
            if !t.has(Trait::Leader) {
                t.traits.push(Trait::Mimic);
            }
        }
        let with = record_of(5, &forges, &mimics);
        assert!(with.rounds.iter().any(|r| r.mimic[1] != 0), "the swarm with Мимикрия took nothing up from the forges");
    }

    /// The Forge's flame is shown when its heat sets someone alight, once each time — not on its every punch.
    #[test]
    fn the_forge_breathes_when_it_kindles() {
        let forges: Vec<Template> = (0..3).map(|_| data::gorn()).collect();
        let rec = record_of(9, &forges, &data::start_matka());
        let kindles = rec.rounds.iter().flat_map(|r| r.events.iter()).filter(|e| matches!(e, Event::Cast { kind: sim::Cast::Kindle, .. })).count();
        let punches = rec.rounds.iter().flat_map(|r| r.events.iter()).filter(|e| matches!(e, Event::Hit { a, .. } if rec.units[*a].name == "Горн")).count();
        let (_, fx) = rec.sparks();
        let breaths = fx.iter().filter(|e| e.name == "fire-breath").count();
        assert!(kindles > 0 && punches > kindles, "kindles {kindles}, punches {punches}");
        assert_eq!(breaths, kindles, "a breath for each kindling, not for each of {punches} punches");
    }
}
