//! A run (поход): the class and leader chosen, fifteen battles, a boss every fifth; before each step a choice of two
//! or three roads — a battle (the enemy's whole army in view, its reward), an elite, the trader, an event, a camp.
//! Between battles: the spoils (currency, a find — one of three recruits, an artifact from an elite or a boss).
//!
//! Who the enemy is stays an open question of the concept; for now each class fights the other (the only armies
//! the game can draw). The enemy is fitted to the player's army: candidates of growing strength are played out a
//! few dozen times and the strongest one still beaten often enough is taken — the share falls from about 85 % at
//! the start to about 65 % by the end, 60 % for an elite, 50 % for a boss. These numbers are a frame to play in,
//! not balance.
//!
//! Losses stay: a golem killed in battle is broken (it sits battles out until repaired — at a camp or the trader);
//! a creature of the swarm killed is gone (the swarm grows back at the hive). A leader always comes back.
//! A battle lost ends the run.

use crate::battle::Battle;
use crate::data::{self, Caste, Form};
use crate::model::{Ability, Affix, Element, Template, Trait, Weather};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const FIGHTS: u32 = 15;
/// Where a mutation goes: the whole swarm (`Target::Form(SWARM)` — one target, nothing to pick).
pub const SWARM: &str = "*";
pub const BOSS_EVERY: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    Foundry,
    Swarm,
}

impl Class {
    pub fn other(self) -> Class {
        match self {
            Class::Foundry => Class::Swarm,
            Class::Swarm => Class::Foundry,
        }
    }
    /// The four leaders' own keys in units.ron, in the order of `leaders`.
    pub fn leader_keys(self) -> [&'static str; 4] {
        match self {
            Class::Foundry => ["otets_kolossa", "izobretatel", "manyak", "zodchiy"],
            Class::Swarm => ["matka", "razum", "pozhiratel", "kukushka"],
        }
    }
    /// The start armies of the four leaders (armies.ron).
    pub fn leaders(self) -> [&'static str; 4] {
        match self {
            Class::Foundry => ["start_otets", "start_izobretatel", "start_manyak", "start_zodchiy"],
            Class::Swarm => ["start_matka", "start_razum", "start_pozhiratel", "start_kukushka"],
        }
    }
}

pub use crate::model::{Artifact, Pair};

impl Artifact {
    /// What it does to a body of the army (`leader`: the one that carries the banner, the bell, the drum, the tar, the
    /// censer and the trap; `awake`: it has woken): not numbers but habits (CONCEPT.md, «Повадки вместо цифр»).
    pub fn apply(self, t: &mut Template, leader: bool, awake: bool) {
        let before = t.traits.len();
        let mut add = |x: Trait| {
            if !t.traits.contains(&x) {
                t.traits.push(x);
            }
        };
        match self {
            // the banner rises when half the army has fallen
            Artifact::Znamya if leader => add(Trait::Banner),
            // a dash in the first round: every first blow from the run-up
            Artifact::Sapogi => add(Trait::Charge),
            // a kill mends those beside the killer
            Artifact::Chasha => add(Trait::Chalice),
            // every blow flattens a point of armor, but they strike last (awoken, in their turn again)
            Artifact::Nakovalnya => {
                add(Trait::Crush);
                if !awake {
                    t.init = 0;
                }
            }
            // the leader's bell stuns the enemies round him every fourth round
            Artifact::Kolokol if leader => add(Trait::Bell),
            // the highest roll strikes double and stuns
            Artifact::Grani => add(Trait::LoadedDice),
            // a lethal blow turns time back, once
            Artifact::Chasy => add(Trait::Hourglass),
            // shooters' shots set alight, they see in the night (awoken, a cell further)
            Artifact::Fonar if t.range > 1 => {
                add(Trait::Flare);
                if awake {
                    t.range += 1;
                }
            }
            // a lottery: the die twice as big, the bonus less by half the old die (the same blow on the average)
            Artifact::Iskra if t.die > 1 => {
                add(Trait::Spark);
                t.bonus -= (t.die / 2) as i32;
                t.die *= 2;
            }
            Artifact::Baraban if leader => add(Trait::Drum),
            Artifact::Tsep => add(Trait::Shackle),
            Artifact::Zerkalo => add(Trait::Lone),
            Artifact::Truba if t.range > 1 => add(Trait::Spyglass),
            Artifact::Smola if leader => add(Trait::Tar),
            Artifact::Kadilo if leader => add(Trait::Censer),
            Artifact::Kapkan if leader => add(Trait::Trap),
            _ => {}
        }
        // awoken: the body that took its habit knows it
        if awake && t.traits.len() > before {
            t.traits.push(Trait::Awake { a: self });
        }
    }
}

/// How much of the deployment zone an army may fill, in quarter-cells (a cell takes four small ones, two soldiers;
/// a golem its footprint's cells): three quarters of it, the rest is the room the formation needs.
pub const ROOM: i32 = crate::battle::ZONE * crate::battle::H * 4 * 3 / 4;

/// Battles a step of the enemy's fitting is measured by (fewer and an enemy of one strength comes out anywhere
/// from two thirds to half again of it).
const FIT_TRIES: u32 = 40;

/// How many steps an enemy's ladder has: enough to fill its zone with the smallest of them.
const LADDER: usize = (ROOM / 3) as usize;

pub fn room_cost(t: &Template) -> i32 {
    let f = crate::battle::footprint(t.size);
    match t.size {
        1 => 1,
        2 => 2,
        _ => f * f * 4,
    }
}

/// One of the player's army.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Member {
    pub id: u32,
    pub t: Template,
    /// A golem broken in battle: it sits battles out until repaired.
    pub broken: bool,
    /// The modules put on it in the run (finds.ron keys), in its cells.
    #[serde(default)]
    pub mods: Vec<String>,
    /// The level of each module (I–III), by its place in `mods`; missing — I.
    #[serde(default)]
    pub levels: Vec<u8>,
    /// Its core (a finds.ron key with `core`); empty — the cast one it was made with.
    #[serde(default)]
    pub core: String,
}

/// The highest level of a module.
pub const MAX_LEVEL: u8 = 3;
/// Metal a melting costs (CONCEPT.md, «Переплавка»).
pub const MELT: i32 = 3;

impl Member {
    /// The level of its `j`-th module (1–3).
    pub fn level(&self, j: usize) -> u8 {
        self.levels.get(j).copied().unwrap_or(1).clamp(1, MAX_LEVEL)
    }

    fn set_level(&mut self, j: usize, lv: u8) {
        while self.levels.len() < self.mods.len() {
            self.levels.push(1);
        }
        self.levels[j] = lv.clamp(1, MAX_LEVEL);
    }

    fn put(&mut self, key: String, lv: u8) {
        self.levels.truncate(self.mods.len());
        while self.levels.len() < self.mods.len() {
            self.levels.push(1);
        }
        self.mods.push(key);
        self.levels.push(lv);
    }

    /// Its `j`-th module taken off: the key and its level.
    fn take_off(&mut self, j: usize) -> (String, u8) {
        let lv = self.level(j);
        if j < self.levels.len() {
            self.levels.remove(j);
        }
        (self.mods.remove(j), lv)
    }
}

/// What a find is: bodies to take in, a module for a golem, a mutation for a breed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Find {
    #[default]
    Units,
    Module(String),
    Mutation(String),
    /// The trader's whetting: a golem's lowest module a level up (to place, not to take).
    Raise,
}

/// Where a module or a mutation goes: a golem of the army (its index), a breed (its form's name).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    Member(usize),
    Form(String),
}

/// A body's breed: its form's name without the caste («Оса (рабочая)» → «Оса»).
pub fn form_of(t: &Template) -> &str {
    t.name.split(" (").next().unwrap_or(&t.name)
}


/// Something to take into the army: a golem, a flock of the swarm. `key` names it for the game (the portrait, the
/// name): a unit's key in units.ron, or «form.caste» of the swarm.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Offer {
    pub key: String,
    pub units: Vec<Template>,
    pub price: i32,
    #[serde(default)]
    pub find: Find,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Fight,
    Elite,
    Boss,
    Merchant,
    Event,
    Camp,
    /// An event's ambush (`Effect::Fight`): not one of the run's battles — lost, the run goes on.
    Ambush,
}

impl Kind {
    pub fn is_battle(self) -> bool {
        matches!(self, Kind::Fight | Kind::Elite | Kind::Boss | Kind::Ambush)
    }
}

/// A road at the fork.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub kind: Kind,
    /// The enemy's army (a battle), the army it is grown from (its leader's start army, or «golems» / «swarm»).
    pub enemy: Vec<Template>,
    pub enemy_key: String,
    /// The currency the battle pays.
    pub reward: i32,
    /// Which event (an Event road).
    pub event: usize,
    /// How hard the battle is: 1 — the usual, 2 — dangerous (pays more, a rarer find), 3 — a boss.
    #[serde(default)]
    pub danger: u8,
    /// The sky over the battle (its enemy is fitted under it).
    #[serde(default)]
    pub weather: Weather,
    /// What an elite enemy is besides its numbers (armored, blazing…); its army is fitted with it.
    #[serde(default)]
    pub affix: Affix,
    /// A second one (Heat: elites with two affixes).
    #[serde(default)]
    pub affix2: Affix,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Reward {
    Money(i32),
    /// The Foundry: every broken golem mended, at this price (2 metal a golem).
    Repair(i32),
    /// The swarm: the brood — new bodies of the forms that fell, hatched from the survivors.
    Brood(Vec<Template>),
    /// One of these into the army, or none (a little currency for passing).
    Find(Vec<Offer>),
    Artifact(Artifact),
    /// After a boss: one of these for the leader, for good (keys of growth.ron).
    Growth(Vec<String>),
    /// An artifact woke in this battle (nothing to take: to see).
    Awoke(Artifact),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stats {
    pub won: u32,
    pub kills: u32,
    pub earned: i32,
    pub lost: u32,
}

/// The trader's stall: recruits, artifacts, one service (repairs for the Foundry, a clutch of workers for the swarm);
/// the goods drawn anew for a price, the army's artifacts bought back, the Foundry's whetting (a golem's module a
/// level up), the swarm's digesting (a mutation given back for biomass).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shop {
    pub offers: Vec<(Offer, bool)>,
    pub artifacts: Vec<(Artifact, i32, bool)>,
    pub service: i32,
    pub service_used: bool,
    /// How many times the goods were drawn anew.
    #[serde(default)]
    pub rerolls: u32,
    /// The whetting or the digesting done (once a visit).
    #[serde(default)]
    pub raised: bool,
}

/// What the Foundry's whetting at the trader costs (a module a level up).
pub const WHET: i32 = 8;
/// What the trader pays for an artifact, and for an awoken one.
pub const SELL: (i32, i32) = (8, 12);
/// The biomass a digested mutation gives back, for each of its levels.
pub const DIGEST: i32 = 4;

/// What an event's option does (events.ron; the game words each, CONCEPT.md «События»).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    /// Currency: a minus is a price (without it the option is shut).
    Money(i32),
    /// A new artifact.
    Artifact,
    /// This artifact (carried already or shut — any new one).
    Relic(Artifact),
    /// An artifact and a curse with it.
    Cursed,
    /// A curse (a burden for the rest of the run).
    Curse,
    /// A curse lifted.
    Cure,
    /// A sleeping artifact of the army wakes.
    Awaken,
    /// The Foundry: so many golems broken; the swarm: so many tenths of it dead.
    Hurt(u8),
    /// The Foundry: a golem gone for good; the swarm: a fifth of it.
    Give,
    /// A module (the Foundry) or a mutation (the swarm) a level up.
    Raise,
    /// A find, one of three (on the spoils' screen).
    Find,
    /// The leader's growth, now (on the spoils' screen).
    Grow,
    /// The Foundry: a golem the leadership holds; the swarm: a new mutation.
    Recruit,
    /// This fighter (units.ron) joins.
    Ally(String),
    /// The Foundry's leadership +n, the swarm's limit +5n, for good.
    Lead(i32),
    /// Every body of the army +n health, for good.
    Feast(i32),
    /// The Foundry: every broken golem mended; the swarm: bodies up to the limit.
    Repair,
    /// The Devourer fed now (its hunger over).
    Feed,
    /// An ambush to fight: an enemy as strong as an elite; won — an elite's spoils, lost — the fallen stay fallen and
    /// the run goes on. In the defense's sortie the squad fights it (`Defense::sortie_options`).
    Fight,
    /// The defense's sortie: the squad does not come back (golems gone for good, the swarm's brood dead).
    Lost,
    /// Remembered for a chain (`data::Event::needs`).
    Flag(String),
    /// A chance in a hundred of the first, else the second.
    Chance(u8, Vec<Effect>, Vec<Effect>),
}

/// A burden of the run (CONCEPT.md, «Жар»): the levels of Heat put them on from the start, a curse puts one on in the
/// middle of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Burden {
    /// Elites come with two affixes.
    Twin,
    /// Weather from the first battle, on half the roads.
    Storms,
    /// The trader's prices and the repairs half again as dear.
    Dear,
    /// Battles pay a quarter less.
    Greed,
    /// Every enemy a tenth stronger.
    Horde,
    /// Bosses a fifth stronger, and with an affix.
    Tyrant,
    /// Finds after a battle: two to choose from, not three.
    Scarce,
    /// The Foundry's leadership 2 less, the swarm's limit 10 less, for good.
    Lean,
    /// (a curse only) every body of the army a tenth less health.
    Frail,
}

impl Burden {
    pub fn key(self) -> &'static str {
        match self {
            Burden::Twin => "twin",
            Burden::Storms => "storms",
            Burden::Dear => "dear",
            Burden::Greed => "greed",
            Burden::Horde => "horde",
            Burden::Tyrant => "tyrant",
            Burden::Scarce => "scarce",
            Burden::Lean => "lean",
            Burden::Frail => "frail",
        }
    }
}

/// The levels of Heat: each puts the next of these on, on top of those before.
pub const HEAT: [Burden; 8] = [Burden::Twin, Burden::Storms, Burden::Dear, Burden::Greed, Burden::Horde, Burden::Tyrant, Burden::Scarce, Burden::Lean];
/// The curses an event can put on (those not on the run already).
pub const CURSES: [Burden; 5] = [Burden::Greed, Burden::Dear, Burden::Scarce, Burden::Frail, Burden::Twin];

/// What an event's option came to, for the game to say and do next.
#[derive(Clone, Debug, Default)]
pub struct EventOut {
    /// An option of chance: whether luck was with it.
    pub lucky: Option<bool>,
    /// The artifacts it gave.
    pub got: Vec<Artifact>,
    /// The artifacts it woke.
    pub woke: Vec<Artifact>,
    /// The curses it put on, the one it lifted.
    pub cursed: Vec<Burden>,
    pub cured: Option<Burden>,
    /// What is to be chosen on the spoils' screen (a find, the leader's growth).
    pub rewards: Vec<Reward>,
    /// An ambush to fight.
    pub fight: Option<Node>,
    /// The defense's sortie: the bodies of the squad lost for good, and those the option broke (golems hauled back,
    /// the swarm's dead).
    pub lost: u32,
    pub hurt: u32,
}

/// What a battle did to the player's army: who of `fighters()` was killed, how many of the enemy fell.
#[derive(Clone, Debug, Default)]
pub struct BattleResult {
    pub won: bool,
    pub dead: Vec<usize>,
    pub kills: u32,
    /// How many of the player's army each kind of enemy (`model::KNOWN` index) killed (Память роя).
    pub foe_kills: Vec<(u8, u32)>,
    /// The kinds of enemy (`model::KNOWN` indexes) the player's Devourer ate (Ты — то, что ты ешь).
    pub eaten: Vec<u8>,
    /// What each artifact (`Artifact::idx`) did for the player's side (`Battle::marks`): toward its awakening.
    pub marks: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub class: Class,
    pub leader: usize,
    pub seed: u64,
    rng: Rng,
    /// Battles won.
    pub fight: u32,
    pub money: i32,
    pub army: Vec<Member>,
    next_id: u32,
    /// The leader's member id: it always comes back from a battle and is never given away.
    pub leader_id: u32,
    pub artifacts: Vec<Artifact>,
    /// What each artifact (`Artifact::idx`) has done in the battles toward its awakening (`Battle::marks`).
    #[serde(default)]
    pub wake: Vec<u32>,
    /// The hidden pairs the player has seen: one half carried, the other met (offered or taken).
    #[serde(default)]
    pub met: Vec<Pair>,
    /// The level of Heat the run was begun at (CONCEPT.md, «Жар»): the first `heat` burdens of `HEAT` are on it.
    #[serde(default)]
    pub heat: u8,
    /// The curses the events put on in the run.
    #[serde(default)]
    pub curses: Vec<Burden>,
    /// What Heat's dear makes a price, in tenths of it (the run: 15 — half again; the defense its own).
    pub dear: u32,
    /// What the events remember for their chains: (flag, the battle it was set before).
    #[serde(default)]
    pub flags: Vec<(String, u32)>,
    /// The events taken in the run (each comes once).
    #[serde(default)]
    pub seen: Vec<String>,
    /// What is still shut for the player (CONCEPT.md, «Открытия»): keys of modules, mutations, artifacts, events —
    /// the run offers none of them.
    #[serde(default)]
    pub locked: Vec<String>,
    /// The Foundry's leadership the events gave, for good.
    #[serde(default)]
    pub lead_bonus: i32,
    /// The Devourer fed by an event: its hunger is over.
    #[serde(default)]
    pub fed: bool,
    /// The swarm's mutations (CONCEPT.md, «Рой — масса и мутации»): (key, level), in the order taken — on every body
    /// of the swarm and every brood after (a leader's own — the Devourer's — on the leader).
    #[serde(default)]
    pub mutations: Vec<(String, u8)>,
    /// The swarm's limit grown at the Hive (its rest: a clutch for good).
    #[serde(default)]
    pub extra: u32,
    /// How the leader has grown after the bosses (keys of growth.ron).
    #[serde(default)]
    pub growth: Vec<String>,
    /// Уклад (ways.ron): the hero's way the defense began with (empty — none).
    #[serde(default)]
    pub way: String,
    /// The module levels raised — whetted, found again, melted into (Сырой прототип's trial).
    #[serde(default)]
    pub raised: u32,
    /// The Father's foundry awake (Литейня проснулась; Последний из рода, the Colossus fallen): it casts, and leads as
    /// the others' does.
    #[serde(default)]
    pub forge_awake: bool,
    /// Память роя (the Hive Mind): the kinds of enemy the swarm remembers, `model::KNOWN` indexes, oldest first.
    #[serde(default)]
    pub memory: Vec<u8>,
    /// Ты — то, что ты ешь (the Devourer): how many of each kind of enemy (`model::KNOWN` index) it has eaten this run.
    #[serde(default)]
    pub diet: Vec<u32>,
    /// The world's enemies the run goes through, a faction an act of five battles (CONCEPT.md, «Враги»): run.ron keys
    /// in their order.
    #[serde(default)]
    pub acts: Vec<String>,
    /// The roads to choose from now.
    pub path: Vec<Node>,
    /// A stop (trader, event, camp) was taken since the last battle: the next fork is battles only.
    pub stopped: bool,
    pub stats: Stats,
    /// Some(true) — the last boss beaten; Some(false) — a battle lost.
    pub over: Option<bool>,
    /// The sky the enemy being fitted will fight under (a road's weather), and what it is (an elite's affix).
    #[serde(skip)]
    fit_weather: Weather,
    #[serde(skip)]
    fit_affix: Affix,
    #[serde(skip)]
    fit_affix2: Affix,
    /// Fit the enemy by battles now (the `fit` tool that writes fit.ron), not by the table; `fit_hint` — where to start
    /// looking (the size found for the budget before).
    #[serde(skip)]
    pub live_fit: bool,
    #[serde(skip)]
    pub fit_hint: Option<usize>,
    /// How many steps of its ladder the last enemy fitted has.
    #[serde(skip)]
    pub fit_steps: usize,
    /// In place of the faction's own scale (run.ron, `scale`): for the tools that tune it.
    #[serde(skip)]
    pub fit_scale: Option<f32>,
}

impl Run {
    /// A run with everything open, at no Heat (the tools, the tests).
    pub fn new(class: Class, leader: usize, seed: u64) -> Run {
        Self::start(class, leader, seed, 0, vec![])
    }

    /// A run at a level of Heat, with these keys still shut for the player (CONCEPT.md, «Жар», «Открытия»).
    pub fn start(class: Class, leader: usize, seed: u64, heat: u8, locked: Vec<String>) -> Run {
        let army = data::army(class.leaders()[leader]);
        let mut run = Run {
            class,
            leader,
            seed,
            rng: Rng::new(seed),
            fight: 0,
            money: match class {
                Class::Foundry => 20,
                Class::Swarm => 10,
            },
            army: vec![],
            next_id: 0,
            leader_id: 0,
            mutations: vec![],
            extra: 0,
            growth: vec![],
            way: String::new(),
            forge_awake: false,
            raised: 0,
            memory: vec![],
            diet: vec![],
            artifacts: vec![],
            wake: vec![],
            met: vec![],
            heat: heat.min(HEAT.len() as u8),
            curses: vec![],
            dear: 15,
            flags: vec![],
            seen: vec![],
            locked,
            lead_bonus: 0,
            fed: false,
            acts: vec![],
            path: vec![],
            stopped: false,
            stats: Stats::default(),
            over: None,
            fit_weather: Weather::Clear,
            fit_affix: Affix::None,
            fit_affix2: Affix::None,
            live_fit: false,
            fit_hint: None,
            fit_steps: 0,
            fit_scale: None,
        };
        // the leader: the one with the trait, else the biggest (the Father of the Colossus has no trait yet)
        let lead = army
            .iter()
            .position(|t| t.has(Trait::Leader))
            .or_else(|| (0..army.len()).max_by_key(|&i| army[i].size))
            .unwrap_or(0);
        for (i, t) in army.into_iter().enumerate() {
            if i == lead {
                run.leader_id = run.next_id;
            }
            run.add(t);
        }
        // the factions in an order of the run's own
        let mut acts: Vec<String> = data::rules().factions.iter().map(|f| f.key.clone()).collect();
        for k in (1..acts.len()).rev() {
            let j = run.roll(k + 1);
            acts.swap(k, j);
        }
        run.acts = acts;
        run.fork();
        run
    }

    /// The faction of the world the next battle is against: an act of five battles each, in the run's order.
    pub fn faction(&self) -> &'static data::Faction {
        let all = &data::rules().factions;
        let act = ((self.next_fight().max(1) - 1) / 5) as usize;
        self.acts.get(act.min(self.acts.len().saturating_sub(1))).and_then(|k| data::faction(k)).unwrap_or(&all[act % all.len()])
    }

    /// The burdens on the run: its Heat's, then its curses.
    pub fn burdens(&self) -> Vec<Burden> {
        HEAT.iter().copied().take(self.heat as usize).chain(self.curses.iter().copied()).collect()
    }

    /// Whether a burden is on the run.
    pub fn burdened(&self, b: Burden) -> bool {
        HEAT.iter().take(self.heat as usize).any(|&x| x == b) || self.curses.contains(&b)
    }

    /// Whether a key (a module, a mutation, an artifact, an event) is still shut for the player.
    pub fn is_locked(&self, key: &str) -> bool {
        self.locked.iter().any(|k| k == key)
    }

    /// A price as the burdens make it (the trader dear: half again; the defense's trader: `dear` tenths), to the
    /// nearest (half again: up)
    pub fn price(&self, p: i32) -> i32 {
        if self.burdened(Burden::Dear) {
            (p * self.dear as i32 + 5) / 10
        } else {
            p
        }
    }

    pub(crate) fn add(&mut self, t: Template) {
        self.army.push(Member { id: self.next_id, t, broken: false, mods: vec![], levels: vec![], core: String::new() });
        self.next_id += 1;
    }

    pub(crate) fn roll(&mut self, n: usize) -> usize {
        (self.rng.next_u64() % n.max(1) as u64) as usize
    }

    /// The battle number the next battle has (1-based).
    pub fn next_fight(&self) -> u32 {
        self.fight + 1
    }

    pub fn boss_next(&self) -> bool {
        self.next_fight().is_multiple_of(BOSS_EVERY)
    }

    /// Who goes into battle: the army without the broken, the leader first, then the rest in their order as long as
    /// the deployment zone holds them (the others wait in reserve), the artifacts on them; and for each, its
    /// member's index.
    pub fn fighters(&self) -> (Vec<Template>, Vec<usize>) {
        let mut out = vec![];
        let mut idx = vec![];
        let mut used = 0;
        let order = (0..self.army.len()).filter(|&i| self.is_leader(&self.army[i])).chain((0..self.army.len()).filter(|&i| !self.is_leader(&self.army[i])));
        for i in order {
            let m = &self.army[i];
            if m.broken {
                continue;
            }
            let c = room_cost(&m.t);
            if used + c > ROOM {
                continue;
            }
            used += c;
            out.push(self.body(m));
            idx.push(i);
        }
        (out, idx)
    }

    /// A member as it goes into battle: its modules, its breed's mutations, the artifacts on it.
    pub fn body(&self, m: &Member) -> Template {
        let mut t = m.t.clone();
        for g in self.growth.iter().filter_map(|k| data::growth_by_key(k)) {
            if self.is_leader(m) {
                g.leader.apply(&mut t);
            } else {
                g.army.apply(&mut t);
            }
        }
        let finds = data::finds();
        for (j, key) in m.mods.iter().enumerate() {
            if let Some(f) = finds.modules.iter().find(|f| &f.key == key) {
                let had = t.abilities.len();
                f.give.apply(&mut t);
                t.mods.push((key.clone(), m.level(j)));
                // a level above I: what the module gave a round sooner and a die bigger — or, with nothing of that
                // to raise, a harder blow
                for _ in 1..m.level(j) {
                    if t.abilities[had..].iter().any(|a| a.levels()) {
                        for a in &mut t.abilities[had..] {
                            *a = a.level_up();
                        }
                    } else {
                        t.bonus += 1;
                    }
                }
            }
        }
        // its core: any but the cast one gives its element and costs a quarter of the health (drawn as a layer, the
        // window in its breast)
        if let Some(f) = finds.modules.iter().find(|f| f.core && f.key == m.core && f.key != data::CAST_CORE) {
            f.give.apply(&mut t);
            t.hp -= t.hp / 4;
            t.mods.push((f.key.clone(), 1));
        }
        // the swarm's mutations onto every body of it (not the leader); in the picture they reshape it: the first its
        // body, every next one its organ on it (drawn as a layer, like a golem's module). The leader takes its own
        // (`personal`) the same way; on him each is a layer over his own sprite (the Devourer's jaws)
        if self.class == Class::Swarm {
            let lead = self.is_leader(m);
            let taken: Vec<(&'static data::MutationFind, u8)> =
                self.mutations.iter().filter_map(|(key, lv)| data::mutation(key).filter(|mu| mu.personal == lead).map(|mu| (mu, *lv))).collect();
            for (mu, lv) in &taken {
                mu.apply(&mut t, *lv);
            }
            dress(&mut t, taken.iter().map(|(mu, _)| *mu));
        }
        let lead = self.is_leader(m);
        for &a in &self.artifacts {
            a.apply(&mut t, lead, self.awake(a));
        }
        // the hidden pairs whose two halves the army carries: their third effect on every body
        for p in self.pairs() {
            t.traits.push(Trait::Bond { p });
        }
        if self.is_leader(m) {
            // the sets: three finds of one element in the army — the leader brings what they make of the side
            for e in Element::ALL {
                if self.set_count(e) >= SET_NEED {
                    t.traits.push(Trait::Set { e });
                }
            }
            // Память роя: the Hive Mind brings what the swarm remembers
            for &k in &self.memory {
                t.traits.push(Trait::Knows { k });
            }
            // Ты — то, что ты ешь: what the Devourer has eaten enough of is in him now
            for (k, &n) in self.diet.iter().enumerate() {
                if n >= DIET_STEP {
                    diet_gift(k, &mut t);
                }
            }
            // Пандемия: the Plague's world is sick — the more battles won, the more of the enemy come infected
            if t.has(Trait::Contagion) && self.stats.won >= PANDEMIC_EVERY {
                t.abilities.push(Ability::Pandemic { n: self.stats.won / PANDEMIC_EVERY });
            }
        }
        // the Devourer is hungry at the start of a run, till its swarm has killed enough (or an event fed it)
        let fed = data::rules().devourer_fed;
        if self.is_leader(m) && t.has(Trait::Grows) && self.stats.kills < fed && !self.fed {
            t.traits.push(Trait::Hungry { left: fed - self.stats.kills });
        }
        // a curse: every body a tenth less health
        if self.burdened(Burden::Frail) {
            t.hp = (t.hp - t.hp / 10).max(1);
        }
        t
    }

    /// How many modules a golem takes (its cells): the Father of the Colossus four, a big frame three, the rest two.
    pub fn cells(&self, m: &Member) -> usize {
        let own = self.is_leader(m);
        let more: usize = self.growth.iter().filter_map(|k| data::growth_by_key(k)).map(|g| g.cells + if own { g.own_cells } else { 0 }).sum();
        more + match data::unit_key(&m.t.name) {
            Some("otets_kolossa") => 4,
            _ if m.t.size >= 5 => 3,
            _ => 2,
        }
    }

    // ---------------------------------------------------------------- leadership and the swarm's limit

    /// Bosses beaten so far.
    fn bosses_won(&self) -> u32 {
        self.fight / BOSS_EVERY
    }

    /// The Foundry's leadership: how much the army may hold — the leader's own at the start, more with every battle
    /// won and every boss (the Father of the Colossus's stays as it is).
    pub fn lead_cap(&self) -> u32 {
        let r = data::rules();
        let key = self.leader_key();
        // (the Father's foundry awake: it leads as the others' does)
        let start = if self.forge_awake { r.lead_start.values().copied().max().unwrap_or(10) } else { r.lead_start.get(key).copied().unwrap_or(10) };
        let lean = if self.burdened(Burden::Lean) { 2 } else { 0 };
        let cap = if r.lead_fixed.iter().any(|k| k == key) { start } else { start + r.lead_fight * self.fight + r.lead_boss * self.bosses_won() };
        // Сырой прототип (the Inventor's way): one less
        let proto = i32::from(self.way == "w_proto");
        (cap as i32 + self.lead_bonus - lean - proto).max(0) as u32
    }

    /// What a body costs in leadership: a golem by its kind, a smaller frame one less; leaders and summons nothing.
    pub fn lead_cost(t: &Template) -> u32 {
        let Some(key) = data::unit_key(&t.name) else { return 0 };
        let Some(&c) = data::rules().lead_cost.get(key) else { return 0 };
        c.saturating_sub(data::unit(key).size.saturating_sub(t.size))
    }

    /// The leadership the army holds now (the broken too: they are still the army's).
    pub fn lead_used(&self) -> u32 {
        self.army.iter().filter(|m| !self.is_leader(m)).map(|m| Self::lead_cost(&m.t)).sum()
    }

    /// The swarm's limit in points: the leader's own at the start, more with every battle won and every boss.
    pub fn limit(&self) -> u32 {
        let r = data::rules();
        let start = r.limit_start.get(self.leader_key()).copied().unwrap_or(100);
        let lean = if self.burdened(Burden::Lean) { 10 } else { 0 };
        let limit = (start + r.limit_fight * self.fight + r.limit_boss * self.bosses_won() + self.extra).saturating_sub(lean);
        // Чужими руками (the Hive Mind's way): a quarter less
        if self.way == "w_hands" {
            limit * 3 / 4
        } else {
            limit
        }
    }

    /// What a body of the swarm costs of its limit: a body 1 (bigger ones — enemies and the balance tools' — 3, 6).
    pub fn points(t: &Template) -> u32 {
        crate::battle::body_points(t)
    }

    /// The points the swarm holds now (its leader is free).
    pub fn points_used(&self) -> u32 {
        self.army.iter().filter(|m| !self.is_leader(m)).map(|m| Self::points(&m.t)).sum()
    }

    /// Whether these bodies can join: the Foundry's leadership must hold them; the swarm takes everything (and eats
    /// the extra — `trim`).
    pub fn can_recruit(&self, units: &[Template]) -> bool {
        match self.class {
            Class::Foundry => self.lead_used() + units.iter().map(Self::lead_cost).sum::<u32>() <= self.lead_cap(),
            Class::Swarm => true,
        }
    }

    /// The swarm over its limit eats the extra: workers before soldiers, the commonest kind first, the youngest of it
    /// first (CONCEPT.md, «Выводок», the selection), every `eaten_per_biomass` points a unit of biomass. How many
    /// were eaten.
    pub fn trim(&mut self) -> usize {
        if self.class != Class::Swarm {
            return 0;
        }
        let limit = self.limit();
        let mut used = self.points_used();
        let mut eaten = 0;
        let mut pts = 0;
        while used > limit {
            // the kind to eat from: the cheapest, then the commonest
            let mut count: std::collections::BTreeMap<(u32, &str), usize> = Default::default();
            for m in self.army.iter().filter(|m| !self.is_leader(m)) {
                *count.entry((Self::points(&m.t), &*m.t.name)).or_default() += 1;
            }
            let Some(((_, name), _)) = count.iter().min_by_key(|((p, _), n)| (*p, std::cmp::Reverse(**n))) else { break };
            let name = name.to_string();
            let Some(i) = (0..self.army.len()).rev().find(|&i| !self.is_leader(&self.army[i]) && *self.army[i].t.name == *name) else { break };
            let p = Self::points(&self.army[i].t);
            self.army.remove(i);
            used -= p;
            pts += p;
            eaten += 1;
        }
        self.earn((pts / data::rules().eaten_per_biomass.max(1)) as i32);
        eaten
    }

    /// The level the swarm has a mutation at (0 — not taken).
    pub fn mutation_level(&self, key: &str) -> u8 {
        self.mutations.iter().find(|(k, _)| k == key).map(|(_, lv)| *lv).unwrap_or(0)
    }

    /// The mutations the swarm can take now: its leader's pool, below their highest level; a graft once the swarm
    /// has the mutation it grows on, and that one has no graft yet.
    pub fn mutations_open(&self) -> Vec<&'static data::MutationFind> {
        data::pool(self.leader_key()).filter(|m| self.mutation_level(&m.key) < m.max() && !self.is_locked(&m.key) && self.graft_fits(m)).collect()
    }

    /// Whether a graft can grow now (a mutation that is not a graft always can): its mutation taken, no other graft on
    /// it.
    fn graft_fits(&self, m: &data::MutationFind) -> bool {
        let Some(base) = &m.on else { return true };
        self.mutation_level(base) > 0 && !self.mutations.iter().any(|(k, _)| k != &m.key && data::mutation(k).is_some_and(|g| g.on.as_ref() == Some(base)))
    }

    /// The graft growing on a mutation of the swarm, if any.
    pub fn graft_on(&self, key: &str) -> Option<&'static data::MutationFind> {
        self.mutations.iter().filter_map(|(k, _)| data::mutation(k)).find(|g| g.on.as_deref() == Some(key))
    }

    /// A mutation taken: the next level of it.
    pub fn mutate(&mut self, key: &str) -> bool {
        let Some(m) = data::mutation(key) else { return false };
        let lv = self.mutation_level(key);
        if self.class != Class::Swarm || m.leader != self.leader_key() || lv >= m.max() || !self.graft_fits(m) {
            return false;
        }
        match self.mutations.iter_mut().find(|(k, _)| k == key) {
            Some(x) => x.1 += 1,
            None => self.mutations.push((key.to_string(), 1)),
        }
        true
    }

    /// The leader's key in units.ron.
    pub fn leader_key(&self) -> &'static str {
        self.army.iter().find(|m| self.is_leader(m)).and_then(|m| data::unit_key(&m.t.name)).unwrap_or("")
    }

    /// Two ways for the leader to grow: the next step of each of its two paths (one when one path is walked to its end).
    pub fn growth_offer(&mut self) -> Vec<String> {
        // the next step of each of the leader's two paths: the first not taken (a path walked to its summit offers
        // nothing more)
        let list = data::growth(self.leader_key());
        (1..=2u8)
            .filter_map(|p| list.iter().filter(|g| g.path == p && !self.growth.contains(&g.key)).min_by_key(|g| g.step).map(|g| g.key.clone()))
            .collect()
    }

    /// The leader grows: for good, and the bodies it brings join the army.
    pub fn grow(&mut self, key: &str) {
        let Some(g) = data::growth_by_key(key) else { return };
        if self.growth.iter().any(|k| k == key) {
            return;
        }
        self.growth.push(key.to_string());
        for u in &g.units {
            self.add(data::unit(u));
        }
    }

    /// A member's core: its finds.ron key (the cast one if none other was put in).
    pub fn core_of<'a>(&self, m: &'a Member) -> &'a str {
        if m.core.is_empty() {
            data::CAST_CORE
        } else {
            &m.core
        }
    }

    /// Whether a module can go on a member: the module made for its frame (or for any), a cell free, not on it yet.
    /// A core: on any golem with another core.
    pub fn fits(&self, i: usize, key: &str) -> bool {
        let m = &self.army[i];
        let Some(f) = data::finds().modules.iter().find(|f| f.key == key) else { return false };
        if f.core {
            return m.t.golem && self.core_of(m) != key && f.leader.as_ref().is_none_or(|l| l == self.leader_key());
        }
        let frame = data::unit_key(&m.t.name).unwrap_or("");
        (f.frames.is_empty() || f.frames.iter().any(|x| x == frame))
            && f.leader.as_ref().is_none_or(|l| l == self.leader_key())
            && m.mods.len() < self.cells(m)
            && !m.mods.iter().any(|x| x == key)
            && !m.t.mods.iter().any(|(x, _)| x == key)
            && (m.t.golem || !f.frames.is_empty())
            // one building to a golem: a second construction module would never unfold
            && !(f.give.traits.iter().any(|t| matches!(t, Trait::Build { .. })) && self.body(m).build().is_some())
    }

    /// Where a find can go: the golems a module fits; a mutation the whole swarm (`SWARM`, one target — nothing to
    /// pick) while it has a level to go; none for bodies (they join).
    /// Whether a module can be raised a level on a member: it is on it, below III (taking it again is the upgrade).
    pub fn raises(&self, i: usize, key: &str) -> bool {
        let m = &self.army[i];
        m.mods.iter().position(|x| x == key).is_some_and(|j| m.level(j) < MAX_LEVEL)
    }

    /// Whether a member has a module below III (the whetting can raise it).
    pub fn whets(&self, i: usize) -> bool {
        self.army.get(i).is_some_and(|m| (0..m.mods.len()).any(|j| m.level(j) < MAX_LEVEL))
    }

    /// A member's lowest module a level up (the first of the lowest).
    pub fn whet(&mut self, i: usize) -> bool {
        if !self.whets(i) {
            return false;
        }
        let m = &mut self.army[i];
        let Some(j) = (0..m.mods.len()).filter(|&j| m.level(j) < MAX_LEVEL).min_by_key(|&j| m.level(j)) else { return false };
        let lv = m.level(j) + 1;
        m.set_level(j, lv);
        self.raised += 1;
        true
    }

    pub fn targets(&self, o: &Offer) -> Vec<Target> {
        match &o.find {
            Find::Units => vec![],
            Find::Module(k) => (0..self.army.len()).filter(|&i| self.fits(i, k) || self.raises(i, k)).map(Target::Member).collect(),
            Find::Mutation(k) if self.mutations_open().iter().any(|m| &m.key == k) => vec![Target::Form(SWARM.to_string())],
            Find::Mutation(_) => vec![],
            Find::Raise => (0..self.army.len()).filter(|&i| self.whets(i)).map(Target::Member).collect(),
        }
    }

    /// A find taken: bodies join; a module goes into a golem's cell; a mutation onto the whole swarm (a level up).
    /// False if it can't go where it was asked.
    pub fn take_find(&mut self, o: &Offer, to: Option<&Target>) -> bool {
        match (&o.find, to) {
            (Find::Units, _) => {
                if !self.can_recruit(&o.units) {
                    return false;
                }
                self.recruit(o);
                true
            }
            (Find::Module(k), Some(Target::Member(i))) if *i < self.army.len() && self.raises(*i, k) => {
                let m = &mut self.army[*i];
                let j = m.mods.iter().position(|x| x == k).unwrap();
                let lv = m.level(j) + 1;
                m.set_level(j, lv);
                self.raised += 1;
                true
            }
            (Find::Module(k), Some(Target::Member(i))) if *i < self.army.len() && self.fits(*i, k) => {
                self.put_find(*i, k, 1);
                true
            }
            (Find::Mutation(k), Some(to @ Target::Form(_))) if self.targets(o).contains(to) => self.mutate(k),
            (Find::Raise, Some(Target::Member(i))) => self.whet(*i),
            _ => false,
        }
    }

    /// A module put on member `i` at level `lv` (it fits — `fits`): into a cell; a core, in the old one's place (which
    /// is lost).
    pub fn put_find(&mut self, i: usize, key: &str, lv: u8) {
        if data::finds().modules.iter().any(|f| f.key == key && f.core) {
            self.army[i].core = if key == data::CAST_CORE { String::new() } else { key.to_string() };
        } else {
            self.army[i].put(key.to_string(), lv);
        }
    }

    /// The workshop at the camp: two golems' cores swapped (free).
    pub fn swap_cores(&mut self, a: usize, b: usize) -> bool {
        if a == b || a >= self.army.len() || b >= self.army.len() || !self.army[a].t.golem || !self.army[b].t.golem || self.army[a].core == self.army[b].core {
            return false;
        }
        let ca = std::mem::take(&mut self.army[a].core);
        self.army[a].core = std::mem::replace(&mut self.army[b].core, ca);
        true
    }

    /// The workshop at the camp: a module moved from one golem to another (free) — where it fits, a cell free.
    pub fn move_module(&mut self, from: usize, j: usize, to: usize) -> bool {
        if from == to || from >= self.army.len() || to >= self.army.len() || j >= self.army[from].mods.len() {
            return false;
        }
        let key = self.army[from].mods[j].clone();
        if !self.fits(to, &key) {
            return false;
        }
        let (key, lv) = self.army[from].take_off(j);
        self.army[to].put(key, lv);
        true
    }

    /// Whether a module can be melted into another: both there, not the same, the other below III, on golems of one
    /// frame, the metal there.
    pub fn can_melt(&self, from: usize, j: usize, to: usize, k: usize) -> bool {
        let (Some(a), Some(b)) = (self.army.get(from), self.army.get(to)) else { return false };
        j < a.mods.len() && k < b.mods.len() && !(from == to && j == k) && b.level(k) < MAX_LEVEL && a.t.name == b.t.name && self.money >= MELT
    }

    /// The workshop's crucible: a module melted down, its metal another module's next level (for `MELT` metal).
    pub fn melt(&mut self, from: usize, j: usize, to: usize, k: usize) -> bool {
        if !self.can_melt(from, j, to, k) {
            return false;
        }
        self.money -= MELT;
        let lv = self.army[to].level(k) + 1;
        self.army[to].set_level(k, lv);
        self.raised += 1;
        self.army[from].take_off(j);
        true
    }

    pub fn is_leader(&self, m: &Member) -> bool {
        m.id == self.leader_id
    }

    pub fn broken(&self) -> usize {
        self.army.iter().filter(|m| m.broken).count()
    }

    /// Whether `a` wins at least half of up to `tries` battles against `b` (each on a seed of the run's own). The
    /// battles go eight at a time on every core, and stop as soon as one side is clearly ahead — a big army measured
    /// against a small one is not played forty times; the same seeds, the same answer.
    fn holds(&mut self, a: &[Template], b: &[Template], tries: u32) -> bool {
        use rayon::prelude::*;
        let base = self.rng.next_u64();
        let (mut won, mut played) = (0u32, 0u32);
        while played < tries {
            let n = (tries - played).min(8);
            won += (played..played + n)
                .into_par_iter()
                .map(|k| {
                    let mut bt = Battle::new(base.wrapping_add(k as u64 * 7919)).with_weather(self.fit_weather);
                    bt.add_armies(a, b);
                    u32::from(bt.run().winner == Some(0))
                })
                .sum::<u32>();
            played += n;
            let lost = played - won;
            if won.abs_diff(lost) > 6 {
                break;
            }
        }
        won * 2 >= played
    }

    /// How strong the enemy of a battle is, in the class's reference army (golems / swarm points): the difficulty
    /// curve of the player's class
    /// (curve.ron) by the battle's number, with a dangerous road, an elite or a boss on top. The same in every run —
    /// the player's army has no say.
    pub fn budget(class: Class, fight: u32, kind: Kind, danger: u8) -> f32 {
        let c = data::curve();
        let row = match class {
            Class::Foundry => &c.foundry,
            Class::Swarm => &c.swarm,
        };
        let base = row[(fight.max(1) as usize - 1).min(row.len() - 1)];
        base * match (kind, danger) {
            (Kind::Boss, _) => c.boss,
            (Kind::Elite | Kind::Ambush, _) => c.elite,
            (_, 2) => c.danger,
            _ => 1.0,
        }
    }

    /// The enemy for a battle of `kind`: a base (a leader's army for a boss) and a ladder of additions; the longest
    /// prefix that the class's reference army of the curve's size still beats half the time — as strong as the
    /// curve says, whatever the player brings.
    fn enemy(&mut self, kind: Kind, danger: u8, weather: Weather, affix: Affix) -> (Vec<Template>, String) {
        let mut b = Self::budget(self.class, self.next_fight(), kind, danger);
        // Heat: every enemy a tenth stronger, the bosses a fifth more
        if self.burdened(Burden::Horde) {
            b *= 1.1;
        }
        if kind == Kind::Boss && self.burdened(Burden::Tyrant) {
            b *= 1.2;
        }
        self.fit_weather = weather;
        self.fit_affix = affix;
        let out = self.enemy_of(kind, b);
        self.fit_weather = Weather::Clear;
        self.fit_affix = Affix::None;
        out
    }

    /// The sky over a battle road: from the second battle on, one road in three has weather — a thunderstorm, an
    /// earthquake or the night.
    fn weather(&mut self) -> Weather {
        // Heat: storms from the first battle, on half the roads
        let storms = self.burdened(Burden::Storms);
        if (!storms && self.next_fight() < 2) || self.roll(if storms { 2 } else { 3 }) != 0 {
            return Weather::Clear;
        }
        [Weather::Storm, Weather::Quake, Weather::Night][self.roll(3)]
    }

    /// A class's own reference army of `budget` — the curve's measure, the army a run's enemy is held against: the
    /// Foundry's, Forges (the golem in the middle of the class, no modules), a fraction of one as a Forge with that
    /// share of its health; the swarm's, `budget` points of ants, a soldier in every seven bodies.
    pub fn reference(class: Class, budget: f32) -> Vec<Template> {
        match class {
            Class::Foundry => {
                // a Forge — the golem in the middle of the class — and a part of one: its health that share
                let whole = budget.max(0.0).floor() as usize;
                let mut out: Vec<Template> = (0..whole).map(|_| data::unit("gorn")).collect();
                let part = budget - whole as f32;
                if part > 0.05 || out.is_empty() {
                    let mut g = data::unit("gorn");
                    g.hp = ((g.hp as f32 * part.max(0.1)).round() as i32).max(5);
                    out.push(g);
                }
                out
            }
            Class::Swarm => {
                let want = budget.round().max(1.0) as u32;
                let (mut out, mut pts) = (vec![], 0);
                while pts < want {
                    let soldier = out.len() % 7 == 6;
                    let t = data::swarm(if soldier { Caste::Soldier } else { Caste::Worker }, Form::Ant);
                    pts += Self::points(&t);
                    out.push(t);
                }
                out
            }
        }
    }

    /// An enemy of `kind` as strong as `budget` of the class's reference army (the balance tools ask for one of
    /// any strength). How many of its faction's fighters that is comes from fit.ron (`data::fit_steps`, written by the
    /// `fit` tool by battles — a mass battle of a thousand bodies is too slow to fit at every fork); without a line
    /// there, or with `live_fit`, it is fitted by battles here and now.
    pub fn enemy_of(&mut self, kind: Kind, budget: f32) -> (Vec<Template>, String) {
        let reference = Self::reference(self.class, budget);
        // the world's enemy (CONCEPT.md, «Враги»): the act's faction. A boss: its boss, then his escort a step at a
        // time, then more of his faction — fitted like any enemy
        let faction = self.faction();
        let mut ladder: Vec<Vec<Template>> = vec![];
        let (base, key): (Vec<Template>, String) = if kind == Kind::Boss {
            let mut boss = data::unit(&faction.boss);
            boss.traits.push(Trait::Boss);
            for k in &faction.escort {
                ladder.push(vec![data::unit(k)]);
            }
            (vec![boss], faction.boss.clone())
        } else {
            (vec![], faction.key.clone())
        };
        let table = if self.live_fit { None } else { data::fit_steps(self.class, &faction.key, kind == Kind::Boss, budget) };
        // the ladder's first step is the weakest enemy there can be: if the reference cannot beat it (a shieldman against
        // ants that cannot get through its plate), a few other ladders are tried, the first one it can is kept
        let lead_steps = ladder.len();
        let mut tail = self.ladder(kind, LADDER, &[], &Default::default());
        for _ in 0..4 {
            if lead_steps > 0 || !base.is_empty() || table.is_some() {
                break;
            }
            if self.holds(&reference, &tail[0], FIT_TRIES) {
                break;
            }
            tail = self.ladder(kind, LADDER, &[], &Default::default());
        }
        ladder.extend(tail);
        // no more than the deployment zone holds — those that find no room would not fight, and the fitting would
        // count them
        let mut used: i32 = base.iter().map(room_cost).sum();
        let mut keep = 0;
        for step in &ladder {
            let c: i32 = step.iter().map(room_cost).sum();
            if used + c > ROOM {
                break;
            }
            used += c;
            keep += 1;
        }
        ladder.truncate(keep.max(1));
        let (affix, affix2) = (self.fit_affix, self.fit_affix2);
        let with = |n: usize| -> Vec<Template> {
            let mut a = base.clone();
            for step in &ladder[..n] {
                a.extend(step.iter().cloned());
            }
            for t in &mut a {
                affix.apply(t);
                affix2.apply(t);
            }
            a
        };
        let (mut lo, mut hi) = (if base.is_empty() { 1 } else { 0 }, ladder.len());
        // the table's size, as the faction's scale puts it for the class; an elite's affix makes each of them stronger,
        // so a tenth fewer of them for each
        if let Some(steps) = table {
            let cname = if self.class == Class::Foundry { "foundry" } else { "swarm" };
            let scale = self.fit_scale.unwrap_or_else(|| faction.scale.get(cname).copied().unwrap_or(1.0));
            let faced = [affix, affix2].iter().filter(|&&x| x != Affix::None).count() as f32;
            let steps = steps * scale * (1.0 - 0.1 * faced);
            let n = (steps.round() as usize).clamp(lo, hi);
            self.fit_steps = n;
            return (with(n), key);
        }
        // the smallest army is one step (a boss: its leader alone); the longest prefix the reference still beats
        // half the time — from the hint, if there is one, else from the smallest; first by doubling (a small one is
        // never measured against hundreds), then by halving
        let mut step = 1;
        if let Some(h) = self.fit_hint.map(|h| h.clamp(lo, hi)) {
            if h > lo && self.holds(&reference, &with(h), FIT_TRIES) {
                lo = h;
            } else if h > lo {
                hi = h - 1;
            }
            step = (h / 8).max(1);
        }
        while lo < hi {
            let n = (lo + step).min(hi);
            if self.holds(&reference, &with(n), FIT_TRIES) {
                lo = n;
                step *= 2;
            } else {
                hi = n - 1;
                break;
            }
        }
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if self.holds(&reference, &with(mid), FIT_TRIES) {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        self.fit_steps = lo;
        (with(lo), key)
    }

    /// A wave of the defense (docs/DEFENSE.md): the act's faction as strong as `budget`, sized by `fit.ron` as a
    /// battle's enemy is (a boss: his escort first) — but not cut to its zone: the defense brings on later what finds
    /// no room. Its affixes, if any, on all of it.
    pub fn wave_army(&mut self, kind: Kind, budget: f32) -> Vec<Template> {
        self.wave_army_with(kind, budget, &[], &Default::default())
    }

    /// The same, `more` fighters joining the faction's own on the ladder (the defense's later circles): each drawn by
    /// its weight, taking its steps.
    pub fn wave_army_with(
        &mut self,
        kind: Kind,
        budget: f32,
        more: &[(Template, u32, u32)],
        bias: &std::collections::BTreeMap<String, u32>,
    ) -> Vec<Template> {
        let faction = self.faction();
        let boss = kind == Kind::Boss;
        let mut army = vec![];
        let mut ladder: Vec<Vec<Template>> = vec![];
        if boss {
            let mut b = data::unit(&faction.boss);
            b.traits.push(Trait::Boss);
            army.push(b);
            ladder.extend(faction.escort.iter().map(|k| vec![data::unit(k)]));
        }
        let cname = if self.class == Class::Foundry { "foundry" } else { "swarm" };
        let scale = faction.scale.get(cname).copied().unwrap_or(1.0);
        let steps = data::fit_steps(self.class, &faction.key, boss, budget).unwrap_or(1.0) * scale;
        let n = (steps.round() as usize).max(usize::from(!boss));
        if ladder.len() < n {
            let rungs = self.ladder(kind, n - ladder.len(), more, bias);
            ladder.extend(rungs);
        }
        ladder.truncate(n);
        army.extend(ladder.into_iter().flatten());
        let (a, b) = (self.fit_affix, self.fit_affix2);
        for t in &mut army {
            a.apply(t);
            b.apply(t);
        }
        army
    }

    /// Additions to an enemy army, one step each: fighters of the act's faction drawn by their weights — the small ones
    /// (size 2 or less) three to a step, the men two, the big ones alone; one of `more` (drawn by its weight too) alone,
    /// taking its steps.
    fn ladder(&mut self, _kind: Kind, n: usize, more: &[(Template, u32, u32)], bias: &std::collections::BTreeMap<String, u32>) -> Vec<Vec<Template>> {
        let faction = self.faction();
        let weight = |k: &String, w: u32| w * bias.get(k).copied().unwrap_or(1);
        let own: u32 = faction.units.iter().map(|(k, w)| weight(k, *w)).sum();
        let total = own + more.iter().map(|m| m.1).sum::<u32>();
        let mut out = vec![];
        while out.len() < n {
            let mut r = self.roll(total.max(1) as usize) as u32;
            if r >= own {
                r -= own;
                let m = more.iter().find(|m| if r < m.1 { true } else { r -= m.1; false }).expect("drawn by weight");
                out.push(vec![m.0.clone()]);
                for _ in 1..m.2 {
                    out.push(vec![]);
                }
                continue;
            }
            let key = faction.units.iter().find(|(k, w)| {
                let w = weight(k, *w);
                if r < w {
                    true
                } else {
                    r -= w;
                    false
                }
            });
            let t = data::unit(key.map(|(k, _)| k.as_str()).unwrap_or(&faction.units[0].0));
            let k = match t.size {
                0..=2 => 3,
                3 => 2,
                _ => 1,
            };
            out.push(vec![t; k]);
        }
        out
    }

    /// A golem of the pool, maybe a module of its kind on it.
    fn golem(&mut self, module: bool) -> Template {
        let pool: [(&str, &[&str]); 5] = [
            ("strazh", &[]),
            ("mudrets", &["peregruzka", "grozovaya_katushka", "ognenny_shar"]),
            ("gorn", &[]),
            ("orudie", &["mortira", "golova_katapulta"]),
            ("mekhanik", &["remont"]),
        ];
        let (key, mods) = pool[self.roll(pool.len())];
        let mut t = data::unit(key);
        if !mods.is_empty() && (module || self.roll(2) == 0) {
            t = t.with(data::module(mods[self.roll(mods.len())]));
        }
        if key == "strazh" && module {
            t = t.with(Ability::Intercept);
        }
        t
    }

    /// A golem of the pool the leadership still holds (a few draws), if there is room for one at all.
    fn golem_fitting(&mut self, module: bool) -> Option<Template> {
        let free = self.lead_cap().saturating_sub(self.lead_used());
        (0..12).map(|_| self.golem(module)).find(|g| Self::lead_cost(g) <= free)
    }

    /// The roads of the next fork. Before a boss: the camp or the trader, then the boss alone. Otherwise two battles
    /// (an elite among them from the third battle on) and, if no stop was taken since the last battle, a stop.
    pub fn fork(&mut self) {
        self.path.clear();
        if self.over.is_some() {
            return;
        }
        let fight = self.next_fight();
        if self.boss_next() {
            if !self.stopped && fight > 1 {
                let (a, b) = (self.stop(Kind::Camp), self.stop(Kind::Merchant));
                self.path.push(a);
                self.path.push(b);
            } else {
                let weather = self.weather();
                // Heat: a tyrant boss has an affix of his own
                let affix = if self.burdened(Burden::Tyrant) { Affix::ALL[self.roll(Affix::ALL.len())] } else { Affix::None };
                let (enemy, key) = self.enemy(Kind::Boss, 3, weather, affix);
                self.path.push(Node { kind: Kind::Boss, enemy, enemy_key: key, reward: 25 + fight as i32, event: 0, danger: 3, weather, affix, affix2: Affix::None });
            }
            return;
        }
        // two battles: the usual one and a harder one — an elite (an artifact) from the third battle on, else a
        // dangerous road (more currency, a rarer find)
        let elite = fight >= 3 && self.roll(2) == 0;
        for k in 0..2 {
            let kind = if k == 1 && elite { Kind::Elite } else { Kind::Fight };
            let danger = if k == 1 { 2 } else { 1 };
            let weather = self.weather();
            // an elite has a face: one affix of its own (Heat: two)
            let affix = if kind == Kind::Elite { Affix::ALL[self.roll(Affix::ALL.len())] } else { Affix::None };
            let affix2 = if kind == Kind::Elite && self.burdened(Burden::Twin) { self.other_affix(affix) } else { Affix::None };
            self.fit_affix2 = affix2;
            let (enemy, key) = self.enemy(kind, danger, weather, affix);
            self.fit_affix2 = Affix::None;
            let reward = match (kind, danger) {
                (Kind::Elite, _) => 14,
                (_, 2) => 11,
                _ => 7,
            } + fight as i32 / 2;
            self.path.push(Node { kind, enemy, enemy_key: key, reward, event: 0, danger, weather, affix, affix2 });
        }
        if !self.stopped && fight > 1 {
            let kind = [Kind::Merchant, Kind::Event, Kind::Event, Kind::Camp][self.roll(4)];
            let stop = self.stop(kind);
            self.path.push(stop);
        }
    }

    fn stop(&mut self, kind: Kind) -> Node {
        let mut kind = kind;
        let mut event = 0;
        if kind == Kind::Event {
            // the events that fit now; a chain's next link (its flag set) weighs three
            let fit = self.events_fit();
            let total: usize = fit.iter().map(|&(_, w)| w).sum();
            if total == 0 {
                kind = Kind::Merchant;
            } else {
                let mut r = self.roll(total);
                for (i, w) in fit {
                    if r < w {
                        event = i;
                        break;
                    }
                    r -= w;
                }
            }
        }
        Node { kind, enemy: vec![], enemy_key: String::new(), reward: 0, event, danger: 0, weather: Weather::Clear, affix: Affix::None, affix2: Affix::None }
    }

    /// The events that can come now (index in `data::events`, weight): the class, the leader, the act's faction, a flag
    /// set three battles ago or more, from their battle on; not taken in this run, not shut.
    pub fn events_fit(&self) -> Vec<(usize, usize)> {
        let lead = self.leader_key();
        let faction = self.faction().key.as_str();
        let next = self.next_fight();
        data::events()
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.class.is_none_or(|c| c == self.class)
                    && e.leader.as_deref().is_none_or(|l| l == lead)
                    && e.faction.as_deref().is_none_or(|f| f == faction)
                    && e.needs.as_deref().is_none_or(|n| self.flags.iter().any(|(f, at)| f == n && next >= at + 3))
                    && next >= e.from
                    && !self.seen.contains(&e.key)
                    && !self.is_locked(&e.key)
            })
            .map(|(i, e)| (i, if e.needs.is_some() { 3 } else { 1 }))
            .collect()
    }

    /// An affix other than this one.
    fn other_affix(&mut self, a: Affix) -> Affix {
        let rest: Vec<Affix> = Affix::ALL.into_iter().filter(|&x| x != a).collect();
        rest[self.roll(rest.len())]
    }

    /// A stop taken: the next fork has battles only.
    pub fn left_stop(&mut self) {
        self.stopped = true;
        self.fork();
    }

    pub fn battle_seed(&mut self) -> u64 {
        self.rng.next_u64()
    }

    /// After a battle of `node`: the losses stay, the spoils are given out (to take one by one).
    pub fn after_battle(&mut self, node: &Node, res: &BattleResult) -> Vec<Reward> {
        let (_, idx) = self.fighters();
        let mut gone = vec![];
        let mut fell: Vec<Template> = vec![];
        for &d in &res.dead {
            let Some(&m) = idx.get(d) else { continue };
            if self.is_leader(&self.army[m]) {
                continue; // a leader always comes back
            }
            match self.class {
                Class::Foundry => self.army[m].broken = true,
                Class::Swarm => {
                    fell.push(self.army[m].t.clone());
                    gone.push(m);
                }
            }
            self.stats.lost += 1;
        }
        gone.sort_unstable();
        for m in gone.into_iter().rev() {
            self.army.remove(m);
        }
        self.stats.kills += res.kills;
        // an event's ambush is part of its stop: the next fork is still battles only
        let ambush = node.kind == Kind::Ambush;
        if !ambush {
            self.stopped = false;
        }
        self.learn(res);
        let woke = self.mark(res);
        if !res.won {
            // an ambush lost: the fallen stay fallen, the run goes on
            if ambush {
                return woke.into_iter().map(Reward::Awoke).collect();
            }
            self.over = Some(false);
            self.path.clear();
            return vec![];
        }
        if !ambush {
            self.fight += 1;
        }
        self.stats.won += 1;
        // Heat (a curse): battles pay a quarter less
        let pay = if self.burdened(Burden::Greed) { node.reward * 3 / 4 } else { node.reward };
        let mut rewards = vec![Reward::Money(pay)];
        rewards.extend(woke.into_iter().map(Reward::Awoke));
        match self.class {
            Class::Foundry if self.broken() > 0 => rewards.push(Reward::Repair(self.price(2 * self.broken() as i32))),
            Class::Swarm => {
                // everything hatches (CONCEPT.md, «Рой — масса и мутации»): the fallen again and new bodies past the
                // limit — the swarm overflows it and eats the extra (a body is nothing, the limit and the mutations
                // are everything)
                let mut brood: Vec<Template> = fell.iter().map(|_| data::osob()).collect();
                let mut pts: u32 = self.points_used() + brood.iter().map(Self::points).sum::<u32>();
                let want = self.limit() + data::rules().clutch as u32;
                while pts < want {
                    brood.push(data::osob());
                    pts += 1;
                }
                rewards.push(Reward::Brood(brood));
            }
            _ => {}
        }
        if node.kind == Kind::Boss && self.fight < FIGHTS {
            let g = self.growth_offer();
            if !g.is_empty() {
                rewards.push(Reward::Growth(g));
            }
        }
        // a find: three to choose from (the swarm: three mutations of its pool — none when all are at their highest);
        // Heat (a curse): two
        let n = if self.burdened(Burden::Scarce) { 2 } else { 3 };
        let find = self.find(n, node.kind == Kind::Boss || node.danger >= 2);
        if !find.is_empty() {
            rewards.push(Reward::Find(find));
        }
        if node.kind != Kind::Fight {
            let a = self.new_artifact();
            self.meet(a);
            rewards.push(Reward::Artifact(a));
        }
        if self.fight >= FIGHTS && !ambush {
            self.over = Some(true);
        }
        rewards
    }

    /// How many finds of element `e` the army has: the Foundry's modules on its golems, the swarm's mutations (each
    /// once, whatever its level).
    pub fn set_count(&self, e: Element) -> usize {
        let f = data::finds();
        match self.class {
            Class::Foundry => self
                .army
                .iter()
                .flat_map(|m| m.mods.iter())
                .filter(|k| f.modules.iter().any(|x| &x.key == *k && x.tag == Some(e)))
                .count(),
            Class::Swarm => self.mutations.iter().filter(|(k, _)| f.mutations.iter().any(|x| x.key == *k && x.tag == Some(e))).count(),
        }
    }

    /// What the artifacts did in a battle, toward their awakening; those that woke now.
    fn mark(&mut self, res: &BattleResult) -> Vec<Artifact> {
        self.wake.resize(Artifact::ALL.len(), 0);
        let mut woke = vec![];
        for a in self.artifacts.clone() {
            let was = self.awake(a);
            self.wake[a.idx()] = self.wake[a.idx()].saturating_add(res.marks.get(a.idx()).copied().unwrap_or(0));
            if !was && self.awake(a) {
                woke.push(a);
            }
        }
        woke
    }

    /// The defense (a wave is a battle): a wave held, the field clear — the run takes from it what it takes from a
    /// battle won: the leader learns (Память роя, Ты — то, что ты ешь), the artifacts wake, the battles won count (the
    /// Plague's pandemic). Its fallen and its kills are counted as they fall. The artifacts that woke.
    pub fn after_wave(&mut self, res: &BattleResult) -> Vec<Artifact> {
        self.learn(res);
        self.stats.won += 1;
        self.mark(res)
    }

    /// What the leader takes from a battle for the rest of the run: the Hive Mind remembers the kind of enemy that
    /// killed the most of the swarm (Память роя), the Devourer keeps count of what it ate (Ты — то, что ты ешь).
    fn learn(&mut self, res: &BattleResult) {
        let lead = self.army.iter().find(|m| self.is_leader(m)).map(|m| m.t.clone());
        let Some(lead) = lead else { return };
        if lead.has(Trait::HiveMind) {
            if let Some(&(k, _)) = res.foe_kills.iter().filter(|(k, _)| !self.memory.contains(k)).max_by_key(|(k, n)| (*n, std::cmp::Reverse(*k))) {
                self.memory.push(k);
                if self.memory.len() > MEMORY {
                    self.memory.remove(0);
                }
            }
        }
        if lead.has(Trait::Grows) {
            self.diet.resize(crate::model::KNOWN.len(), 0);
            for &k in &res.eaten {
                self.diet[k as usize] += 1;
            }
        }
    }

    /// Spoils taken: currency, an artifact (a find is taken with `recruit`).
    /// Whether it can be taken now (a repair needs the metal).
    pub fn can_take(&self, r: &Reward) -> bool {
        match r {
            Reward::Repair(p) => self.money >= *p,
            _ => true,
        }
    }

    pub fn take(&mut self, r: &Reward) {
        match r {
            Reward::Money(n) => self.earn(*n),
            Reward::Repair(p) => {
                if self.money >= *p {
                    self.money -= p;
                    self.army.iter_mut().for_each(|m| m.broken = false);
                }
            }
            Reward::Brood(ts) => {
                for t in ts {
                    self.add(t.clone());
                }
                self.trim();
            }
            Reward::Artifact(a) => self.gain(*a),
            Reward::Find(_) | Reward::Growth(_) | Reward::Awoke(_) => {}
        }
    }

    fn earn(&mut self, n: i32) {
        self.money = (self.money + n).max(0);
        if n > 0 {
            self.stats.earned += n;
        }
    }

    /// The find passed over: a little currency instead (the Foundry melts it down, the swarm eats it).
    pub fn pass_find(&mut self) -> i32 {
        self.earn(3);
        3
    }

    pub fn recruit(&mut self, o: &Offer) {
        for t in &o.units {
            self.add(t.clone());
        }
        self.trim();
    }

    // ---------------------------------------------------------------- artifacts: awakening and the hidden pairs

    /// How much of its count an artifact must do to wake (run.ron, `wake`), for this run's class.
    pub fn wake_need(&self, a: Artifact) -> u32 {
        let (f, s) = data::rules().wake.get(a.key()).copied().unwrap_or((u32::MAX, u32::MAX));
        match self.class {
            Class::Foundry => f,
            Class::Swarm => s,
        }
    }

    /// What it has done toward its awakening so far.
    pub fn wake_have(&self, a: Artifact) -> u32 {
        self.wake.get(a.idx()).copied().unwrap_or(0)
    }

    /// Whether the army carries it awoken.
    pub fn awake(&self, a: Artifact) -> bool {
        self.artifacts.contains(&a) && self.wake_have(a) >= self.wake_need(a)
    }

    /// The hidden pairs whose two halves the army carries.
    pub fn pairs(&self) -> Vec<Pair> {
        Pair::ALL
            .into_iter()
            .filter(|p| {
                let (a, b) = p.parts();
                self.artifacts.contains(&a) && self.artifacts.contains(&b)
            })
            .collect()
    }

    /// Whether the player knows the pair: its halves have met (one carried, the other offered or taken).
    pub fn knows(&self, p: Pair) -> bool {
        self.met.contains(&p)
    }

    /// An artifact offered (the spoils, the trader's stall): with its partner carried, the two have met — their pair
    /// is known from now on.
    pub fn meet(&mut self, a: Artifact) {
        let p = Pair::of(a);
        if self.artifacts.contains(&a.partner()) && !self.met.contains(&p) {
            self.met.push(p);
        }
    }

    /// An artifact into the army.
    fn gain(&mut self, a: Artifact) {
        self.meet(a);
        self.artifacts.push(a);
    }

    /// The artifacts this run's class can be offered: the swarm, without shooters, not the lantern and the spyglass.
    pub fn artifact_pool(&self) -> Vec<Artifact> {
        Artifact::ALL.into_iter().filter(|a| (self.class == Class::Foundry || !a.shooters_only()) && !self.is_locked(a.key())).collect()
    }

    fn new_artifact(&mut self) -> Artifact {
        let pool = self.artifact_pool();
        let free: Vec<Artifact> = pool.iter().copied().filter(|a| !self.artifacts.contains(a)).collect();
        if free.is_empty() {
            return pool[self.roll(pool.len())];
        }
        free[self.roll(free.len())]
    }

    /// `n` finds of the player's class, different from each other: a module or a mutation (as long as the army has
    /// somewhere to put it) for every two of three, bodies for the rest.
    pub fn find(&mut self, n: usize, rare: bool) -> Vec<Offer> {
        let mut out: Vec<Offer> = vec![];
        // the swarm finds only mutations: three of its leader's pool, each a level up of one taken or a new one
        if self.class == Class::Swarm {
            let mut open: Vec<String> = self.mutations_open().iter().map(|m| m.key.clone()).collect();
            while out.len() < n && !open.is_empty() {
                let k = open.remove(self.roll(open.len()));
                let price = 9 + self.roll(5) as i32;
                out.push(Offer { key: k.clone(), units: vec![], price, find: Find::Mutation(k) });
            }
            return out;
        }
        let mut guard = 0;
        while out.len() < n && guard < 60 {
            guard += 1;
            // bodies only if the Foundry's leadership has room for the cheapest golem
            let room = self.class == Class::Swarm || self.lead_cap() >= self.lead_used() + 3;
            let want_part = out.len() % 3 != 2 || !room;
            // a part, if there is a new one to offer; else bodies
            let part = if want_part { self.part().filter(|p| out.iter().all(|x| x.key != p.key)) } else { None };
            let o = part.unwrap_or_else(|| self.offer(rare));
            if out.iter().all(|x| x.key != o.key) {
                out.push(o);
            }
        }
        out
    }

    /// A module (the Foundry) or a mutation (the swarm) the army can take now, if there is one. A rare module comes a
    /// third as often as the others.
    fn part(&mut self) -> Option<Offer> {
        let finds = data::finds();
        match self.class {
            Class::Foundry => {
                let fit: Vec<&str> = finds
                    .modules
                    .iter()
                    .filter(|f| !self.is_locked(&f.key) && (0..self.army.len()).any(|i| self.fits(i, &f.key) || self.raises(i, &f.key)))
                    .flat_map(|f| std::iter::repeat_n(f.key.as_str(), if f.rare { 1 } else { 3 }))
                    .collect();
                if fit.is_empty() {
                    return None;
                }
                let k = fit[self.roll(fit.len())].to_string();
                Some(Offer { key: k.clone(), units: vec![], price: 10 + self.roll(5) as i32, find: Find::Module(k) })
            }
            Class::Swarm => {
                // the leader's own pool, a level up of one taken or a new one
                let fit: Vec<&str> = self.mutations_open().iter().map(|m| m.key.as_str()).collect();
                if fit.is_empty() {
                    return None;
                }
                let k = fit[self.roll(fit.len())].to_string();
                Some(Offer { key: k.clone(), units: vec![], price: 9 + self.roll(5) as i32, find: Find::Mutation(k) })
            }
        }
    }

    fn offer(&mut self, rare: bool) -> Offer {
        match self.class {
            Class::Foundry => {
                let module = rare || self.roll(3) == 0;
                let g = match self.golem_fitting(module) {
                    Some(g) => g,
                    None => self.golem(module),
                };
                let key = data::unit_key(&g.name).unwrap_or("golem").to_string();
                let price = 8 + g.size as i32 + g.abilities.len() as i32 * 2;
                Offer { key, units: vec![g], price, find: Find::Units }
            }
            // the swarm: a clutch of bodies (past the limit they are eaten — biomass back)
            Class::Swarm => {
                let n = 4 + self.roll(3);
                let units: Vec<Template> = (0..n).map(|_| data::osob()).collect();
                Offer { key: "osob".to_string(), units, price: n as i32 * 2, find: Find::Units }
            }
        }
    }

    pub fn shop(&mut self) -> Shop {
        let offers = self.shop_offers();
        let mut artifacts = vec![];
        for _ in 0..2 {
            let a = self.new_artifact();
            if !artifacts.iter().any(|(x, _, _)| *x == a) {
                let r = self.roll(8) as i32;
                let price = self.price(16 + r);
                self.meet(a);
                artifacts.push((a, price, false));
            }
        }
        let service = self.price(match self.class {
            Class::Foundry => 2 * self.broken().max(1) as i32,
            Class::Swarm => 6,
        });
        Shop { offers, artifacts, service, service_used: false, rerolls: 0, raised: false }
    }

    /// The defense's night trader (the lull, «Ночлег торговца»): his cart full — four goods, the rare ones (the
    /// Foundry's rare modules first, golems with modules on; the swarm's mutations), and `arts` artifacts.
    pub fn night_shop(&mut self, arts: usize) -> Shop {
        let mut finds = self.find(4, true);
        if self.class == Class::Foundry {
            let rare: Vec<String> = data::finds()
                .modules
                .iter()
                .filter(|f| f.rare && !self.is_locked(&f.key) && (0..self.army.len()).any(|i| self.fits(i, &f.key)))
                .map(|f| f.key.clone())
                .collect();
            let mut rare: Vec<String> = rare.into_iter().filter(|k| finds.iter().all(|o| &o.key != k)).collect();
            for slot in finds.iter_mut().filter(|o| matches!(o.find, Find::Module(_))).take(2) {
                if rare.is_empty() {
                    break;
                }
                let k = rare.remove(self.roll(rare.len()));
                *slot = Offer { key: k.clone(), units: vec![], price: 14 + self.roll(5) as i32, find: Find::Module(k) };
            }
        }
        let offers: Vec<(Offer, bool)> = finds
            .into_iter()
            .map(|mut o| {
                o.price = self.price(o.price);
                (o, false)
            })
            .collect();
        let mut artifacts = vec![];
        for _ in 0..arts * 3 {
            if artifacts.len() >= arts {
                break;
            }
            let a = self.new_artifact();
            if !artifacts.iter().any(|(x, _, _)| *x == a) {
                let r = self.roll(8) as i32;
                let price = self.price(16 + r);
                self.meet(a);
                artifacts.push((a, price, false));
            }
        }
        let service = self.price(6);
        Shop { offers, artifacts, service, service_used: true, rerolls: 0, raised: false }
    }

    /// The trader's recruits and finds: the Foundry's modules in the last two places; the swarm's trader sells
    /// mutations, and a clutch last.
    fn shop_offers(&mut self) -> Vec<(Offer, bool)> {
        let mut offers: Vec<(Offer, bool)> = vec![];
        for _ in 0..8 {
            if offers.len() >= 4 {
                break;
            }
            let wants = match self.class {
                Class::Foundry => offers.len() >= 2,
                Class::Swarm => offers.len() < 3,
            };
            let part = if wants { self.part().filter(|p| offers.iter().all(|(x, _)| x.key != p.key)) } else { None };
            let mut o = part.unwrap_or_else(|| self.offer(false));
            o.price = self.price(o.price);
            if offers.iter().all(|(x, _)| x.key != o.key) {
                offers.push((o, false));
            }
        }
        offers
    }

    /// What drawing the trader's goods anew costs now: dearer each time.
    pub fn reroll_price(&self, shop: &Shop) -> i32 {
        self.price(3 + 2 * shop.rerolls as i32)
    }

    /// The recruits and the finds drawn anew (the artifacts stay).
    pub fn reroll(&mut self, shop: &mut Shop) -> bool {
        let p = self.reroll_price(shop);
        if self.money < p {
            return false;
        }
        self.money -= p;
        shop.offers = self.shop_offers();
        shop.rerolls += 1;
        true
    }

    /// What the trader pays for one of the army's artifacts.
    pub fn sell_price(&self, a: Artifact) -> i32 {
        if self.awake(a) {
            SELL.1
        } else {
            SELL.0
        }
    }

    /// An artifact of the army sold (what it did toward its awakening stays with it, should it come back).
    pub fn sell_artifact(&mut self, a: Artifact) -> bool {
        let Some(i) = self.artifacts.iter().position(|&x| x == a) else { return false };
        let p = self.sell_price(a);
        self.artifacts.remove(i);
        self.earn(p);
        true
    }

    /// The Foundry's whetting: a golem's lowest module a level up, once a visit.
    pub fn buy_whet(&mut self, shop: &mut Shop, member: usize) -> bool {
        let p = self.price(WHET);
        if self.class != Class::Foundry || shop.raised || self.money < p || !self.whet(member) {
            return false;
        }
        self.money -= p;
        shop.raised = true;
        true
    }

    /// The whetting as a good to place (`Find::Raise`).
    pub fn whet_offer(&self) -> Offer {
        Offer { key: "whet".to_string(), units: vec![], price: self.price(WHET), find: Find::Raise }
    }

    /// The swarm's digesting at the trader: a mutation given back whole, its biomass back (`DIGEST` a level), once a
    /// visit — to rid the swarm of one whose price is too high now.
    pub fn digest(&mut self, shop: &mut Shop, key: &str) -> bool {
        let lv = self.mutation_level(key);
        if self.class != Class::Swarm || shop.raised || lv == 0 {
            return false;
        }
        // a graft goes with the mutation it grew on (its biomass back too)
        let graft = self.graft_on(key).map(|g| g.key.clone());
        let back = lv as i32 + i32::from(graft.is_some());
        self.mutations.retain(|(k, _)| k != key && Some(k) != graft.as_ref());
        self.earn(DIGEST * back);
        shop.raised = true;
        true
    }

    /// A good bought: bodies join; a module or a mutation goes where `to` says (and is not sold if it can't).
    pub fn buy_offer(&mut self, shop: &mut Shop, i: usize, to: Option<&Target>) -> bool {
        let Some((o, sold)) = shop.offers.get(i).cloned() else { return false };
        if sold || self.money < o.price {
            return false;
        }
        if !self.take_find(&o, to) {
            return false;
        }
        self.money -= o.price;
        shop.offers[i].1 = true;
        true
    }

    pub fn buy_artifact(&mut self, shop: &mut Shop, i: usize) -> bool {
        let Some(&(a, price, sold)) = shop.artifacts.get(i) else { return false };
        if sold || self.money < price {
            return false;
        }
        self.money -= price;
        self.gain(a);
        shop.artifacts[i].2 = true;
        true
    }

    /// The trader's service: every broken golem mended (Foundry), a clutch of workers (swarm).
    pub fn buy_service(&mut self, shop: &mut Shop) -> bool {
        if shop.service_used || self.money < shop.service {
            return false;
        }
        if self.class == Class::Foundry && self.broken() == 0 {
            return false;
        }
        self.money -= shop.service;
        self.service_effect();
        shop.service_used = true;
        true
    }

    fn service_effect(&mut self) {
        match self.class {
            Class::Foundry => self.army.iter_mut().for_each(|m| m.broken = false),
            Class::Swarm => {
                for _ in 0..4 {
                    self.add(data::osob());
                }
                self.trim();
            }
        }
    }

    /// The camp's first choice: rest — every broken golem mended (Foundry), the Hive's clutch (swarm): the limit
    /// grows for good and the bodies hatch.
    pub fn camp_rest(&mut self) -> usize {
        match self.class {
            Class::Foundry => {
                let n = self.broken();
                self.army.iter_mut().for_each(|m| m.broken = false);
                n
            }
            Class::Swarm => {
                let n = 4 + self.fight as usize / 3;
                self.extra += n as u32;
                for _ in 0..n {
                    self.add(data::osob());
                }
                self.trim();
                n
            }
        }
    }

    /// The Hive's second choice: a mutation, one of three of the leader's pool (the game shows them, `take_find`).
    pub fn camp_mutations(&mut self) -> Vec<Offer> {
        self.find(3, false)
    }

    /// The camp's second choice for the Foundry: temper one golem (+a quarter of its health, +1 to its blow).
    pub fn camp_upgrade(&mut self, member: usize) {
        let name = self.army[member].t.name.clone();
        let one = self.class == Class::Foundry;
        for (i, m) in self.army.iter_mut().enumerate() {
            if (one && i == member) || (!one && m.t.name == name) {
                m.t.hp += if one { (m.t.hp + 3) / 4 } else { 2 };
                m.t.bonus += 1;
            }
        }
    }

    /// An event by its index (`Node::event`), if there is one.
    pub fn event(&self, id: usize) -> Option<&'static data::Event> {
        data::events().get(id)
    }

    /// An event's option taken: what it did, and what is left to do — a find or the leader's growth to choose on the
    /// spoils' screen, an ambush to fight.
    pub fn event_choose(&mut self, id: usize, option: usize) -> EventOut {
        let mut out = EventOut::default();
        let Some(ev) = self.event(id) else { return out };
        let Some(fx) = ev.options.get(option) else { return out };
        if !self.seen.contains(&ev.key) {
            self.seen.push(ev.key.clone());
        }
        self.stopped = true;
        for e in fx {
            self.effect(e, &mut out);
        }
        out
    }

    pub(crate) fn effect(&mut self, e: &Effect, out: &mut EventOut) {
        match e {
            Effect::Money(n) => self.earn(*n),
            Effect::Artifact => {
                let a = self.new_artifact();
                self.gain(a);
                out.got.push(a);
            }
            Effect::Relic(a) => {
                let a = if self.artifacts.contains(a) || self.is_locked(a.key()) || !self.artifact_pool().contains(a) { self.new_artifact() } else { *a };
                self.gain(a);
                out.got.push(a);
            }
            Effect::Cursed => {
                self.effect(&Effect::Artifact, out);
                self.effect(&Effect::Curse, out);
            }
            Effect::Curse => {
                let free: Vec<Burden> = CURSES.into_iter().filter(|&b| !self.burdened(b)).collect();
                if !free.is_empty() {
                    let b = free[self.roll(free.len())];
                    self.curses.push(b);
                    out.cursed.push(b);
                }
            }
            Effect::Cure => {
                if let Some(b) = self.curses.pop() {
                    out.cured = Some(b);
                }
            }
            Effect::Awaken => {
                let sleeping: Vec<Artifact> = self.artifacts.iter().copied().filter(|&a| !self.awake(a)).collect();
                if !sleeping.is_empty() {
                    let a = sleeping[self.roll(sleeping.len())];
                    self.wake.resize(Artifact::ALL.len(), 0);
                    self.wake[a.idx()] = self.wake_need(a);
                    out.woke.push(a);
                }
            }
            Effect::Hurt(n) => match self.class {
                Class::Foundry => {
                    for _ in 0..*n {
                        let pick: Vec<usize> = (0..self.army.len()).filter(|&i| !self.is_leader(&self.army[i]) && !self.army[i].broken).collect();
                        if !pick.is_empty() {
                            let i = pick[self.roll(pick.len())];
                            self.army[i].broken = true;
                        }
                    }
                }
                Class::Swarm => {
                    let bodies = self.army.iter().filter(|m| !self.is_leader(m)).count();
                    self.lose_bodies((bodies / 10).max(3) * *n as usize);
                }
            },
            Effect::Give => match self.class {
                Class::Foundry => {
                    let pick: Vec<usize> = (0..self.army.len()).filter(|&i| !self.is_leader(&self.army[i])).collect();
                    if !pick.is_empty() {
                        let i = pick[self.roll(pick.len())];
                        self.army.remove(i);
                    }
                }
                Class::Swarm => {
                    let bodies = self.army.iter().filter(|m| !self.is_leader(m)).count();
                    self.lose_bodies((bodies / 5).max(5));
                }
            },
            Effect::Raise => match self.class {
                Class::Foundry => {
                    let pick: Vec<usize> = (0..self.army.len()).filter(|&i| self.whets(i)).collect();
                    if !pick.is_empty() {
                        let i = pick[self.roll(pick.len())];
                        self.whet(i);
                    }
                }
                Class::Swarm => {
                    let pick: Vec<String> = self.mutations.iter().filter(|(k, lv)| data::mutation(k).is_some_and(|m| *lv < m.max())).map(|(k, _)| k.clone()).collect();
                    if !pick.is_empty() {
                        let k = pick[self.roll(pick.len())].clone();
                        self.mutate(&k);
                    }
                }
            },
            Effect::Find => {
                let find = self.find(3, true);
                if find.is_empty() {
                    self.earn(10);
                } else {
                    out.rewards.push(Reward::Find(find));
                }
            }
            Effect::Grow => {
                let g = self.growth_offer();
                if g.is_empty() {
                    self.earn(10);
                } else {
                    out.rewards.push(Reward::Growth(g));
                }
            }
            Effect::Recruit => match self.class {
                Class::Foundry => match self.golem_fitting(false) {
                    Some(g) => self.add(g),
                    None => self.earn(10),
                },
                // the swarm: a stray mutation of its leader's pool, or biomass when there is none left
                Class::Swarm => {
                    let open: Vec<String> = self.mutations_open().iter().map(|m| m.key.clone()).collect();
                    if open.is_empty() {
                        self.earn(10);
                    } else {
                        let k = open[self.roll(open.len())].clone();
                        self.mutate(&k);
                    }
                }
            },
            Effect::Ally(k) => self.add(data::unit(k)),
            Effect::Lead(n) => match self.class {
                Class::Foundry => self.lead_bonus += n,
                Class::Swarm => self.extra = (self.extra as i32 + 5 * n).max(0) as u32,
            },
            Effect::Feast(n) => {
                for m in &mut self.army {
                    m.t.hp += n;
                }
            }
            Effect::Repair => self.service_effect(),
            Effect::Feed => self.fed = true,
            Effect::Fight => {
                let weather = self.weather();
                let affix = Affix::ALL[self.roll(Affix::ALL.len())];
                let (enemy, key) = self.enemy(Kind::Ambush, 2, weather, affix);
                let reward = 10 + self.next_fight() as i32 / 2;
                out.fight = Some(Node { kind: Kind::Ambush, enemy, enemy_key: key, reward, event: 0, danger: 2, weather, affix, affix2: Affix::None });
            }
            Effect::Lost => {}
            Effect::Flag(f) => {
                if !self.flags.iter().any(|(x, _)| x == f) {
                    self.flags.push((f.clone(), self.next_fight()));
                }
            }
            Effect::Chance(p, good, bad) => {
                let lucky = self.roll(100) < *p as usize;
                out.lucky = Some(lucky);
                for e in if lucky { good } else { bad } {
                    self.effect(e, out);
                }
            }
        }
    }

    /// What an option looks worth to the bots of the tools and the tests (a rough guess, not balance): finds and
    /// artifacts high, losses low, a chance by its odds.
    pub fn worth(&self, fx: &[Effect]) -> f32 {
        fx.iter()
            .map(|e| match e {
                Effect::Money(n) => *n as f32 / 5.0,
                Effect::Artifact | Effect::Relic(_) | Effect::Find => 4.0,
                Effect::Cursed => 1.5,
                Effect::Curse => -3.0,
                Effect::Cure | Effect::Awaken | Effect::Raise | Effect::Recruit | Effect::Ally(_) | Effect::Feed => 3.0,
                Effect::Grow => 5.0,
                Effect::Hurt(n) => -3.0 * *n as f32,
                Effect::Give => -4.0,
                Effect::Lead(n) => 2.0 * *n as f32,
                Effect::Feast(n) => *n as f32,
                Effect::Repair => 1.0,
                Effect::Fight => 2.0,
                Effect::Lost => -5.0,
                Effect::Flag(_) => 1.0,
                Effect::Chance(p, a, b) => {
                    let p = *p as f32 / 100.0;
                    p * self.worth(a) + (1.0 - p) * self.worth(b)
                }
            })
            .sum()
    }

    /// The option a bot takes: the one it can that looks worth the most.
    pub fn bot_option(&self, id: usize) -> usize {
        let n = self.event(id).map_or(0, |e| e.options.len());
        (0..n)
            .filter(|&o| self.event_can(id, o))
            .max_by(|&a, &b| {
                let fx = |o: usize| self.event(id).map_or(0.0, |e| self.worth(&e.options[o]));
                fx(a).total_cmp(&fx(b)).then(b.cmp(&a))
            })
            .unwrap_or(0)
    }

    /// So many bodies of the swarm gone (never the last few: a swarm is left).
    fn lose_bodies(&mut self, n: usize) {
        for _ in 0..n {
            let pick: Vec<usize> = (0..self.army.len()).filter(|&i| !self.is_leader(&self.army[i])).collect();
            if pick.len() <= 3 {
                break;
            }
            let i = pick[self.roll(pick.len())];
            self.army.remove(i);
        }
    }

    /// Whether an event's option can be taken now: the currency there (the worst its chance can ask), someone to give,
    /// something to raise, to wake, to lift; a growth left; a golem the leadership holds.
    pub fn event_can(&self, id: usize, option: usize) -> bool {
        let Some(fx) = self.event(id).and_then(|e| e.options.get(option)) else { return false };
        self.money >= Self::cost(fx) && fx.iter().all(|e| self.effect_can(e))
    }

    /// The most currency a list of effects can take (its chances' worse branch).
    pub(crate) fn cost(fx: &[Effect]) -> i32 {
        fx.iter()
            .map(|e| match e {
                Effect::Money(n) if *n < 0 => -n,
                Effect::Chance(_, a, b) => Self::cost(a).max(Self::cost(b)),
                _ => 0,
            })
            .sum()
    }

    pub(crate) fn effect_can(&self, e: &Effect) -> bool {
        let bodies = self.army.iter().filter(|m| !self.is_leader(m)).count();
        match e {
            Effect::Give => match self.class {
                Class::Foundry => bodies > 0,
                Class::Swarm => bodies >= 10,
            },
            Effect::Raise => match self.class {
                Class::Foundry => (0..self.army.len()).any(|i| self.whets(i)),
                Class::Swarm => self.mutations.iter().any(|(k, lv)| data::mutation(k).is_some_and(|m| *lv < m.max())),
            },
            Effect::Awaken => self.artifacts.iter().any(|&a| !self.awake(a)),
            Effect::Cure => !self.curses.is_empty(),
            Effect::Grow => data::growth(self.leader_key()).iter().any(|g| !self.growth.contains(&g.key)),
            Effect::Feed => !self.fed && self.stats.kills < data::rules().devourer_fed,
            // a golem joins only if the leadership holds the cheapest one
            Effect::Recruit if self.class == Class::Foundry => self.lead_cap() >= self.lead_used() + 3,
            Effect::Ally(k) if self.class == Class::Foundry => self.lead_cap() >= self.lead_used() + Self::lead_cost(&data::unit(k)),
            _ => true,
        }
    }
}

/// What a body of the swarm looks like — only that: its mutations in the order taken (`Template::mods`); the game
/// reshapes the bug by the first and grows the others' organs on it, a graft over the organ it grows on (taken after
/// it, so laid after it). It is still «Особь»: the mutations are mutations. On a leader (his `personal` ones) each is
/// a layer over his own sprite, as a module over a golem's.
pub fn dress(t: &mut Template, taken: impl Iterator<Item = &'static data::MutationFind>) {
    t.mods = taken.map(|mu| (mu.key.clone(), 1)).collect();
}

/// Plays a battle of the run out (no log): the result for `after_battle`.
pub fn play(me: &[Template], enemy: &[Template], seed: u64) -> BattleResult {
    play_in(me, enemy, seed, Weather::Clear)
}

/// The same under a sky (a road's weather).
pub fn play_in(me: &[Template], enemy: &[Template], seed: u64, weather: Weather) -> BattleResult {
    let mut bt = Battle::new(seed).with_weather(weather);
    bt.add_armies(me, enemy);
    let o = bt.run();
    result_of(&bt, o.winner)
}

/// What a finished battle did: who of side 0's army (by its index in the army) was killed, how many of side 1 fell.
pub fn result_of(bt: &Battle, winner: Option<u8>) -> BattleResult {
    let dead = bt.units.iter().filter(|u| u.side == 0 && !u.alive).filter_map(|u| u.src).collect();
    let kills = bt.units.iter().filter(|u| u.side == 1 && !u.alive && u.t.is_army()).count() as u32;
    let mut foe_kills: Vec<(u8, u32)> = vec![];
    for u in bt.units.iter().filter(|u| u.side == 1 && u.kills > 0) {
        if let Some(k) = u.kind {
            match foe_kills.iter_mut().find(|e| e.0 == k) {
                Some(e) => e.1 += u.kills,
                None => foe_kills.push((k, u.kills)),
            }
        }
    }
    let eaten = bt.eaten[0].iter().filter_map(|&t| bt.units[t].kind).collect();
    BattleResult { won: winner == Some(0), dead, kills, foe_kills, eaten, marks: bt.marks[0].to_vec() }
}

/// How many finds of one element make a set.
pub const SET_NEED: usize = 3;

/// How many of a kind the Devourer eats in a run before it is in him (Ты — то, что ты ешь).
pub const DIET_STEP: u32 = 5;
/// Пандемия: one more of the enemy infected as the battle begins for every this many battles won.
pub const PANDEMIC_EVERY: u32 = 3;
/// Память роя: how many kinds the swarm remembers at once (a new one pushes the oldest out).
pub const MEMORY: usize = 3;

/// What a kind eaten enough of gives the Devourer (`model::KNOWN` index): a Guard's or a Mason's iron — those beside
/// him strike him first; a Sage's coils — his bite shocks; a Forge's coals — he sets those beside him alight; a Gun's
/// steel — his teeth go through half the armor; a Mechanic's oil — he mends himself; a leader — its terror.
pub fn diet_gift(k: usize, t: &mut Template) {
    let mut add = |x: Trait| {
        if !t.traits.contains(&x) {
            t.traits.push(x);
        }
    };
    match crate::model::KNOWN.get(k).copied() {
        // a shieldman's iron: those beside him must strike him first
        Some("shchitonosets") => add(Trait::Zaslon),
        // a pikeman's reach: his bite goes on into the one behind
        Some("pikiner") => add(Trait::Reach),
        // a crossbowman's bolts: his teeth go through half the armor
        Some("arbaletchik") => add(Trait::Probivnoy),
        // a chaplain's grace: he mends himself
        Some("kapellan") => add(Trait::Regen),
        // a skeleton's bones: the first blow that would kill him leaves him on 1
        Some("skelet") => add(Trait::Stubborn),
        // a ghoul's venom: his bite numbs the small
        Some("upyr") => add(Trait::Paralyze),
        // a barrow-wight's grave cold: his bite freezes
        Some("kurgannik") => t.dmg = crate::model::Dmg::Cold,
        // a wolf's legs: he leaps into the enemy's back rows as the battle begins
        Some("volk") => add(Trait::Leap),
        // a boar's tusks: his first blow charges
        Some("vepr") => add(Trait::Charge),
        // a bear's paws: his blow sweeps all beside him
        Some("medved") => add(Trait::Whirl),
        // a crow's wings: he flies
        Some("voronyo") => add(Trait::Flyer),
        // a mourner, a boss of the world: its terror is in him now
        Some(_) => add(Trait::Fear { die: 6, radius: 2 }),
        None => {}
    }
}
