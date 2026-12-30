//! The defense (docs/DEFENSE.md): one endless battle at the player's base. The base's core (the Foundry's foundry, the
//! swarm's hive) makes the army, the buildings round it each do three things — their own deed, something for their
//! neighbours, something under a blow — and the world's factions come in waves from the right, five a faction, every
//! fifth a boss, stronger and stronger. The player spends what the fallen pay on buildings, golems cast and the
//! trader's goods; the run is over when the core falls.
//!
//! Deterministic: a seed and the list of orders by round (`Defense::orders`) play the same defense again.

use crate::battle::{footprint, machine, rect_dist, Battle, AURA_COVER, AURA_FIRE, AURA_REACH, H, ZONE};
use crate::data::{self, BuildingDef, Deed, FrontRule, Frontier};
use crate::model::{Ability, Affix, ArmorType, Dmg, Template, Trait, Weather};
use crate::rng::Rng;
use crate::run::{BattleResult, Burden, Class, Effect, EventOut, Find, Kind, Member, Offer, Reward, Run, Shop, Target, BOSS_EVERY, DIGEST};

/// Golems the foundry can cast (units.ron keys), plain — their modules come from the trader.
pub const CASTABLE: [&str; 5] = ["strazh", "mudrets", "gorn", "orudie", "mekhanik"];
/// The highest level of a building.
pub const MAX_LEVEL: u8 = 3;
/// The elite of a faction's five waves (the third): the whole wave with a face — an affix (Heat: two).
pub const ELITE_AT: u32 = 3;
/// The Inventor's tesla tower: the gun towers this near it throw bolts as if beside a generator (Разрядник).
pub const TESLA_HUB: i32 = 2;
/// Это должно работать! (the Maniac's summit): how far a fallen building's parts fly.
pub const JUNK_REACH: i32 = 2;
/// Руины (a frontier's rule): the walls standing at the zone's front from the start — the Foundry's walls (a cell
/// each) in their rows, the swarm's ramparts (two by two) from these rows down.
pub const RUIN_ROWS_FOUNDRY: [i32; 10] = [4, 5, 6, 10, 11, 18, 19, 23, 24, 25];
pub const RUIN_ROWS_SWARM: [i32; 4] = [4, 10, 18, 24];

/// What the player orders between two rounds (kept in the game's save with the round it was given in).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Order {
    /// A building of `key` (defense.ron) with its top left corner at `(x, y)`.
    Build { key: String, x: i32, y: i32 },
    /// Building `b` (an index into `Defense::buildings`) a level up (from I to II, a plain II — the tests'; a building
    /// with forks takes one with `Fork` in the game).
    Upgrade { b: usize },
    /// Развилка: building `b` from I to II taking fork `f` (1 or 2) of its `forks`, for the price of a level.
    Fork { b: usize, f: u8 },
    /// The Foundry: a golem of `key` (`CASTABLE`) into the casting queue.
    Cast { key: String },
    /// The trader's offer `i`, put to `to` (a module's golem, the swarm).
    Buy { i: usize, to: Option<Target> },
    /// The trader's artifact `i`.
    BuyArtifact { i: usize },
    /// The trader's goods drawn anew.
    Reroll,
    /// After a boss: the leader grows (one of `Defense::growth`).
    Grow { key: String },
    /// «В атаку!»: the army leaves its line for a few rounds and goes for everyone a step faster (then a wait).
    Charge,
    /// Зов: the next wave comes now — paid for every round sooner.
    Call,
    /// Ruin `b` built again where it stood, at its level, for part of its worth.
    Restore { b: usize },
    /// The lull: a shift spent on a deed (each once, `Lull::left` of them till dawn).
    Shift { s: Shift },
    /// The lull's scouting: road `i` of `Lull::roads` taken (the first — the one planned).
    Road { i: usize },
    /// The lull's sortie: its option `option` of `Defense::sortie_options`, with the squad — the Foundry's golems
    /// (members), the swarm's brood (1–3: a tenth, a fifth, a third of its bodies).
    Sortie { option: usize, golems: Vec<usize>, brood: u8 },
    /// A find of `Defense::finds` taken, put to `to`; an index past them lets them all go.
    Take { i: usize, to: Option<Target> },
    /// The lull's building shift: building `b` pulled down for all it is worth (a ruin for nothing).
    Demolish { b: usize },
    /// The lull's workshop (the Foundry): module `j` of golem `from` moved to golem `to`.
    MoveModule { from: usize, j: usize, to: usize },
    /// The workshop: module `j` of golem `from` melted into module `k` of golem `to` (a level up, for its metal).
    Melt { from: usize, j: usize, to: usize, k: usize },
    /// The workshop: two golems' cores swapped.
    SwapCores { a: usize, b: usize },
    /// The lull's molt (the swarm): a mutation digested — given back whole, its biomass back.
    Digest { key: String },
    /// The lull over: dawn, the next wave on its way.
    Dawn,
}

/// A deed of the lull after a boss (DEFENSE.md, «Затишье»): each takes one of its shifts till dawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Shift {
    /// Стройка: a building pulled down for all it is worth (put elsewhere), the levels up for half, ruins built again
    /// for nothing.
    Build,
    /// Вылазка: a squad into an event (`Defense::sortie_options`) — back with what it found, or not back by dawn.
    Sortie,
    /// Разведка: the next five waves' faction — one of two roads, each with its sky and its pay (`Lull::roads`).
    Scout,
    /// Мастерская (the Foundry: modules moved and melted, cores swapped) / Линька (the swarm: a mutation digested, one
    /// of three of the leader's pool taken).
    Workshop,
    /// Ночлег торговца: the trader for the night, his cart full — rare goods, more artifacts.
    Night,
    /// Отдых: the base mended whole, the wounded whole, the broken golems out, the swarm hatched to its limit.
    Rest,
}

impl Shift {
    pub const ALL: [Shift; 6] = [Shift::Build, Shift::Sortie, Shift::Scout, Shift::Workshop, Shift::Night, Shift::Rest];

    /// The game's word for it (`lull.<key>`).
    pub fn key(self) -> &'static str {
        match self {
            Shift::Build => "build",
            Shift::Sortie => "sortie",
            Shift::Scout => "scout",
            Shift::Workshop => "workshop",
            Shift::Night => "night",
            Shift::Rest => "rest",
        }
    }
}

/// A road the scouting found: the next five waves' faction, the sky they come under, whether they pay `lull.rich`
/// times as they are broken.
#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    pub faction: String,
    pub weather: Weather,
    pub rich: bool,
}

/// The lull going on: the field quiet, the next wave waiting for its dawn.
#[derive(Clone, Debug, Default)]
pub struct Lull {
    /// The shifts left till dawn; the deeds taken, in order.
    pub left: u8,
    pub taken: Vec<Shift>,
    /// The scouting's roads (once scouted), and the one taken.
    pub roads: Vec<Road>,
    pub road: usize,
    /// The sortie's event (an index into `data::events`, once the squad is sent out), and what came of it: its option
    /// and what it did.
    pub sortie: Option<usize>,
    pub sortie_done: Option<(usize, EventOut)>,
    /// The molt has digested a mutation already (one a lull).
    pub digested: bool,
}

impl Lull {
    pub fn has(&self, s: Shift) -> bool {
        self.taken.contains(&s)
    }
}

/// A building standing (or fallen) on the field.
#[derive(Clone, Debug)]
pub struct Building {
    pub key: String,
    /// Its body in the battle.
    pub unit: usize,
    pub level: u8,
    /// What it casts now (the foundry and a slipway): a golem's key, the rounds left.
    pub casting: Option<(String, u32)>,
    /// Its blow-time deed has gone off (the repair pit's mechanic climbs out once).
    pub fired: bool,
    pub ruined: bool,
    /// Корни: the tenths of its health a rampart on a vein has grown, a wave each.
    pub grown: u32,
    /// What was paid for it: built, its levels, built again (the lull's building shift gives it back pulled down).
    pub paid: i32,
    /// Запас яиц (a clutch, the Mother's incubator): the bodies it has laid since a wave was last broken — it lays
    /// from a wave's store, `wave_rounds` rounds of its rate, filled again as a wave is broken.
    pub laid: u32,
    /// Развилка: the way it took at level II — 1 or 2 of its `forks` (0 — none: below II, no fork, or a plain II).
    pub fork: u8,
    /// Перегной, Откорм (the feeding chamber): the corpses it has dragged in since its last gift.
    pub fed: u32,
    /// Перековка (the scrap yard): the trophies' metal it has taken, not forged yet.
    pub forged: f32,
}

/// What the defense has done, for the tools and the end screen.
#[derive(Clone, Debug, Default)]
pub struct DefStats {
    pub kills: u32,
    pub earned: i32,
    pub built: u32,
    pub cast: u32,
    pub hatched: u32,
    pub lost_buildings: u32,
    /// The army's bodies fallen (golems broken, leaders fallen, the swarm's dead).
    pub lost: u32,
    /// The waves' bodies that ran off the field alive (Выслуга, Матёрость), and the corpses risen (Тлен).
    pub escaped: u32,
    pub risen: u32,
    /// The Master's squads' bodies mustered, the Lord of the Thicket's roots under the buildings.
    pub mustered: u32,
    pub rooted: u32,
    /// Metal / biomass by where it came from (`Src`), the ruins built again, the waves called.
    pub income: [f32; Src::ALL.len()],
    pub restored: u32,
    pub called: u32,
}

/// Where the defense's metal / biomass comes from (DEFENSE.md, «Экономика»).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    /// A fallen enemy's share paid at once (and one eaten whole — all of it).
    Kills,
    /// Trophies taken off the corpses (and the scrap of the Foundry's ruins): the scrap yard, the feeding chamber, the
    /// stomach, the swarm's bodies.
    Loot,
    /// The mines on the veins, as every wave comes.
    Mines,
    /// Запас: the metal unspent as a wave is broken.
    Interest,
    /// Зов: the waves called sooner.
    Call,
    /// What every wave pays as it comes and as it is broken.
    Waves,
    /// The lull's: what a sortie brought back.
    Lull,
}

impl Src {
    pub const ALL: [Src; 7] = [Src::Kills, Src::Loot, Src::Mines, Src::Interest, Src::Call, Src::Waves, Src::Lull];
}

/// The bot's way to hold the line (DEFENSE.md, «Шаг 4»): what it builds and beside what, what it raises a level first,
/// how it spends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    /// A little of everything (the bot of stage 1).
    Mixed,
    /// Шахтёр: the veins first and the pairs on the mines (the swarm chains its chambers to the far ones).
    Miner,
    /// Мясник: the trophies — the takers at the front, the towers (glands) beside them.
    Butcher,
    /// Скряга: keeps its money for Запас, calls the waves sooner.
    Miser,
    /// Крепость: walls and towers (ramparts with nests and glands).
    Fortress,
    /// Под фракцию: builds after the plan that holds best against the faction coming.
    Counter,
}

impl Strategy {
    pub const ALL: [Strategy; 6] = [Strategy::Mixed, Strategy::Miner, Strategy::Butcher, Strategy::Miser, Strategy::Fortress, Strategy::Counter];

    pub fn key(self) -> &'static str {
        match self {
            Strategy::Mixed => "mixed",
            Strategy::Miner => "miner",
            Strategy::Butcher => "butcher",
            Strategy::Miser => "miser",
            Strategy::Fortress => "fortress",
            Strategy::Counter => "counter",
        }
    }

    /// Under the faction coming (`Counter`), the strategy it builds after: what held best against that faction alone
    /// (the `strategies` tool) — the mines against the Order (the swarm's against the Thicket too), the Foundry's
    /// trophies against the Graveyard.
    pub fn against(class: Class, faction: &str) -> Strategy {
        match (class, faction) {
            (_, "order") | (Class::Swarm, "thicket") => Strategy::Miner,
            (Class::Foundry, "graveyard") => Strategy::Butcher,
            _ => Strategy::Mixed,
        }
    }

    /// The plan of a class: building keys round and round; `key@partner` — beside a standing `partner` (a pair).
    pub fn plan(self, class: Class) -> &'static [&'static str] {
        match (class, self) {
            (Class::Foundry, Strategy::Mixed | Strategy::Miser | Strategy::Counter) => &[
                "bashnya", "stena", "sklad", "shakhta", "gorn", "bashnya", "generator", "stena", "yama", "shakhta", "stapel", "bashnya", "stena", "generator", "bashnya", "gorn",
                "stena", "bashnya",
            ],
            // (a tower before the second mine: with one tower and three mines the first boss broke it — 4 waves
            // against the Graveyard)
            (Class::Foundry, Strategy::Miner) => &[
                "bashnya", "shakhta", "stena", "bashnya", "shakhta", "gorn@shakhta", "bashnya", "generator", "shakhta", "stena@shakhta", "bashnya", "shakhta", "gorn@shakhta",
                "bashnya", "shakhta", "stena", "generator", "bashnya",
            ],
            (Class::Foundry, Strategy::Butcher) => &[
                "sklad", "bashnya@sklad", "stena", "gorn@bashnya", "bashnya@sklad", "generator", "sklad", "bashnya@sklad", "stena", "stapel@sklad", "gorn@bashnya", "bashnya",
                "generator", "stena", "bashnya",
            ],
            (Class::Foundry, Strategy::Fortress) => &[
                "stena", "bashnya@stena", "stena", "sklad", "bashnya@stena", "stena", "generator", "bashnya@generator", "sklad", "stena", "yama", "bashnya@stena", "stena",
                "generator", "bashnya@generator", "stena", "bashnya",
            ],
            (Class::Swarm, Strategy::Mixed | Strategy::Miser | Strategy::Counter) => {
                &["kladka", "gnezdo", "zheleza", "val", "kladka", "kormovaya", "korneed", "zheleza", "val", "kladka", "gnezdo", "zheleza", "val", "kladka", "korneed", "zheleza"]
            }
            (Class::Swarm, Strategy::Miner) => &[
                "kladka", "korneed", "gnezdo", "korneed", "kladka@korneed", "zheleza", "korneed", "val@korneed", "kladka@korneed", "korneed", "zheleza", "val@korneed", "korneed",
                "kladka", "zheleza", "val",
            ],
            (Class::Swarm, Strategy::Butcher) => &[
                "kormovaya", "zheleza@kormovaya", "kladka", "korneed", "gnezdo", "kormovaya", "zheleza@kormovaya", "val", "kladka", "kormovaya", "zheleza@kormovaya", "val",
                "kladka", "gnezdo", "zheleza",
            ],
            // the swarm's fortress roots its ramparts: a rampart beside a root-eater grows (Корни)
            (Class::Swarm, Strategy::Fortress) => &[
                "kladka", "val", "gnezdo@val", "korneed", "kladka", "val@korneed", "zheleza@val", "kladka", "val@korneed", "gnezdo@val", "zheleza@val", "kladka", "korneed",
                "val@korneed", "zheleza@val", "kladka", "val",
            ],
        }
    }

    /// What it raises a level first (then the lowest level, as the mixed bot).
    fn upgrade_first(self) -> &'static [&'static str] {
        match self {
            Strategy::Miner => &["shakhta", "korneed", "bashnya"],
            Strategy::Butcher => &["sklad", "kormovaya", "bashnya", "zheleza"],
            Strategy::Fortress => &["stena", "val", "bashnya", "zheleza"],
            _ => &[],
        }
    }
}

/// The wave to come, as the game shows it ahead: its number, its faction, a boss's or an elite's, its plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Coming {
    pub wave: u32,
    pub faction: String,
    pub kind: Kind,
    pub design: Option<String>,
}

/// A wave's battle told: how long it took; what it cost and paid, who did the most since the last wave was broken.
/// For the screen after a wave and for the tools.
#[derive(Clone, Debug)]
pub struct Summary {
    pub wave: u32,
    pub rounds: u32,
    pub kills: u32,
    pub lost: u32,
    pub lost_buildings: u32,
    pub earned: i32,
    /// The damage done by each kind of the player's bodies and buildings (its name), the most first.
    pub dealt: Vec<(String, i32)>,
}

#[derive(Clone)]
pub struct Defense {
    pub run: Run,
    pub bt: Battle,
    /// The buildings in the order built; the first is the core.
    pub buildings: Vec<Building>,
    /// Waves sent, and waves broken (all of them dead or fled).
    pub wave: u32,
    pub broken: u32,
    /// The round the next wave comes.
    pub next_wave: u32,
    /// How strong the waves are: the class's curve (defense.ron); the tools may change it.
    pub curve: data::WaveCurve,
    /// The face of the last wave sent: its affixes (an elite's; a tyrant boss's) — for the game to say.
    pub faces: Vec<Affix>,
    /// The last wave's rank: how many times it was too many for the field (every other body gone, the rest twice
    /// as strong).
    pub rank: u32,
    /// The waves' bodies running off the field, with their wave; those that got away, by faction (Выслуга,
    /// Матёрость: they come back in its next wave to lead).
    fled: Vec<(usize, u32)>,
    pub veterans: std::collections::BTreeMap<String, u32>,
    /// The last wave's plan (замысел; a boss's wave has none), and the next wave's, drawn ahead — the game shows it.
    pub design: Option<String>,
    pub next_design: Option<String>,
    design_rng: Rng,
    /// The waves that come on at a band of rows (a wedge): the wave, the band's first row, its rows; each wave's rank.
    bands: Vec<(u32, i32, i32)>,
    ranks: Vec<(u32, u32)>,
    /// The waves on the field: each one's number and its bodies still there.
    waves: Vec<(u32, Vec<usize>)>,
    /// A wave's bodies that found no room at the right edge: each comes on as room frees (its wave, its body, what
    /// it pays fallen).
    pub pending: Vec<(u32, Template, f32)>,
    /// What each body of the battle pays fallen (the waves' bodies), and the fraction of metal not yet paid.
    worth: Vec<f32>,
    purse: f32,
    /// Трофеи: what each corpse still holds to take, the round it fell, whether it fell burning (it rises no more,
    /// but its scrap is there); the corpses holding some.
    loot: Vec<f32>,
    fell: Vec<u32>,
    ash: Vec<bool>,
    trophies: Vec<usize>,
    /// The veins of the field (жилы): a cell, what a mine on it pays a wave.
    pub veins: Vec<(i32, i32, u32)>,
    /// The round the last wave came.
    pub wave_at: u32,
    /// The trader while he is here, and the round he leaves.
    pub shop: Option<Shop>,
    pub trader_until: u32,
    /// The leader's growth to choose after a boss.
    pub growth: Vec<String>,
    /// The Foundry's golems waiting to be cast.
    pub queue: Vec<String>,
    /// The swarm's bodies bought that found no room to hatch: they hatch first, as soon as there is.
    pub owed: u32,
    /// Members hauled back after falling: (member, the round they come out again).
    pub returning: Vec<(usize, u32)>,
    /// Each body of the battle: the run's member it is, if it is one (golems and leaders).
    member_of: Vec<Option<usize>>,
    /// Who was on the field after the last round.
    seen: Vec<bool>,
    /// The swarm's body as it hatches now (its mutations, its artifacts).
    body: Option<Template>,
    /// A wave is a battle: the first body since the last wave was broken, and how much the Devourer had eaten by then
    /// — what the run learns from when the next is broken.
    battle_from: usize,
    eaten_from: usize,
    /// The Devourer fallen in the battle going on: his member, his growth and his meals — he comes back with them.
    kept: Option<(usize, u32, u32)>,
    /// Матка не умирает (the Mother's summit): she has come out again this battle already.
    reborn: bool,
    /// The bodies each wave on the field came with.
    came_with: Vec<(u32, usize)>,
    /// The stats and what each had dealt as the last wave was broken; the round each wave on the field came.
    from_stats: DefStats,
    from_dealt: Vec<i32>,
    came: Vec<(u32, u32)>,
    /// Every battle over so far, told.
    pub summaries: Vec<Summary>,
    rng: Rng,
    /// The bot's own building plan instead of the class's (the tools: what a plan of walls alone holds).
    pub plan: Option<Vec<String>>,
    /// The frontier defended (frontiers.ron; empty — the open field of the tools and the tests).
    pub front: String,
    /// The hero's path the bot walks first (1 or 2; growth.ron) — the other once that one is walked to its end.
    pub path: u8,
    /// The forks the bot takes at level II: 0 — its own pick (`bot_fork`), 1 or 2 — always that one (the tools);
    /// and a building's own, over both (the tools: a building's key, its fork).
    pub forks: u8,
    pub fork_of_key: Vec<(String, u8)>,
    /// The bot's way to hold the line.
    pub strategy: Strategy,
    /// «В атаку!»: the last round of the charge going on, and the first round a new one may be ordered.
    pub charge_until: u32,
    pub charge_ready: u32,
    /// A wave has been broken since the screen last looked: the game pauses for the player to build (the screen
    /// clears it).
    pub pause: bool,
    /// Every order given, with the round it was given before (0 — before the first).
    pub orders: Vec<(u32, Order)>,
    pub over: bool,
    pub stats: DefStats,
    /// The lull after a boss while it goes on (DEFENSE.md, «Затишье»): the rounds wait for its dawn. A boss broken
    /// with an older wave still on the field: due as the field is clear.
    pub lull: Option<Lull>,
    lull_due: bool,
    /// Finds to choose one of (the molt's mutations, a sortie's find).
    pub finds: Vec<Offer>,
    /// The next act's sky, drawn as the lull begins (the scouting shows it ahead).
    act_weather: Option<Weather>,
    /// The acts (five waves each) whose waves pay `lull.rich` times as they are broken: a road scouted away from the
    /// one planned.
    pub rich: Vec<usize>,
    /// Every body of the swarm this much more health, for good (a sortie's feast).
    feast: i32,
    /// The leader's growths still to offer after the one offered now (a sortie's, on top of a boss's).
    grow_more: u32,
    /// Завал (a wall's fork): the rubble a fallen wall left, the round it crumbles away.
    rubble: Vec<(usize, u32)>,
    /// What the defense has done toward its hero's trials (`trial`).
    pub deeds: Deeds,
    /// The buildings not yet opened (the game's profile, unlocks.ron): they are not built.
    pub locked: Vec<String>,
}

/// The defense's deeds for the trials (docs/DEFENSE.md, «Испытания героев»; the rest is in the battle's `tally`).
#[derive(Clone, Debug, Default)]
pub struct Deeds {
    /// The enemies the leader felled, and its body and its kills as last seen.
    pub leader_kills: u32,
    leader_seen: (usize, u32),
    /// The leader fell in the wave on now; the waves broken one after another with him never fallen, the most so.
    pub fell: bool,
    pub streak: u32,
    pub best_streak: u32,
    /// The damage the walls took, and each wall's health as last seen (by its body).
    pub wall_damage: u32,
    wall_seen: Vec<i32>,
    /// The Devourer at his third stage once.
    pub third: bool,
    /// Psi spires built, lost; the waves of Купол's trial broken with one built and none lost.
    pub spires: u32,
    pub spires_lost: u32,
    pub dome: bool,
    /// Сытый рой: the Devourer's meals already paid out in bodies.
    sated_meals: u32,
}

fn class_key(c: Class) -> &'static str {
    match c {
        Class::Foundry => "foundry",
        Class::Swarm => "swarm",
    }
}

impl Defense {
    /// A defense for a class's leader: the core on the left edge, the leader's start army before it.
    pub fn new(class: Class, leader: usize, seed: u64) -> Defense {
        Self::start(class, leader, seed, 0)
    }

    /// A defense at a level of Heat (CONCEPT.md, «Жар»; what each burden is in the defense — DEFENSE.md).
    pub fn start(class: Class, leader: usize, seed: u64, heat: u8) -> Defense {
        Self::start_on(class, leader, seed, heat, "")
    }

    /// A defense of a frontier (frontiers.ron; docs/DEFENSE.md, «Рубежи»).
    pub fn start_on(class: Class, leader: usize, seed: u64, heat: u8, front: &str) -> Defense {
        let run = Run::start(class, leader, seed, heat, vec![]);
        let bt = Battle::new(seed).endless();
        Self::with(run, bt, front)
    }

    /// The same with the battle's event log on (the game's picture).
    pub fn with_log(class: Class, leader: usize, seed: u64) -> Defense {
        let run = Run::new(class, leader, seed);
        let bt = Battle::new(seed).endless().with_log();
        Self::with(run, bt, "")
    }

    /// The game's: at a level of Heat, what the player has not opened yet kept out of the trader's goods and the
    /// leader's growth, the battle's log on (its picture; the game empties it as it reads each round); on frontier
    /// `front`.
    pub fn for_game(class: Class, leader: usize, seed: u64, heat: u8, locked: Vec<String>, front: &str) -> Defense {
        // (the buildings not yet open: not built)
        let shut: Vec<String> = locked.iter().filter(|k| data::defense().buildings.iter().any(|b| &b.key == *k)).cloned().collect();
        let run = Run::start(class, leader, seed, heat, locked);
        let bt = Battle::new(seed).endless().with_log();
        let mut d = Self::with(run, bt, front);
        d.locked = shut;
        d
    }

    fn with(mut run: Run, bt: Battle, front: &str) -> Defense {
        run.path.clear();
        let r = data::defense();
        let seed = run.seed;
        let curve = r.curve[class_key(run.class)];
        run.dear = r.heat.dear;
        let mut d = Defense {
            run,
            bt,
            buildings: vec![],
            wave: 0,
            broken: 0,
            next_wave: r.first_wave,
            curve,
            faces: vec![],
            rank: 0,
            fled: vec![],
            veterans: Default::default(),
            design: None,
            next_design: None,
            design_rng: Rng::new(seed ^ 0x005C_E3E5),
            bands: vec![],
            ranks: vec![],
            waves: vec![],
            pending: vec![],
            worth: vec![],
            purse: 0.0,
            loot: vec![],
            fell: vec![],
            ash: vec![],
            trophies: vec![],
            veins: vec![],
            wave_at: 0,
            shop: None,
            trader_until: 0,
            growth: vec![],
            queue: vec![],
            owed: 0,
            returning: vec![],
            member_of: vec![],
            seen: vec![],
            body: None,
            battle_from: 0,
            eaten_from: 0,
            kept: None,
            reborn: false,
            from_stats: DefStats::default(),
            from_dealt: vec![],
            came: vec![],
            came_with: vec![],
            summaries: vec![],
            rng: Rng::new(seed ^ 0x0DEF_E25E),
            plan: None,
            front: String::new(),
            path: 1,
            forks: 0,
            fork_of_key: vec![],
            strategy: Strategy::Mixed,
            charge_until: 0,
            charge_ready: 0,
            pause: false,
            orders: vec![],
            over: false,
            stats: DefStats::default(),
            lull: None,
            lull_due: false,
            finds: vec![],
            act_weather: None,
            rich: vec![],
            feast: 0,
            grow_more: 0,
            rubble: vec![],
            deeds: Deeds::default(),
            locked: vec![],
        };
        // the frontier: its land under everything, its waves harder, its first faction first
        let land = data::frontier(front);
        if let Some(f) = land {
            d.front = f.key.clone();
            d.bt.lay_land(&f.terrain);
            d.curve.first *= f.curve;
            if let Some(i) = f.first.as_ref().and_then(|k| d.run.acts.iter().position(|a| a == k)) {
                d.run.acts.swap(0, i);
            }
        }
        let rich = if land.is_some_and(|f| f.rule == FrontRule::Rich) { 2 } else { 0 };
        let core = r.buildings.iter().find(|b| b.core && b.class == class_key(d.run.class)).expect("defense.ron: no core for the class");
        let f = footprint(core.body.size);
        let u = d.bt.arrive(0, core.body.clone(), 0, (H - f) / 2, 0).expect("room for the core");
        d.buildings.push(Building { key: core.key.clone(), unit: u, level: 1, casting: None, fired: false, ruined: false, grown: 0, paid: 0, laid: 0, fork: 0, fed: 0, forged: 0.0 });
        // the veins: each in its columns, a row of its own (three apart)
        let mut vr = Rng::new(seed ^ 0x0FE1_A5ED);
        for v in &r.veins {
            for _ in 0..64 {
                let x = v.from + vr.die((v.to - v.from + 1).max(1) as u32) as i32 - 1;
                let y = vr.die((H - 2) as u32) as i32;
                // (not under a frontier's rock or water)
                if d.veins.iter().all(|&(_, vy, _)| (vy - y).abs() >= 3) && d.bt.fits_building(1, x, y) {
                    d.veins.push((x, y, v.rich + rich));
                    break;
                }
            }
        }
        // Руины: walls stand at the zone's front, for nothing
        if land.is_some_and(|f| f.rule == FrontRule::Ruins) {
            let (key, x, rows): (&str, i32, &[i32]) = match d.run.class {
                Class::Foundry => ("stena", ZONE - 2, &RUIN_ROWS_FOUNDRY),
                Class::Swarm => ("val", ZONE - 3, &RUIN_ROWS_SWARM),
            };
            for &y in rows {
                if d.bt.fits_building(data::building(key).body.size, x, y) {
                    d.put(key, x, y, 0);
                }
            }
        }
        let (army, idx) = d.run.fighters();
        let first = d.bt.units.len();
        d.bt.deploy(0, &army, &[]);
        d.member_of.resize(d.bt.units.len(), None);
        for u in first..d.bt.units.len() {
            if let Some(s) = d.bt.units[u].src {
                d.member_of[u] = Some(idx[s]);
            }
        }
        d.track();
        d.next_design = d.draw_design(1);
        d
    }

    /// The core's body in the battle.
    pub fn core(&self) -> usize {
        self.buildings[0].unit
    }

    /// The leader's key (units.ron).
    pub fn leader(&self) -> &'static str {
        self.run.class.leader_keys()[self.run.leader]
    }

    /// The buildings the player's class can build (defense.ron), the core aside: the class's and its leader's own.
    pub fn buildable(&self) -> Vec<&'static BuildingDef> {
        let lead = self.leader();
        data::defense()
            .buildings
            .iter()
            .filter(|b| !b.core && b.class == class_key(self.run.class) && b.leader.as_deref().is_none_or(|l| l == lead))
            .filter(|b| data::way(&self.run.way).is_none_or(|w| !w.ban.contains(&b.key)) && !self.locked.contains(&b.key))
            .collect()
    }

    /// The highest level of a standing building of `key`, if one stands.
    pub fn standing(&self, key: &str) -> Option<u32> {
        self.buildings.iter().filter(|b| !b.ruined && b.key == key && self.bt.units[b.unit].present()).map(|b| b.level as u32).max()
    }

    /// The levels of the buildings of `key` standing beside `u`, summed.
    fn beside_levels(&self, u: usize, key: &str) -> u32 {
        self.buildings
            .iter()
            .filter(|b| !b.ruined && b.key == key && b.unit != u && self.bt.units[b.unit].present() && self.bt.dist(b.unit, u) <= 1)
            .map(|b| b.level as u32)
            .sum()
    }

    /// The leader's body on the field, if it is there.
    fn leader_unit(&self) -> Option<usize> {
        self.bt.live().find(|&k| self.bt.units[k].present() && self.member_of.get(k).copied().flatten().is_some_and(|m| self.run.is_leader(&self.run.army[m])))
    }

    /// Member `m`'s body as it comes out: the run's, and the Colossus as strong as his dock makes him (half his health
    /// again and +2 to his blow a level of it).
    fn member_body(&self, m: usize) -> Template {
        let mut body = self.run.body(&self.run.army[m]);
        if self.run.is_leader(&self.run.army[m]) {
            // (Литейня проснулась: half of it)
            if let Some(lv) = self.standing("dok") {
                let half = if self.run.forge_awake { 2 } else { 1 };
                body.hp += body.hp * lv as i32 / 2 / half;
                body.bonus += 2 * lv as i32 / half;
            }
        }
        body
    }

    /// The Foundry's power left: the foundry's own (Heat: lean — 2 less), less what the standing buildings eat (a
    /// generator gives).
    pub fn power_free(&self) -> i32 {
        data::defense().power - if self.run.burdened(Burden::Lean) { 2 } else { 0 } - self.buildings.iter().filter(|b| !b.ruined).map(|b| self.power_of(&b.key)).sum::<i32>()
    }

    /// The power a building of `key` eats (a generator's, negative, it gives): Всё под током, the Inventor's way —
    /// the grid over the whole base drinks half of what a generator gives.
    pub fn power_of(&self, key: &str) -> i32 {
        let p = data::building(key).power;
        if p < 0 && self.way("w_current") {
            p / 2
        } else {
            p
        }
    }

    /// The buildings standing beside `u` (within a cell), of `key`.
    fn beside(&self, u: usize, key: &str) -> usize {
        self.buildings.iter().filter(|b| !b.ruined && b.key == key && b.unit != u && self.bt.units[b.unit].present() && self.bt.dist(b.unit, u) <= 1).count()
    }

    /// Whether a building of `key` may go at `(x, y)`: it fits there, the money, the Foundry's power.
    pub fn can_build(&self, key: &str, x: i32, y: i32) -> bool {
        self.fits(key, x, y) && self.run.money >= self.price(key) && (self.run.class != Class::Foundry || self.power_free() >= self.power_of(key))
    }

    /// Whether a building of `key` fits at `(x, y)`, the money and the power aside: the player's zone, room, a mine
    /// over a vein, the swarm's chambers grown from the hive (beside it or another chamber).
    fn fits(&self, key: &str, x: i32, y: i32) -> bool {
        let Some(def) = self.buildable().into_iter().find(|b| b.key == key) else { return false };
        // a leader's own: one at a time
        if def.leader.is_some() && self.buildings.iter().any(|b| !b.ruined && b.key == key) {
            return false;
        }
        let f = footprint(def.body.size);
        if self.over || x < 0 || x + f > ZONE || !self.bt.fits_building(def.body.size, x, y) {
            return false;
        }
        if def.mine && self.vein_at(x, y, f).is_none() {
            return false;
        }
        match self.run.class {
            Class::Foundry => true,
            Class::Swarm => self.buildings.iter().any(|b| {
                let u = &self.bt.units[b.unit];
                !b.ruined && u.present() && rect_dist(x, y, f, u.x, u.y, u.fp()) <= 1
            }),
        }
    }

    /// The trophies still on corpse `k` to take (scrap, a carcass — the game shows them).
    pub fn trophy(&self, k: usize) -> f32 {
        self.loot.get(k).copied().unwrap_or(0.0)
    }

    /// The vein under a building of footprint `f` at `(x, y)`, if one is there: its index in `veins`.
    pub fn vein_at(&self, x: i32, y: i32, f: i32) -> Option<usize> {
        self.veins.iter().position(|&(vx, vy, _)| vx >= x && vx < x + f && vy >= y && vy < y + f)
    }

    /// What building `b` is worth: its price and its levels' (as they cost now).
    fn worth_of(&self, b: usize) -> i32 {
        let bl = &self.buildings[b];
        let c = data::building(&bl.key).cost;
        let lv = bl.level as i32;
        self.building_price(c + c.max(10) * lv * (lv - 1) / 2)
    }

    /// What ruin `b` costs to build again: `restore` of its worth (in the lull's building shift — nothing).
    pub fn restore_price(&self, b: usize) -> i32 {
        if self.building_works() {
            return 0;
        }
        (self.worth_of(b) as f32 * data::defense().restore).round() as i32
    }

    /// Whether ruin `b` can be built again, the money aside: its cells free, the Foundry's power, a leader's own not
    /// standing elsewhere.
    pub fn restorable(&self, b: usize) -> bool {
        let Some(bl) = self.buildings.get(b) else { return false };
        // (Всё на запчасти: the ruins stay ruins)
        if b == 0 || !bl.ruined || self.over || self.way("w_scrap") {
            return false;
        }
        let def = data::building(&bl.key);
        if !self.allowed(&bl.key) || (def.leader.is_some() && self.buildings.iter().any(|o| !o.ruined && o.key == bl.key)) {
            return false;
        }
        if self.run.class == Class::Foundry && self.power_free() < self.power_of(&bl.key) {
            return false;
        }
        let u = &self.bt.units[bl.unit];
        self.bt.fits_building(def.body.size, u.x, u.y)
    }

    /// Building `b`'s body as it stands: its level's health (half again a level), Корни's growth.
    fn building_body(&self, b: usize) -> Template {
        let bl = &self.buildings[b];
        let base = data::building(&bl.key).body.clone();
        let mut body = base.clone();
        body.hp = base.hp + base.hp * (bl.level as i32 - 1) / 2 + base.hp * bl.grown as i32 / 10;
        // Пси-купол (the Hive Mind's summit): his spires hold the dome over the swarm beside them too
        if bl.key == "psi" && self.grown("mind_dome") {
            body.traits.push(Trait::Dome);
        }
        // the forks that are in the body: Мортира — a volley every other round over the area, not point-blank; Гарпун —
        // the most dangerous within 8 hauled to the tower; Шипы, Шипастый — who strikes it is hurt
        match self.fork_of(b) {
            "mortira" => {
                body.abilities.retain(|a| !matches!(a, Ability::PointBlank));
                body.abilities.push(Ability::Volley { every: 2, die: 6, bonus: bl.level as i32, dmg: Dmg::Blunt });
            }
            "garpun" => body.abilities.push(Ability::Harpoon { every: 3, range: 8 }),
            "shipy" | "shipastyy" => body.traits.push(Trait::Thorns { die: 6 }),
            _ => {}
        }
        body
    }

    /// Зов: the rounds the next wave would come sooner if called now, at most a wave's rounds (0 — it cannot be: a
    /// wave still coming on, or the next due anyway).
    pub fn call_gain(&self) -> u32 {
        // (a boss standing holds the next wave back: there is none to call)
        if self.over || !self.pending.is_empty() || self.lull.is_some() || self.lull_due || self.boss_standing() {
            return 0;
        }
        self.next_wave.saturating_sub(self.bt.round + 1).min(data::defense().wave_rounds)
    }

    /// Whether the leader has grown `key` (a step of its paths, growth.ron).
    pub fn grown(&self, key: &str) -> bool {
        self.run.growth.iter().any(|g| g == key)
    }

    /// Whether a boss's wave is on the field (it holds the next wave back, `boss_hold` rounds at most).
    pub fn boss_standing(&self) -> bool {
        self.waves.iter().any(|(n, _)| n.is_multiple_of(BOSS_EVERY))
    }

    /// What a building of `key` costs.
    pub fn price(&self, key: &str) -> i32 {
        self.building_price(data::building(key).cost)
    }

    /// What a building a level up costs (its price again for II, twice for III; in the lull's building shift — half,
    /// rounded up).
    pub fn upgrade_price(&self, b: usize) -> i32 {
        let bl = &self.buildings[b];
        let p = self.building_price(data::building(&bl.key).cost.max(10) * bl.level as i32);
        if self.building_works() {
            (p + 1) / 2
        } else {
            p
        }
    }

    /// A building's price as the leader and the burdens make it: the Architect builds a quarter cheaper; Heat: dear —
    /// `heat.dear` tenths of it.
    fn building_price(&self, c: i32) -> i32 {
        self.dear(if self.leader() == "zodchiy" { c * 3 / 4 } else { c })
    }

    /// Heat's dear on the base's prices: `heat.dear` tenths, the fraction dropped — a price under ten stays as it was
    /// (rounded up, a wall came 6 for 5, a mechanic 4 for 3: a fifth and a third dearer, not a tenth — the dearest
    /// burden by far). The trader's prices are the run's (`Run::price`).
    fn dear(&self, p: i32) -> i32 {
        if self.run.burdened(Burden::Dear) {
            p * data::defense().heat.dear as i32 / 10
        } else {
            p
        }
    }

    /// What the enemy pays — its fallen, their trophies, the waves called sooner (Heat: greed — `heat.greed` of it).
    /// What a wave pays as it comes and as it is broken stays: cut too, it pushed the swarm over at its first boss — a
    /// tenth less money cost it 4,5 waves, the most of all the burdens, and the Mother and the Mind 8.
    fn greed(&self, x: f32) -> f32 {
        if self.run.burdened(Burden::Greed) {
            x * data::defense().heat.greed
        } else {
            x
        }
    }

    /// The leadership the Foundry's army and its queue hold.
    fn lead_held(&self) -> u32 {
        let casting: u32 = self.buildings.iter().filter_map(|b| b.casting.as_ref()).map(|(k, _)| Run::lead_cost(&data::unit(k))).sum();
        self.run.lead_used() + casting + self.queue.iter().map(|k| Run::lead_cost(&data::unit(k))).sum::<u32>()
    }

    /// What casting a golem of `key` costs (Heat: dear — `heat.dear` tenths of it, the fraction dropped).
    pub fn cast_price(&self, key: &str) -> i32 {
        // (Город-крепость: twice)
        let twice = if self.way("w_citadel") { 2 } else { 1 };
        self.dear(twice * data::defense().cast_price * Run::lead_cost(&data::unit(key)) as i32)
    }

    /// Whether a golem of `key` can be queued: the Foundry, the money, the leadership.
    pub fn can_cast(&self, key: &str) -> bool {
        self.run.class == Class::Foundry
            && !self.over
            && (!data::defense().no_cast.iter().any(|k| k == self.leader()) || self.run.forge_awake)
            && CASTABLE.contains(&key)
            && self.run.money >= self.cast_price(key)
            && self.lead_held() + Run::lead_cost(&data::unit(key)) <= self.run.lead_cap()
    }

    /// Whether «В атаку!» can be ordered now.
    pub fn can_charge(&self) -> bool {
        !self.over && self.lull.is_none() && self.bt.round >= self.charge_ready
    }

    /// Whether the army is charging this coming round.
    pub fn charging(&self) -> bool {
        self.bt.round < self.charge_until
    }

    // ---------------------------------------------------------------- the lull

    /// The lull begins (a boss broken, the field clear): its shifts till dawn, the next act's sky drawn (the scouting
    /// shows it), the next wave a long breather after its dawn — the rounds wait for it.
    fn begin_lull(&mut self) {
        let r = data::defense();
        self.lull_due = false;
        self.pause = true;
        self.next_wave = self.bt.round + 1 + 3 * r.breather;
        let w = self.draw_weather();
        self.act_weather = Some(w);
        self.lull = Some(Lull { left: r.lull.shifts, ..Default::default() });
    }

    /// Dawn: the lull over, its finds not taken let go.
    fn dawn(&mut self) {
        self.lull = None;
        self.finds.clear();
        self.pause = false;
    }

    /// A faction's sky: Heat's storms — a thunderstorm, an earthquake or the night; else clear.
    fn draw_weather(&mut self) -> Weather {
        // a frontier's own sky, the whole defense long
        if let Some(w) = self.frontier().and_then(|f| f.sky) {
            return w;
        }
        if self.run.burdened(Burden::Storms) {
            [Weather::Storm, Weather::Quake, Weather::Night][self.rng.die(3) as usize - 1]
        } else {
            Weather::Clear
        }
    }

    /// Whether the lull's building shift is on: buildings pulled down for what they cost, levels up for half, ruins
    /// for nothing.
    pub fn building_works(&self) -> bool {
        self.lull.as_ref().is_some_and(|l| l.has(Shift::Build))
    }

    /// Whether the lull's workshop is open (the Foundry's: modules moved and melted, cores swapped).
    pub fn workshop_open(&self) -> bool {
        self.run.class == Class::Foundry && self.lull.as_ref().is_some_and(|l| l.has(Shift::Workshop))
    }

    /// Whether shift `s` can be taken now: the lull, a shift left, the deed not done yet — and something to do it with
    /// (a squad and an event for a sortie, a second road for the scouting, golems with modules or mutations for the
    /// workshop).
    pub fn can_shift(&self, s: Shift) -> bool {
        let Some(l) = &self.lull else { return false };
        if l.left == 0 || l.has(s) {
            return false;
        }
        match s {
            Shift::Sortie => self.squad_free() && !self.run.events_fit().is_empty(),
            Shift::Scout => self.second_road().is_some(),
            Shift::Workshop => match self.run.class {
                Class::Foundry => self.run.army.iter().any(|m| !m.mods.is_empty()) || self.run.army.iter().filter(|m| m.t.golem).count() >= 2,
                Class::Swarm => !self.run.mutations.is_empty() || !self.run.mutations_open().is_empty(),
            },
            _ => true,
        }
    }

    fn take_shift(&mut self, s: Shift) -> bool {
        if !self.can_shift(s) {
            return false;
        }
        let r = data::defense();
        match s {
            Shift::Sortie => {
                // the event the squad goes into: one of those that fit, a chain's next link weighing three
                let fit = self.run.events_fit();
                let total: usize = fit.iter().map(|&(_, w)| w).sum();
                let mut k = self.run.roll(total);
                let mut id = fit[0].0;
                for (i, w) in fit {
                    if k < w {
                        id = i;
                        break;
                    }
                    k -= w;
                }
                if let Some(l) = &mut self.lull {
                    l.sortie = Some(id);
                }
            }
            Shift::Scout => {
                let k = self.next_act();
                let planned = self.act_at(k);
                let alt = self.second_road().expect("can_shift: a second road");
                let near = self.act_weather.unwrap_or(Weather::Clear);
                let skies: Vec<Weather> = [Weather::Storm, Weather::Quake, Weather::Night].into_iter().filter(|w| *w != near).collect();
                let far = skies[self.rng.die(skies.len() as u32) as usize - 1];
                if let Some(l) = &mut self.lull {
                    l.roads = vec![Road { faction: planned, weather: near, rich: false }, Road { faction: alt, weather: far, rich: true }];
                    l.road = 0;
                }
            }
            Shift::Workshop => {
                // the molt: three of the leader's pool to take one of
                if self.run.class == Class::Swarm {
                    self.finds = self.run.find(3, false);
                }
            }
            Shift::Night => {
                let mut shop = self.run.night_shop(r.lull.night_arts);
                if self.run.burdened(Burden::Scarce) {
                    shop.offers.pop();
                }
                self.shop = Some(shop);
                self.trader_until = self.bt.round + r.trader_rounds;
            }
            Shift::Rest => self.rest(),
            Shift::Build => {}
        }
        if let Some(l) = &mut self.lull {
            l.left -= 1;
            l.taken.push(s);
        }
        true
    }

    /// The next act (five waves each): the first no wave of which has come yet (a boss held the next wave back not
    /// long enough — the act after it has begun before the lull: the scouting looks one act on).
    fn next_act(&self) -> usize {
        (self.wave as usize).div_ceil(BOSS_EVERY as usize)
    }

    /// Act `k`'s faction: the run's order, round and round (as `faction_of` makes it).
    fn act_at(&self, k: usize) -> String {
        let a = &self.run.acts;
        if k < a.len() {
            a[k].clone()
        } else if a.len() >= 3 {
            a[a.len() - 3 + (k - a.len()) % 3].clone()
        } else {
            a[k % a.len()].clone()
        }
    }

    /// The road the scouting finds besides the one planned: a faction neither planned nor just fought (the next in the
    /// run's order first) — none if every act is one faction (the tools).
    fn second_road(&self) -> Option<String> {
        let k = self.next_act();
        let planned = self.act_at(k);
        let last = k.checked_sub(1).map(|j| self.act_at(j));
        let ok = |f: &String| *f != planned && Some(f) != last.as_ref();
        (k + 1..k + 3).map(|j| self.act_at(j)).find(ok).or_else(|| data::rules().factions.iter().map(|f| f.key.clone()).find(ok))
    }

    /// The scouting's road `i` taken: the next act its faction (swapped with its place in the run's order), its sky,
    /// its pay; the next wave's plan drawn again for it.
    fn take_road(&mut self, i: usize) -> bool {
        let Some(road) = self.lull.as_ref().and_then(|l| l.roads.get(i)).cloned() else { return false };
        let k = self.next_act();
        self.faction_of((k as u32 + 3) * BOSS_EVERY);
        if self.run.acts[k] != road.faction {
            match (k + 1..self.run.acts.len()).find(|&j| self.run.acts[j] == road.faction) {
                Some(j) => self.run.acts.swap(k, j),
                None => self.run.acts[k] = road.faction.clone(),
            }
        }
        self.act_weather = Some(road.weather);
        self.rich.retain(|&a| a != k);
        if road.rich {
            self.rich.push(k);
        }
        // the next wave's plan drawn again for its road, if it opens the act
        if self.wave as usize == k * BOSS_EVERY as usize {
            self.next_design = self.draw_design(self.wave + 1);
        }
        if let Some(l) = &mut self.lull {
            l.road = i;
        }
        true
    }

    /// Отдых: the base mended whole, the army's wounded whole; the broken out, the swarm hatched to its limit.
    fn rest(&mut self) {
        for u in 0..self.bt.units.len() {
            let v = &self.bt.units[u];
            if v.side == 0 && v.present() {
                let hp = v.t.hp;
                self.bt.mend(u, u, hp);
            }
        }
        self.rest_army();
    }

    /// The broken golems and a fallen leader out now; the swarm hatched to its limit.
    fn rest_army(&mut self) {
        let due: Vec<usize> = std::mem::take(&mut self.returning).into_iter().map(|r| r.0).collect();
        let round = self.bt.round;
        for m in due {
            if self.come_out(m).is_none() {
                self.returning.push((m, round + 1));
            }
        }
        if self.run.class == Class::Swarm {
            let limit = self.run.limit();
            for _ in 0..limit {
                if self.swarm_points() >= limit || self.hatch_one().is_none() {
                    break;
                }
            }
        }
    }

    /// Whether building `b` can be pulled down now: the lull's building shift, not the core.
    pub fn can_demolish(&self, b: usize) -> bool {
        self.building_works() && b > 0 && b < self.buildings.len()
    }

    /// What pulling building `b` down gives back: all that was paid for it (a ruin — nothing).
    pub fn demolish_back(&self, b: usize) -> i32 {
        self.buildings.get(b).map_or(0, |bl| if bl.ruined { 0 } else { bl.paid })
    }

    fn demolish(&mut self, b: usize) -> bool {
        if !self.can_demolish(b) {
            return false;
        }
        let back = self.demolish_back(b);
        let bl = self.buildings.remove(b);
        self.bt.withdraw(bl.unit);
        self.seen[bl.unit] = false;
        // the golem being cast goes back to the head of the queue
        if let Some((k, _)) = bl.casting {
            self.queue.insert(0, k);
        }
        self.run.money += back;
        if bl.key == "dok" {
            self.refit_all();
        }
        true
    }

    /// The molt (the swarm's workshop): a mutation digested — given back whole, a graft on it too, its biomass back;
    /// one a lull.
    fn digest(&mut self, key: &str) -> bool {
        let Some(l) = &self.lull else { return false };
        if self.run.class != Class::Swarm || !l.has(Shift::Workshop) || l.digested {
            return false;
        }
        let lv = self.run.mutation_level(key);
        if lv == 0 {
            return false;
        }
        let graft = self.run.graft_on(key).map(|g| g.key.clone());
        let back = lv as i32 + i32::from(graft.is_some());
        self.run.mutations.retain(|(k, _)| k != key && Some(k) != graft.as_ref());
        self.pay((DIGEST * back) as f32, Src::Lull);
        if let Some(l) = &mut self.lull {
            l.digested = true;
        }
        self.refit_all();
        true
    }

    /// A find of `finds` taken (a golem of it out of the core); an index past them lets them go.
    fn take(&mut self, i: usize, to: Option<&Target>) -> bool {
        if self.finds.is_empty() {
            return false;
        }
        let Some(o) = self.finds.get(i).cloned() else {
            self.finds.clear();
            return true;
        };
        let before = self.run.army.len();
        if !self.run.take_find(&o, to) {
            return false;
        }
        self.finds.clear();
        let core = self.core();
        for m in before..self.run.army.len() {
            self.come_out_or_wait(m, core);
        }
        self.refit_all();
        true
    }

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
    fn swarm_bodies(&self) -> Vec<usize> {
        let osob = data::osob().name;
        (0..self.bt.units.len())
            .filter(|&u| {
                let v = &self.bt.units[u];
                v.side == 0 && v.present() && self.member_of[u].is_none() && v.t.is_army() && v.t.name == osob
            })
            .collect()
    }

    /// Whether there is anyone to send out at all.
    fn squad_free(&self) -> bool {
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
    fn squad_units(&self, golems: &[usize], brood: u8) -> Vec<usize> {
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

    fn sortie(&mut self, option: usize, golems: &[usize], brood: u8) -> bool {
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
    fn effect(&mut self, e: &Effect, out: &mut EventOut, squad: &mut Vec<usize>) {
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
    fn pick_golem(&self, squad: &[usize]) -> Option<usize> {
        let golem = |u: usize| self.bt.units[u].present() && self.member_of[u].is_some_and(|m| !self.run.is_leader(&self.run.army[m]));
        squad.iter().copied().find(|&u| golem(u)).or_else(|| (0..self.bt.units.len()).find(|&u| golem(u)))
    }

    /// `k` bodies of the swarm gone off the field (of the squad first): how many.
    fn lose_bodies(&mut self, k: usize, squad: &mut Vec<usize>) -> u32 {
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
    fn lose_golem(&mut self, u: usize) {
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

    // ---------------------------------------------------------------- orders

    /// An order given before the next round; false (and nothing done) if it cannot be.
    pub fn order(&mut self, o: Order) -> bool {
        let ok = match &o {
            Order::Build { key, x, y } => self.build(key, *x, *y),
            Order::Upgrade { b } => self.upgrade(*b),
            Order::Fork { b, f } => self.take_fork(*b, *f),
            Order::Cast { key } => {
                if self.can_cast(key) {
                    self.run.money -= self.cast_price(key);
                    self.queue.push(key.clone());
                    true
                } else {
                    false
                }
            }
            Order::Buy { i, to } => self.buy(*i, to.as_ref()),
            Order::BuyArtifact { i } => {
                let Some(mut shop) = self.shop.take() else { return false };
                let ok = self.run.buy_artifact(&mut shop, *i);
                self.shop = Some(shop);
                if ok {
                    self.refit_all();
                }
                ok
            }
            Order::Reroll => {
                let Some(mut shop) = self.shop.take() else { return false };
                let ok = self.run.reroll(&mut shop);
                self.shop = Some(shop);
                ok
            }
            Order::Grow { key } => {
                if !self.growth.contains(key) {
                    return false;
                }
                let before = self.run.army.len();
                self.run.grow(key);
                self.growth.clear();
                // Пси-купол: the spires standing take it up at once
                if key == "mind_dome" {
                    for b in 0..self.buildings.len() {
                        let u = self.buildings[b].unit;
                        if self.buildings[b].key == "psi" && !self.buildings[b].ruined && !self.bt.units[u].t.has(Trait::Dome) {
                            self.bt.units[u].t.traits.push(Trait::Dome);
                        }
                    }
                }
                // a sortie's growth on top of the boss's: offered next
                if self.grow_more > 0 {
                    self.grow_more -= 1;
                    self.growth = self.run.growth_offer();
                }
                self.refit_all();
                let core = self.core();
                for m in before..self.run.army.len() {
                    self.come_out_or_wait(m, core);
                }
                true
            }
            Order::Charge => {
                if self.can_charge() {
                    let r = data::defense();
                    self.charge_until = self.bt.round + r.charge_rounds;
                    self.charge_ready = self.bt.round + r.charge_every;
                    true
                } else {
                    false
                }
            }
            Order::Call => {
                let gain = self.call_gain();
                if gain > 0 {
                    self.next_wave = self.bt.round + 1;
                    let pay = self.greed(gain as f32 * data::defense().call_pay);
                    self.pay(pay, Src::Call);
                    self.stats.called += 1;
                    true
                } else {
                    false
                }
            }
            Order::Restore { b } => self.restore(*b),
            Order::Shift { s } => self.take_shift(*s),
            Order::Road { i } => self.take_road(*i),
            Order::Sortie { option, golems, brood } => self.sortie(*option, golems, *brood),
            Order::Take { i, to } => self.take(*i, to.as_ref()),
            Order::Demolish { b } => self.demolish(*b),
            Order::MoveModule { from, j, to } => {
                let ok = self.workshop_open() && self.run.move_module(*from, *j, *to);
                if ok {
                    self.refit_all();
                }
                ok
            }
            Order::Melt { from, j, to, k } => {
                let ok = self.workshop_open() && self.run.melt(*from, *j, *to, *k);
                if ok {
                    self.refit_all();
                }
                ok
            }
            Order::SwapCores { a, b } => {
                let ok = self.workshop_open() && self.run.swap_cores(*a, *b);
                if ok {
                    self.refit_all();
                }
                ok
            }
            Order::Digest { key } => self.digest(key),
            Order::Dawn => {
                let ok = self.lull.is_some();
                if ok {
                    self.dawn();
                }
                ok
            }
        };
        if ok {
            self.orders.push((self.bt.round, o));
        }
        ok
    }

    fn build(&mut self, key: &str, x: i32, y: i32) -> bool {
        if !self.can_build(key, x, y) {
            return false;
        }
        let price = self.price(key);
        if !self.put(key, x, y, price) {
            return false;
        }
        self.run.money -= price;
        self.stats.built += 1;
        true
    }

    /// A building of `key` put at `(x, y)` (where it fits), `paid` for.
    fn put(&mut self, key: &str, x: i32, y: i32, paid: i32) -> bool {
        let def = data::building(key);
        let Some(u) = self.bt.arrive(0, def.body.clone(), x, y, 0) else { return false };
        self.buildings.push(Building { key: key.to_string(), unit: u, level: 1, casting: None, fired: false, ruined: false, grown: 0, paid, laid: 0, fork: 0, fed: 0, forged: 0.0 });
        self.track();
        if key == "psi" {
            self.deeds.spires += 1;
        }
        if key == "dok" {
            self.refit_all();
        }
        true
    }

    /// The frontier defended (none: the open field).
    pub fn frontier(&self) -> Option<&'static Frontier> {
        data::frontier(&self.front)
    }

    /// Наследие (DEFENSE.md, «Наследие»): what this defense leaves to the next of its leader. The swarm — a strain:
    /// the mutation it took first, it lived with it longest (a graft, which needs its mutation under it, never). The
    /// Foundry — a blueprint: its best module (the highest level; of those, the first golem's first), not a core, not
    /// a leader's own.
    pub fn legacy(&self) -> Option<String> {
        match self.run.class {
            Class::Swarm => self.run.mutations.iter().map(|(k, _)| k).find(|k| data::mutation(k).is_some_and(|m| m.on.is_none())).cloned(),
            Class::Foundry => {
                let own = |k: &str| data::finds().modules.iter().any(|f| f.key == k && (f.core || f.leader.is_some()));
                let mut best: Option<(u8, &String)> = None;
                for m in &self.run.army {
                    for (j, k) in m.mods.iter().enumerate() {
                        if !own(k) && best.is_none_or(|(lv, _)| m.level(j) > lv) {
                            best = Some((m.level(j), k));
                        }
                    }
                }
                best.map(|(_, k)| k.clone())
            }
        }
    }

    /// The defense begun with a legacy of its leader's (`legacy` of one before): the swarm born with the strain, the
    /// leader golem — else the first golem it fits — with the blueprint, at the first level. False where it does not
    /// fit (then nothing changes).
    pub fn inherit(&mut self, key: &str) -> bool {
        let find = match self.run.class {
            Class::Swarm => Find::Mutation(key.to_string()),
            Class::Foundry => Find::Module(key.to_string()),
        };
        let o = Offer { key: key.to_string(), units: vec![], price: 0, find };
        let targets = self.run.targets(&o);
        let leader = targets.iter().find(|t| matches!(t, Target::Member(i) if self.run.is_leader(&self.run.army[*i]))).cloned();
        let Some(to) = leader.or_else(|| targets.first().cloned()) else { return false };
        if !self.run.take_find(&o, Some(&to)) {
            return false;
        }
        self.refit_all();
        true
    }

    /// Уклад (ways.ron; docs/DEFENSE.md, «Испытания героев и уклады»): the hero's way taken before the first wave —
    /// the summits it brings, the rules it sets; false if it is not the hero's or the defense has begun.
    pub fn take_way(&mut self, key: &str) -> bool {
        let Some(w) = data::way(key) else { return false };
        if w.leader != self.leader() || self.wave > 0 || !self.run.way.is_empty() {
            return false;
        }
        self.run.way = key.to_string();
        for g in &w.grow {
            self.run.grow(g);
        }
        match key {
            "w_forge" => self.run.forge_awake = true,
            // Последний из рода: the Colossus a rank up
            "w_last" => {
                if let Some(m) = self.run.army.iter().position(|m| self.run.is_leader(m)) {
                    rank_up(&mut self.run.army[m].t);
                }
            }
            "w_sated" => self.bt.stunted[0] = true,
            "w_yard" => self.bt.yard[0] = true,
            _ => {}
        }
        // the bodies the summits bring out (a mason), the leader's body anew
        let (army, idx) = self.run.fighters();
        let have: Vec<usize> = self.member_of.iter().flatten().copied().collect();
        for (j, t) in army.iter().enumerate() {
            if !have.contains(&idx[j]) {
                let at = self.core();
                let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
                if let Some(u) = self.bt.arrive(0, t.clone(), x + f, y + f / 2, 6) {
                    self.track();
                    self.member_of[u] = Some(idx[j]);
                }
            }
        }
        self.refit_all();
        true
    }

    /// Whether a building of `key` may stand in this defense at all: its class's, not shut by the way, opened.
    pub fn allowed(&self, key: &str) -> bool {
        self.buildable().iter().any(|b| b.key == key)
    }

    /// Whether the defense goes by way `key`.
    fn way(&self, key: &str) -> bool {
        self.run.way == key
    }

    /// A trial (ways.ron): how much of its deed this defense has done, and how much it needs.
    pub fn trial(&self, w: &data::Way) -> (u32, u32) {
        let t = &self.bt.tally[0];
        let held = self.broken >= HOLD;
        match w.deed {
            Deed::LeaderKills => (self.deeds.leader_kills, w.n),
            Deed::LeaderStreak => (self.deeds.best_streak.max(self.deeds.streak), w.n),
            Deed::BuildingKills => (t.building_kills, w.n),
            Deed::Raised => (self.run.raised, w.n),
            // (the buildings lost; held — or as many as needed are not enough)
            Deed::LostHeld => (if held { self.stats.lost_buildings } else { self.stats.lost_buildings.min(w.n.saturating_sub(1)) }, w.n),
            Deed::WallDamage => (self.deeds.wall_damage, w.n),
            Deed::Restored => (self.stats.restored, w.n),
            Deed::Hatched => (self.stats.hatched, w.n),
            Deed::Muddled => (t.muddled, w.n),
            Deed::SpireHeld => (u32::from(self.deeds.dome), 1),
            Deed::Meals => (t.meals, w.n),
            Deed::ThirdStage => (u32::from(self.deeds.third), 1),
            Deed::Infected => (t.infected, w.n),
            Deed::PlagueLarvae => (t.plague_larvae, w.n),
        }
    }

    /// The hero's ways whose trials this defense has met.
    pub fn trials_met(&self) -> Vec<&'static str> {
        data::ways_of(self.leader()).into_iter().filter(|w| {
            let (have, need) = self.trial(w);
            have >= need
        }).map(|w| w.key.as_str()).collect()
    }

    fn upgrade(&mut self, b: usize) -> bool {
        if b >= self.buildings.len() || self.buildings[b].ruined || self.buildings[b].level >= MAX_LEVEL || self.over {
            return false;
        }
        let price = self.upgrade_price(b);
        if self.run.money < price {
            return false;
        }
        self.run.money -= price;
        self.buildings[b].paid += price;
        self.buildings[b].level += 1;
        let body = self.building_body(b);
        let u = self.buildings[b].unit;
        self.bt.refit(u, body);
        if self.buildings[b].key == "dok" {
            self.refit_all();
        }
        true
    }

    /// Развилка: building `b` from I to II, its way `f` taken (for the price of a level).
    fn take_fork(&mut self, b: usize, f: u8) -> bool {
        let ok = b < self.buildings.len() && self.buildings[b].level == 1 && (1..=2).contains(&f) && data::building(&self.buildings[b].key).forks.len() == 2;
        if !ok || !self.upgrade(b) {
            return false;
        }
        self.buildings[b].fork = f;
        let body = self.building_body(b);
        let u = self.buildings[b].unit;
        self.bt.refit(u, body);
        true
    }

    /// The way building `b` took at level II (its key in `forks`; empty — none).
    pub fn fork_of(&self, b: usize) -> &'static str {
        let bl = &self.buildings[b];
        match bl.fork {
            0 => "",
            f => data::building(&bl.key).forks.get(f as usize - 1).map_or("", |s| s.as_str()),
        }
    }

    /// Whether a standing building `b` took fork `key`.
    fn forked(&self, b: usize, key: &str) -> bool {
        !self.buildings[b].ruined && self.fork_of(b) == key
    }

    /// Whether a building that took fork `key` stands.
    fn any_fork(&self, key: &str) -> bool {
        (0..self.buildings.len()).any(|b| self.forked(b, key) && self.bt.units[self.buildings[b].unit].present())
    }

    /// Ruin `b` built again where it stood: at its level, whole, for `restore` of its worth.
    fn restore(&mut self, b: usize) -> bool {
        self.restore_with(b, false)
    }

    /// A ruin built again — for nothing (`free`: Артель мастеров) or for its price.
    fn restore_with(&mut self, b: usize, free: bool) -> bool {
        if !self.restorable(b) {
            return false;
        }
        let price = if free { 0 } else { self.restore_price(b) };
        if self.run.money < price {
            return false;
        }
        let (x, y) = (self.bt.units[self.buildings[b].unit].x, self.bt.units[self.buildings[b].unit].y);
        let body = self.building_body(b);
        let Some(u) = self.bt.arrive(0, body, x, y, 0) else { return false };
        self.run.money -= price;
        let bl = &mut self.buildings[b];
        bl.paid += price;
        bl.unit = u;
        bl.ruined = false;
        bl.fired = false;
        bl.casting = None;
        self.stats.restored += 1;
        self.track();
        if self.buildings[b].key == "dok" {
            self.refit_all();
        }
        true
    }

    fn buy(&mut self, i: usize, to: Option<&Target>) -> bool {
        let Some(mut shop) = self.shop.take() else { return false };
        let Some((o, sold)) = shop.offers.get(i).cloned() else {
            self.shop = Some(shop);
            return false;
        };
        let ok = match (&o.find, self.run.class) {
            // a clutch of the swarm: the bodies hatch at once (past the limit — the hive takes them in later)
            (Find::Units, Class::Swarm) => {
                if sold || self.run.money < o.price {
                    false
                } else {
                    self.run.money -= o.price;
                    shop.offers[i].1 = true;
                    for _ in 0..o.units.len() {
                        if self.hatch_one().is_none() {
                            self.owed += 1;
                        }
                    }
                    true
                }
            }
            (Find::Units, Class::Foundry) => {
                let lead: u32 = o.units.iter().map(Run::lead_cost).sum();
                if self.lead_held() + lead > self.run.lead_cap() {
                    false
                } else {
                    let before = self.run.army.len();
                    let ok = self.run.buy_offer(&mut shop, i, None);
                    let core = self.core();
                    for m in before..self.run.army.len() {
                        self.come_out_or_wait(m, core);
                    }
                    ok
                }
            }
            _ => {
                let ok = self.run.buy_offer(&mut shop, i, to);
                if ok {
                    self.refit_all();
                }
                ok
            }
        };
        self.shop = Some(shop);
        ok
    }

    /// Every body of the player's army made again as the run has it now (a module, a mutation, an artifact, a growth).
    fn refit_all(&mut self) {
        self.body = None;
        let body = self.swarm_body();
        let osob = data::osob().name;
        for u in 0..self.bt.units.len() {
            if self.bt.units[u].side != 0 || !self.bt.units[u].present() || self.bt.units[u].t.has(Trait::Building) {
                continue;
            }
            if let Some(m) = self.member_of.get(u).copied().flatten() {
                let t = self.member_body(m);
                self.bt.refit(u, t);
            } else if self.run.class == Class::Swarm && self.bt.units[u].t.name == osob && self.bt.units[u].t.is_army() {
                // a body of the swarm, not a ghost of the mirage in its likeness: made whole, a ghost would be a body
                // for nothing (and with the mirage of its own, twins of twins every wave)
                self.bt.refit(u, body.clone());
            }
        }
    }

    /// The swarm's body as it hatches now.
    fn swarm_body(&mut self) -> Template {
        if self.body.is_none() {
            let m = Member { id: u32::MAX, t: data::osob(), broken: false, mods: vec![], levels: vec![], core: String::new() };
            let mut body = self.run.body(&m);
            body.hp += self.feast;
            self.body = Some(body);
        }
        self.body.clone().unwrap()
    }

    /// The bodies put on the field since the last look get their slot in `member_of` and `seen`.
    fn track(&mut self) {
        let n = self.bt.units.len();
        self.member_of.resize(n, None);
        self.worth.resize(n, 0.0);
        self.loot.resize(n, 0.0);
        self.fell.resize(n, 0);
        self.ash.resize(n, false);
        while self.seen.len() < n {
            let u = self.seen.len();
            self.seen.push(self.bt.units[u].present());
        }
    }

    /// Member `m` comes out of the core (cast, bought, back from the repair) — or out of `at`.
    fn come_out_at(&mut self, m: usize, at: usize) -> Option<usize> {
        let kept = self.kept.filter(|k| k.0 == m);
        if kept.is_some() {
            // the Devourer comes back out of the hive fed
            self.run.fed = true;
        }
        let body = self.member_body(m);
        let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
        let u = self.bt.arrive(0, body, x + f, y + f / 2, 6)?;
        self.track();
        self.member_of[u] = Some(m);
        self.run.army[m].broken = false;
        // …and with the growth of the battle going on
        if let Some((_, growth, meals)) = kept {
            self.kept = None;
            let v = &mut self.bt.units[u];
            for _ in 0..growth {
                let gain = v.t.hp / 2;
                v.t.hp += gain;
                v.hp += gain;
            }
            v.growth = growth;
            v.meals = meals;
        }
        Some(u)
    }

    fn come_out(&mut self, m: usize) -> Option<usize> {
        let core = self.core();
        self.come_out_at(m, core)
    }

    /// Member `m` out of `at` now — or, with no room there, it waits and comes out of the core as soon as there is.
    fn come_out_or_wait(&mut self, m: usize, at: usize) -> Option<usize> {
        let u = self.come_out_at(m, at);
        if u.is_none() {
            self.run.army[m].broken = true;
            self.returning.push((m, self.bt.round + 1));
        }
        u
    }

    /// What clutch or Mother's incubator `b` lays a round (none for another building, a ruin): a clutch its level,
    /// one more beside a clutch, the incubators' levels beside it, one more beside a root-eater (Сытая кладка); an
    /// incubator its level.
    pub fn lay_rate(&self, b: usize) -> Option<u32> {
        let bl = self.buildings.get(b)?;
        if bl.ruined || !self.bt.units[bl.unit].present() {
            return None;
        }
        match bl.key.as_str() {
            "kladka" => {
                let rate = bl.level as u32 + u32::from(self.beside(bl.unit, "kladka") > 0) + self.beside_levels(bl.unit, "inkubator") + u32::from(self.beside(bl.unit, "korneed") > 0);
                // Скороспелки lay twice as often, Тяжёлая кладка half as often; the Mother's Кладка в падали and the
                // Plague's Чумной двор — half
                let rate = if self.way("w_carrion") || self.way("w_yard") { rate.div_ceil(2) } else { rate };
                Some(match self.fork_of(b) {
                    "skoro" => 2 * rate,
                    "tyazh" => rate.div_ceil(2),
                    _ => rate,
                })
            }
            "inkubator" => Some(bl.level as u32),
            _ => None,
        }
    }

    /// Запас яиц: what clutch `b` has left to lay till a wave is broken — a wave's rounds of its rate, less what it laid.
    pub fn eggs_left(&self, b: usize) -> Option<u32> {
        Some((self.lay_rate(b)? * data::defense().wave_rounds).saturating_sub(self.buildings[b].laid))
    }

    /// One body of the swarm hatched: at the nest nearest the enemy, else at the hive.
    fn hatch_one(&mut self) -> Option<usize> {
        let at = self
            .buildings
            .iter()
            .filter(|b| !b.ruined && b.key == "gnezdo" && self.bt.units[b.unit].present())
            .max_by_key(|b| (self.bt.units[b.unit].x, b.unit))
            .map(|b| b.unit)
            .unwrap_or(self.core());
        self.hatch_at(at)
    }

    /// One body of the swarm hatched where `hatch_one` hatches, of kind `kind` (a clutch's fork).
    fn hatch_one_as(&mut self, kind: Brood) -> Option<usize> {
        if kind == Brood::Body {
            return self.hatch_one();
        }
        let at = self
            .buildings
            .iter()
            .filter(|b| !b.ruined && b.key == "gnezdo" && self.bt.units[b.unit].present())
            .max_by_key(|b| (self.bt.units[b.unit].x, b.unit))
            .map(|b| b.unit)
            .unwrap_or(self.core());
        let body = self.brood(kind);
        let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
        let u = self.bt.arrive(0, body, x + f, y + f / 2, 5)?;
        self.track();
        self.stats.hatched += 1;
        Some(u)
    }

    /// A body of the swarm of kind `kind`: its body, a larva (a worker — none of the swarm's mutations), a rank up.
    fn brood(&mut self, kind: Brood) -> Template {
        match kind {
            Brood::Body => self.swarm_body(),
            Brood::Larva => {
                let mut t = data::rabochaya();
                t.name = "Личинка".into();
                t
            }
            Brood::Big => {
                let mut t = self.swarm_body();
                rank_up(&mut t);
                t
            }
        }
    }

    /// Bodies of the swarm hatched round `(x, y)` (a nest's fork: under the ground behind the enemy, round one at it),
    /// under the limit; how many came out.
    fn hatch_round(&mut self, n: u32, x: i32, y: i32) -> u32 {
        let mut out = 0;
        for _ in 0..n {
            if self.swarm_points() >= self.run.limit() {
                break;
            }
            let body = self.swarm_body();
            if self.bt.arrive(0, body, x, y, 3).is_none() {
                break;
            }
            out += 1;
        }
        self.track();
        self.stats.hatched += out;
        out
    }

    fn hatch_at(&mut self, at: usize) -> Option<usize> {
        let body = self.swarm_body();
        let (x, y, f) = (self.bt.units[at].x, self.bt.units[at].y, self.bt.units[at].fp());
        let u = self.bt.arrive(0, body, x + f, y + f / 2, 5)?;
        self.track();
        self.stats.hatched += 1;
        Some(u)
    }

    /// The swarm's points on the field now (its leader is free).
    fn swarm_points(&self) -> u32 {
        self.bt.points_of(0)
    }

    // ---------------------------------------------------------------- the round

    /// One round of the defense: a wave if it is due, the base makes the army and does its deeds, the battle's round,
    /// then the fallen are counted. False once the core has fallen.
    pub fn step(&mut self) -> bool {
        if self.over {
            return false;
        }
        // the lull is over as the rounds go on again (its shifts not taken are lost)
        if self.lull.is_some() {
            self.dawn();
        }
        let round = self.bt.round + 1;
        // a wave still waiting to come on holds the next back; a boss broken — every next till the lull (those on the
        // field are broken first)
        if round >= self.next_wave && self.pending.is_empty() && !self.lull_due {
            self.send_wave();
            // the forks once a wave ready again: Подкоп, Засада, Аккумулятор, the spare parts' mechanic
            for b in 1..self.buildings.len() {
                if matches!(self.fork_of(b), "podkop" | "zasada" | "akkum" | "zapchasti") {
                    self.buildings[b].fired = false;
                }
            }
        }
        // Завал: the rubble crumbles away
        let gone: Vec<usize> = self.rubble.iter().filter(|r| r.1 <= round).map(|r| r.0).collect();
        self.rubble.retain(|r| r.1 > round);
        for k in gone {
            self.bt.withdraw(k);
        }
        if self.shop.is_some() && round > self.trader_until {
            self.shop = None;
        }
        self.bring_on();
        self.produce();
        self.deeds();
        // the army waits at its line while a wave comes on and when there is no one to fight; a wave that stands
        // off (shooters, a leader behind his men) it goes out after — and with an older wave still on the field it
        // does not go back to its line for the new one
        self.bt.charge = self.charging();
        self.bt.holding = !self.bt.charge && (self.waves.is_empty() || (self.waves.len() == 1 && round < self.wave_at + data::defense().hold_rounds));
        // the swarm's limit holds the larvae out of the enemy's bodies too
        self.bt.cap[0] = (self.run.class == Class::Swarm).then(|| self.run.limit());
        // with no wave on the field there is nothing to eat: the Devourer does not starve between battles
        if self.waves.is_empty() {
            self.feed();
        }
        self.bt.step();
        self.track();
        self.after_round();
        !self.over
    }

    /// The next wave: its number's strength on the class's curve, its act's faction, a boss every fifth.
    fn send_wave(&mut self) {
        let r = data::defense();
        self.wave += 1;
        let n = self.wave;
        let kind = match n % BOSS_EVERY {
            0 => Kind::Boss,
            ELITE_AT => Kind::Elite,
            _ => Kind::Fight,
        };
        // five waves a faction, round and round the run's order
        let act = ((n - 1) / BOSS_EVERY) as usize;
        while self.run.acts.len() <= act {
            let k = self.run.acts[self.run.acts.len() - 3].clone();
            self.run.acts.push(k);
        }
        let budget = self.budget(n, kind) * r.wave_scale.get(class_key(self.run.class)).and_then(|m| m.get(&self.run.acts[act])).copied().unwrap_or(1.0);
        // Heat: storms — every faction comes under a sky: a thunderstorm, an earthquake or the night
        // (the scouted road's, drawn as the lull began)
        if (n - 1).is_multiple_of(BOSS_EVERY) {
            let w = match self.act_weather.take() {
                Some(w) => w,
                None => self.draw_weather(),
            };
            self.bt.set_weather(w);
        }
        // its plan, drawn ahead; the next one's now
        let key = self.run.acts[act].clone();
        let design: Option<data::WavePlan> =
            self.next_design.take().and_then(|k| r.plans.get(&key).and_then(|v| v.iter().find(|p| p.key == k)).cloned());
        self.design = design.as_ref().map(|p| p.key.clone());
        self.next_design = self.draw_design(n + 1);
        // the faction's later fighters join its waves from their circle on (a circle — the factions once round; the
        // siege's ram from the first)
        let circle = act as u32 / 3 + 1;
        let early = design.as_ref().is_some_and(|p| p.tier);
        let more: Vec<(Template, u32, u32)> = r
            .tiers
            .get(&key)
            .map(|v| v.iter().filter(|t| early || circle >= t.circle).map(|t| (data::unit(&t.unit), t.weight, t.steps)).collect())
            .unwrap_or_default();
        let bias = design.as_ref().map(|p| p.bias.clone()).unwrap_or_default();
        let won = self.run.fight;
        self.run.fight = n - 1;
        let mut army = self.run.wave_army_with(kind, budget, &more, &bias);
        self.run.fight = won;
        // an elite wave has a face (Heat: twin — two); a tyrant boss's wave one of its own
        let mut faces = vec![];
        if kind == Kind::Elite || (kind == Kind::Boss && self.run.burdened(Burden::Tyrant)) {
            faces.push(Affix::ALL[self.rng.die(Affix::ALL.len() as u32) as usize - 1]);
        }
        if kind == Kind::Elite && self.run.burdened(Burden::Twin) {
            let rest: Vec<Affix> = Affix::ALL.into_iter().filter(|a| !faces.contains(a)).collect();
            faces.push(rest[self.rng.die(rest.len() as u32) as usize - 1]);
        }
        for t in &mut army {
            for a in &faces {
                a.apply(t);
            }
        }
        self.faces = faces;
        // too many for the field: every other body goes, the rest twice as strong — a rank up, as many as it takes
        let mut rank = 0;
        while army.len() > r.wave_cap {
            let mut i = 0;
            army.retain(|t| {
                i += 1;
                t.has(Trait::Boss) || i % 2 == 1
            });
            for t in &mut army {
                rank_up(t);
            }
            rank += 1;
        }
        self.rank = rank;
        self.ranks.push((n, rank));
        if let Some(p) = design.as_ref().filter(|p| p.front > 0) {
            let y0 = self.design_rng.die((H - p.front + 1).max(1) as u32) as i32 - 1;
            // a frontier's rock at the edge: the wedge comes at the nearest band of open rows (it waited for ever)
            let land = self.bt.land();
            let open = |y0: i32| (y0..y0 + p.front).filter(|&y| land[(y * crate::battle::W + crate::battle::W - 1) as usize] != crate::battle::ROCK).count();
            let last = (H - p.front).max(0);
            let y0 = if open(y0) == p.front as usize {
                y0
            } else {
                (0..=last).max_by_key(|&y| (open(y), std::cmp::Reverse((y - y0).abs()))).unwrap_or(y0)
            };
            self.bands.push((n, y0, p.front));
        }
        // Выслуга, Матёрость: those that got away from the faction's last waves come back, each at the head of a
        // squad — spread over the wave, at most a share of it
        let head = match key.as_str() {
            "order" => Some(Trait::Sergeant),
            "thicket" => Some(Trait::Alpha),
            _ => None,
        };
        let vets = self.veterans.remove(&key).unwrap_or(0) as usize;
        if let Some(h) = head {
            let can: Vec<usize> = (0..army.len()).filter(|&i| !army[i].has(Trait::Boss)).collect();
            let planned = design.as_ref().map_or(0, |p| p.heads as usize);
            let k = (vets.min((army.len() as f32 * r.veterans) as usize) + planned).min(can.len());
            for j in 0..k {
                army[can[j * can.len() / k]].traits.push(h);
            }
        }
        // what its fallen pay, shared by their health
        let pool = self.greed(r.bounty + r.bounty_growth * (n - 1) as f32);
        let hp: f32 = army.iter().map(|t| t.hp.max(1) as f32).sum();
        for t in army {
            let w = pool * t.hp.max(1) as f32 / hp.max(1.0);
            self.pending.push((n, t, w));
        }
        self.waves.push((n, vec![]));
        self.came.push((n, self.bt.round + 1));
        self.came_with.push((n, self.pending.iter().filter(|p| p.0 == n).count()));
        // every wave pays a little as it comes, however the fight goes (Heat: scarce — half of it; nothing at all cost
        // the bot five waves, the most of all the burdens)
        let scarce = if self.run.burdened(Burden::Scarce) { 0.5 } else { 1.0 };
        self.pay(r.stipend as f32 * scarce, Src::Waves);
        // the mines pay as the wave comes: their vein's, half again a level (Плавка: beside a forge, half again)
        let mut mined = 0.0;
        for b in 0..self.buildings.len() {
            let bl = &self.buildings[b];
            if bl.ruined || !data::building(&bl.key).mine || !self.bt.units[bl.unit].present() {
                continue;
            }
            let u = &self.bt.units[bl.unit];
            let Some(v) = self.vein_at(u.x, u.y, u.fp()) else { continue };
            let mut y = self.veins[v].2 as f32 * (1.0 + 0.5 * (bl.level as f32 - 1.0));
            if self.beside(bl.unit, "gorn") > 0 {
                y *= 1.5;
            }
            mined += y;
        }
        self.pay(mined, Src::Mines);
        // Корни: a rampart beside a root-eater grows a tenth of its health a wave, to twice it
        for b in 0..self.buildings.len() {
            let (u, grown) = (self.buildings[b].unit, self.buildings[b].grown);
            if self.buildings[b].ruined || self.buildings[b].key != "val" || grown >= 10 || !self.bt.units[u].present() || self.beside(u, "korneed") == 0 {
                continue;
            }
            self.buildings[b].grown += 1;
            let gain = data::building("val").body.hp / 10;
            self.bt.units[u].t.hp += gain;
            self.bt.units[u].hp += gain;
        }
        self.bring_on();
        // Тлен: as the Graveyard's wave comes, the corpses on the field as big as a man rise as its skeletons — the
        // front first, at most a share of its number; the eaten, the burnt, the taken for scrap do not
        if key == "graveyard" {
            let mut dead: Vec<usize> =
                (0..self.bt.units.len()).filter(|&k| self.bt.corpse(k) && self.bt.units[k].t.size >= 3 && !self.bt.units[k].t.golem).collect();
            dead.sort_by_key(|&k| (std::cmp::Reverse(self.bt.units[k].x), k));
            let came = self.came_with.iter().find(|c| c.0 == n).map_or(0, |c| c.1);
            let rot = r.rot * design.as_ref().map_or(1.0, |p| p.rot);
            let up = dead.len().min((came as f32 * rot) as usize);
            let mut risen = 0;
            for &c in dead.iter().take(up) {
                let mut bones = data::unit("skelet");
                bones.traits.retain(|x| *x != Trait::Reassemble);
                bones.traits.push(Trait::Raised);
                for _ in 0..rank {
                    rank_up(&mut bones);
                }
                if let Some(b) = self.bt.rise(c, 1, bones) {
                    self.track();
                    if let Some(w) = self.waves.iter_mut().find(|(k, _)| *k == n) {
                        w.1.push(b);
                    }
                    risen += 1;
                }
            }
            if let Some(c) = self.came_with.iter_mut().find(|c| c.0 == n) {
                c.1 += risen;
            }
            self.stats.risen += risen as u32;
        }
        // a wave is a battle: what happens as a battle begins happens now for everyone on the field; the Devourer
        // comes to it fed
        self.bt.seep();
        self.bt.wave_begins();
        self.feed();
        self.wave_at = self.bt.round + 1;
        // a boss's wave holds the next back — `boss_hold` rounds at most (broken, the lull follows it)
        self.next_wave = self.wave_at + if kind == Kind::Boss { r.boss_hold } else { r.wave_rounds };
    }

    /// How strong wave `n` is, in the class's reference army: the defense's curve (defense.ron), a boss's and an
    /// elite's more as in the run (curve.ron); Heat: twin — an elite `heat.twin_elite` times, horde — every fight's
    /// wave a tenth more, tyrant — a boss's `heat.tyrant` times more.
    pub fn budget(&self, n: u32, kind: Kind) -> f32 {
        let c = self.curve;
        let mut b = c.first * c.growth.powi(n as i32 - 1);
        b *= match kind {
            Kind::Boss => data::curve().boss,
            Kind::Elite if self.run.burdened(Burden::Twin) => data::defense().heat.twin_elite,
            Kind::Elite => data::curve().elite,
            _ => 1.0,
        };
        // (the fights' waves alone: on the elite and the boss too, it stacked with twin and tyrant — the boss of Heat
        // 6 came 1,8 times a fight, and horde a cliff of 4 waves in the Heat built up)
        if kind == Kind::Fight && self.run.burdened(Burden::Horde) {
            b *= 1.1;
        }
        if kind == Kind::Boss && self.run.burdened(Burden::Tyrant) {
            b *= data::defense().heat.tyrant;
        }
        b
    }

    /// The Devourer has eaten as of now (he starves only rounds without a meal in a battle).
    fn feed(&mut self) {
        let round = self.bt.round;
        for k in self.bt.live().collect::<Vec<_>>() {
            let u = &mut self.bt.units[k];
            if u.side == 0 && u.t.has(Trait::Grows) && u.t.has(Trait::Leader) {
                u.last_meal = u.last_meal.max(round);
            }
        }
    }

    /// The faction of wave `n` (five waves a faction, round and round the run's order).
    fn faction_of(&mut self, n: u32) -> String {
        // the last frontier: the factions in turn, wave by wave
        if self.frontier().is_some_and(|f| f.rule == FrontRule::Last) && self.run.acts.len() >= 3 {
            return self.run.acts[((n.max(1) - 1) % 3) as usize].clone();
        }
        let act = ((n.max(1) - 1) / BOSS_EVERY) as usize;
        while self.run.acts.len() <= act {
            let k = self.run.acts[self.run.acts.len() - 3].clone();
            self.run.acts.push(k);
        }
        self.run.acts[act].clone()
    }

    /// Wave `n`'s plan, drawn: one of its faction's (a boss's wave has none).
    fn draw_design(&mut self, n: u32) -> Option<String> {
        if n.is_multiple_of(BOSS_EVERY) {
            return None;
        }
        let key = self.faction_of(n);
        let plans = data::defense().plans.get(&key).filter(|v| !v.is_empty())?;
        Some(plans[self.design_rng.die(plans.len() as u32) as usize - 1].key.clone())
    }

    /// Every wave from now on of one faction (`order`, `graveyard`, `thicket`) — the tools: what holds against it.
    pub fn only_faction(&mut self, key: &str) {
        self.run.acts = vec![key.to_string(); 3];
        self.next_design = self.draw_design(self.wave + 1);
    }

    /// The wave to come, as the game shows it ahead.
    pub fn coming(&mut self) -> Coming {
        let n = self.wave + 1;
        let kind = match n % BOSS_EVERY {
            0 => Kind::Boss,
            ELITE_AT => Kind::Elite,
            _ => Kind::Fight,
        };
        Coming { wave: n, faction: self.faction_of(n), kind, design: self.next_design.clone() }
    }

    /// The bosses' ways in the defense (defense.ron), while a boss stands: the Master musters a squad at the edge; the
    /// Lord of the Thicket's roots break up under one of the buildings.
    fn bosses(&mut self) {
        let r = data::defense();
        let round = self.bt.round;
        let standing: Vec<(u32, usize)> = self
            .waves
            .iter()
            .filter(|(n, _)| n.is_multiple_of(BOSS_EVERY))
            .filter_map(|(n, ids)| ids.iter().copied().find(|&u| self.bt.units[u].present() && self.bt.units[u].t.has(Trait::Boss)).map(|u| (*n, u)))
            .collect();
        for (n, boss) in standing {
            let rank = self.ranks.iter().find(|k| k.0 == n).map_or(0, |k| k.1);
            match self.faction_of(n).as_str() {
                "order" if round.is_multiple_of(r.muster_every) => {
                    for k in &r.muster {
                        let mut t = data::unit(k);
                        for _ in 0..rank {
                            rank_up(&mut t);
                        }
                        self.pending.push((n, t, 0.0));
                    }
                    if let Some(c) = self.came_with.iter_mut().find(|c| c.0 == n) {
                        c.1 += r.muster.len();
                    }
                    self.stats.mustered += r.muster.len() as u32;
                    self.bring_on();
                }
                "thicket" if round.is_multiple_of(r.roots_every) => {
                    let under: Vec<usize> = self.buildings.iter().filter(|b| !b.ruined && self.bt.units[b.unit].present()).map(|b| b.unit).collect();
                    if !under.is_empty() {
                        let t = under[self.design_rng.die(under.len() as u32) as usize - 1];
                        let raw = self.design_rng.damage(r.roots_die, r.roots_bonus);
                        self.bt.roots_under(boss, t, raw);
                        self.stats.rooted += 1;
                    }
                }
                _ => {}
            }
        }
    }

    /// The waves' bodies still waiting come on at the right edge, as many as find room — `BATCH` at a time, the next
    /// batch only while the last one all found room (a wave of thousands is not tried body by body every round).
    fn bring_on(&mut self) {
        const BATCH: usize = 200;
        while !self.pending.is_empty() {
            // a wave at a time, in its band of rows if it has one (a wedge)
            let first = self.pending[0].0;
            let to = self.pending.iter().take(BATCH).take_while(|p| p.0 == first).count();
            let band = self.bands.iter().find(|b| b.0 == first).map(|b| (b.1, b.2));
            let bodies: Vec<Template> = self.pending[..to].iter().map(|p| p.1.clone()).collect();
            let ids = self.bt.enter_in(1, &bodies, band);
            self.track();
            let mut placed = vec![false; bodies.len()];
            for &u in &ids {
                let i = self.bt.units[u].src.expect("entered from the list");
                placed[i] = true;
                let (n, _, w) = self.pending[i];
                self.worth[u] = w;
                if let Some(wave) = self.waves.iter_mut().find(|(k, _)| *k == n) {
                    wave.1.push(u);
                }
            }
            let mut i = 0;
            self.pending.retain(|_| {
                i += 1;
                !(i <= to && placed[i - 1])
            });
            if ids.len() < bodies.len() {
                break;
            }
        }
    }

    /// The base makes the army: the fallen come back, the Foundry casts, the swarm hatches.
    fn produce(&mut self) {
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
                // the bodies bought and owed first (past the limit, as bought)
                while self.owed > 0 && self.hatch_one().is_some() {
                    self.owed -= 1;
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
    fn deeds(&mut self) {
        // every body on the field counted first: one put there past the wave (a test's, a new mechanic's) is a corpse
        // for the stomach and the scrap yard too, not past the end of `loot`
        self.track();
        for u in &mut self.bt.units {
            u.aura = 0;
        }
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
                    let tesla = self.buildings.iter().any(|b| !b.ruined && b.key == "tesla" && self.bt.units[b.unit].present() && self.bt.dist(b.unit, u) <= TESLA_HUB);
                    if self.beside(u, "generator") > 0 || tesla {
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
                // Сортировка: the corpses in iron and plate pay twice, the rest nothing; Перековка: the scrap is not paid
                // but forged — every `FORGE` of its metal the lowest module of the army's golems a level up (only a
                // golem beside the yard, it forged next to never: they stand at the front — 10 % fewer waves than
                // sorting with every leader)
                "sklad" => {
                    for &k in &builds {
                        self.bt.mend(u, k, 2 * lv * times);
                    }
                    let sort = self.forked(b, "sort");
                    let paid = self.take_trophies(u, 4 + lv, 3 * lv * times, 1.0 + 0.5 * (lv - 1) as f32, sort);
                    if self.forked(b, "perekovka") {
                        self.buildings[b].forged += paid;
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
                        self.pay(paid, Src::Loot);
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
        // the swarm gnaws the carcasses: a body beside a fallen enemy takes its trophies — `gnaw` of them (the bones
        // stay: they may still rise); the feeding chamber and the stomach take theirs first
        if self.run.class == Class::Swarm && !self.trophies.is_empty() {
            let osob = data::osob().name;
            let bodies: Vec<usize> = self.bt.live().filter(|&k| self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.units[k].t.is_army() && self.bt.units[k].t.name == osob).collect();
            let mut paid = 0.0;
            for i in 0..self.trophies.len() {
                let k = self.trophies[i];
                if self.loot[k] > 0.0 && bodies.iter().any(|&b| self.bt.dist(b, k) <= 1) {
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

    /// After the round: the enemy's fallen pay, the player's fallen golems and leaders are hauled back, the fallen
    /// buildings do their last deed, a wave broken pays and brings the trader; the core fallen ends it all.
    fn after_round(&mut self) {
        let r = data::defense();
        let round = self.bt.round;
        for u in 0..self.bt.units.len() {
            let was = self.seen[u];
            let now = self.bt.units[u].present();
            self.seen[u] = now;
            if !was || now {
                continue;
            }
            let (side, alive) = (self.bt.units[u].side, self.bt.units[u].alive);
            // one swallowed whole (the Devourer) is still there to be counted: digested, it pays; out again, it fights
            if alive && self.bt.units[u].inside.is_some() {
                self.seen[u] = true;
                continue;
            }
            if side == 1 {
                if !alive && self.bt.units[u].t.is_army() {
                    // a share of its worth at once, the rest lies on its corpse as trophies; one eaten whole pays all
                    let w = self.worth[u];
                    if self.bt.units[u].on_field {
                        self.pay(w * r.kill_share, Src::Kills);
                        if w > 0.0 {
                            // scrap to the Foundry, a carcass to the swarm: the rest leaves less
                            let whole = r.spoils.get(class_key(self.run.class)).is_some_and(|v| v.contains(&self.bt.units[u].t.armor_type));
                            self.loot[u] = w * (1.0 - r.kill_share) * if whole { 1.0 } else { r.poor };
                            self.fell[u] = round;
                            self.trophies.push(u);
                        }
                    } else {
                        self.pay(w, Src::Kills);
                    }
                    // burnt in the fire: that corpse does not rise (Тлен) — its scrap is still there
                    let burnt = self.bt.units[u].burn > 0 || self.bt.units[u].last_dmg == Some(Dmg::Fire);
                    if burnt {
                        self.bt.units[u].spent = true;
                        self.ash[u] = true;
                    }
                    self.stats.kills += 1;
                    self.run.stats.kills += 1;
                    self.scrap(u);
                }
                continue;
            }
            if let Some(b) = self.buildings.iter().position(|b| b.unit == u) {
                self.ruin(b);
                continue;
            }
            // (one the Hive Mind took is no loss of the swarm's)
            if !alive && self.bt.units[u].t.is_army() && !self.bt.units[u].t.has(Trait::Thrall) {
                self.stats.lost += 1;
            }
            if let Some(m) = self.member_of[u] {
                // a golem broken, a leader fallen: hauled back, out again later (the repair pit makes it twice as soon)
                let lead = self.run.is_leader(&self.run.army[m]);
                let pits = self.buildings.iter().any(|b| !b.ruined && b.key == "yama" && self.bt.units[b.unit].present());
                let wait = if lead { r.leader_return } else { r.return_rounds };
                // the repair pit hauls the golems back twice as fast, the Father's dock the Colossus
                let wait = if (pits && !lead) || (lead && self.standing("dok").is_some()) { wait / 2 } else { wait };
                // Запасные части: broken beside a Mechanic with spare parts — out again twice as soon
                let side = self.bt.units[u].side;
                let spares = self.bt.live().any(|k| {
                    k != u && self.bt.units[k].side == side && self.bt.units[k].present() && self.bt.units[k].t.has(Trait::Spares) && self.bt.dist(u, k) <= 1
                });
                let wait = if spares && !lead { wait / 2 } else { wait };
                // Запчасти (a repair pit's fork): twice as soon again
                let wait = if !lead && self.any_fork("zapchasti") { wait / 2 } else { wait };
                if lead && self.bt.units[u].t.has(Trait::Grows) {
                    self.kept = Some((m, self.bt.units[u].growth, self.bt.units[u].meals));
                }
                self.member_of[u] = None;
                // Матка не умирает: once a battle she comes out again at once — out of the chamber of the hive nearest
                // where she fell, with half her health
                if lead && !self.reborn && self.grown("matka_reborn") {
                    let near = self.buildings.iter().filter(|b| !b.ruined && self.bt.units[b.unit].present()).map(|b| b.unit).min_by_key(|&k| (self.bt.dist(k, u), k));
                    if let Some(v) = near.and_then(|at| self.come_out_at(m, at)) {
                        self.reborn = true;
                        let hp = self.bt.units[v].t.hp;
                        self.bt.units[v].hp = (hp / 2).max(1);
                        continue;
                    }
                }
                self.run.army[m].broken = true;
                if lead {
                    self.deeds.fell = true;
                }
                // Последний из рода: no spare body for the Colossus — the fallen is cast anew a whole wave longer
                let wait = if lead && self.way("w_last") { wait + r.wave_rounds } else { wait };
                self.returning.push((m, round + wait.max(1)));
            }
        }
        self.count_deeds();
        // the trophies not taken: lost as they lie too long, or with the corpse risen, eaten, taken off
        let lr = r.loot_rounds;
        self.trophies.retain(|&k| {
            let v = &self.bt.units[k];
            let keep = self.loot[k] > 0.0 && round < self.fell[k] + lr && v.on_field && v.inside.is_none() && (!v.spent || self.ash[k]);
            if !keep {
                self.loot[k] = 0.0;
            }
            keep
        });
        if self.over {
            return;
        }
        // the waves broken: none of a wave's bodies still to come, no more than `rout` of them standing (the rest run;
        // a boss's wave not while the boss stands)
        let mut done = vec![];
        let mut run = vec![];
        let fled = &mut self.fled;
        for (n, ids) in &mut self.waves {
            ids.retain(|&u| {
                let v = &self.bt.units[u];
                if v.alive && v.on_field && v.fleeing {
                    fled.push((u, *n));
                }
                v.alive && (v.on_field || v.inside.is_some()) && !v.fleeing
            });
            let total = self.came_with.iter().find(|c| c.0 == *n).map_or(0, |c| c.1);
            let boss = ids.iter().any(|&u| self.bt.units[u].t.has(Trait::Boss));
            if !self.pending.iter().any(|p| p.0 == *n) && (ids.is_empty() || (!boss && ids.len() as f32 <= total as f32 * r.rout)) {
                done.push(*n);
                run.extend(ids.iter().map(|&u| (u, *n)));
                ids.clear();
            }
        }
        for (u, n) in run {
            if self.bt.units[u].on_field {
                self.bt.units[u].fleeing = true;
                self.fled.push((u, n));
            }
        }
        // those that ran off the field alive got away: they come back in their faction's next wave (Выслуга, Матёрость)
        let mut away = vec![];
        self.fled.retain(|&(u, n)| {
            let v = &self.bt.units[u];
            if v.alive && !v.on_field && v.inside.is_none() {
                away.push(n);
            }
            v.alive && v.on_field
        });
        self.stats.escaped += away.len() as u32;
        for n in away {
            let act = ((n - 1) / BOSS_EVERY) as usize;
            if let Some(k) = self.run.acts.get(act) {
                *self.veterans.entry(k.clone()).or_default() += 1;
            }
        }
        self.waves.retain(|(n, _)| !done.contains(n));
        self.came_with.retain(|c| !done.contains(&c.0));
        self.bands.retain(|b| !done.contains(&b.0));
        self.ranks.retain(|b| !done.contains(&b.0));
        self.bosses();
        let broke = !done.is_empty();
        if broke {
            self.pause = true;
        }
        if broke {
            // Запас яиц: a wave broken, the clutches' stores fill again
            for b in &mut self.buildings {
                b.laid = 0;
            }
        }
        for n in done {
            let boss = n.is_multiple_of(BOSS_EVERY);
            self.broken += 1;
            self.run.fight = self.broken;
            let elite = n % BOSS_EVERY == ELITE_AT;
            // Запас: the metal unspent pays a little
            let interest = (self.run.money / r.interest_per.max(1)).clamp(0, r.interest_cap);
            self.pay(interest as f32, Src::Interest);
            // a road scouted away from the one planned: its waves pay `rich` times
            let act = ((n - 1) / BOSS_EVERY) as usize;
            let rich = if self.rich.contains(&act) { r.lull.rich } else { 1 };
            self.pay(((r.wave_bonus + if boss { r.boss_bonus } else if elite { r.boss_bonus / 2 } else { 0 }) * rich) as f32, Src::Waves);
            if boss {
                // the lull after a boss (as the field is clear): the leader grows on top of its shifts (a growth not
                // chosen yet — an earlier boss's — first, this one after it)
                if self.growth.is_empty() {
                    self.growth = self.run.growth_offer();
                } else {
                    self.grow_more += 1;
                }
                self.lull_due = true;
            }
            if self.broken.is_multiple_of(r.trader_every) {
                let mut shop = self.run.shop();
                // Heat: scarce — the trader brings one good less
                if self.run.burdened(Burden::Scarce) {
                    shop.offers.pop();
                }
                self.shop = Some(shop);
                self.trader_until = round + r.trader_rounds;
            }
            // no wave left on the field: the next after a breather (a longer one after a boss), if not sooner
            if self.waves.is_empty() {
                self.next_wave = self.next_wave.min(round + 1 + if boss { 3 * r.breather } else { r.breather });
            }
            self.battle_over(n);
        }
        // the field clear: the mirage melts with the battle (the next wave brings ghosts of its own)
        if broke && self.waves.is_empty() {
            self.bt.melt_ghosts();
        }
        // those that left the field alive this round are counted (the away, the golems hauled back): let go
        self.bt.let_go();
        if self.lull_due && self.waves.is_empty() && self.pending.is_empty() {
            self.begin_lull();
        }
    }

    /// Wave `n` broken: a battle is over (a wave is a battle). The run learns from it as from a battle won; the army's
    /// bodies are made again as the run has them now (what the battle bolted on, grew, wore off is gone: the Maniac's
    /// trophies, the Devourer's growth, the Colossus's plates); what a battle allows once is allowed again.
    fn battle_over(&mut self, n: u32) {
        let mut foe_kills: Vec<(u8, u32)> = vec![];
        for u in self.bt.units[self.battle_from..].iter().filter(|u| u.side == 1 && u.kills > 0) {
            if let Some(k) = u.kind {
                match foe_kills.iter_mut().find(|e| e.0 == k) {
                    Some(e) => e.1 += u.kills,
                    None => foe_kills.push((k, u.kills)),
                }
            }
        }
        let eaten = self.bt.eaten[0][self.eaten_from.min(self.bt.eaten[0].len())..].iter().filter_map(|&t| self.bt.units[t].kind).collect();
        let marks = self.bt.marks[0].to_vec();
        self.bt.marks[0] = [0; crate::model::Artifact::ALL.len()];
        let res = BattleResult { won: true, dead: vec![], kills: 0, foe_kills, eaten, marks };
        self.run.after_wave(&res);
        self.refit_all();
        for k in self.bt.live().collect::<Vec<_>>() {
            let u = &mut self.bt.units[k];
            if u.side != 0 || !u.present() || u.t.has(Trait::Building) {
                continue;
            }
            u.growth = 0;
            u.meals = 0;
            u.kills = 0;
            u.trophies = 0;
            u.laid = 0;
            u.charged = false;
            u.defied = false;
            u.rewound = false;
            u.hearted = false;
            u.heart_quake = false;
            u.shed = 0;
            u.zeal = 0;
            u.plates = u.t.abilities.iter().find_map(|a| if let crate::model::Ability::Plates(n) = a { Some(*n) } else { None }).unwrap_or(0);
        }
        self.kept = None;
        self.reborn = false;
        // the trials: the waves broken with the leader never fallen one after another, the third-level modules
        if self.deeds.fell {
            self.deeds.streak = 0;
        } else {
            self.deeds.streak += 1;
        }
        self.deeds.fell = false;
        self.deeds.best_streak = self.deeds.best_streak.max(self.deeds.streak);
        if data::way("w_dome").is_some_and(|w| self.broken == w.n.max(1)) && self.deeds.spires > 0 && self.deeds.spires_lost == 0 {
            self.deeds.dome = true;
        }
        // Тигель (a forge's fork): a wave broken, it melts the scrap into a module of I for a golem beside it (one that
        // fits, or one it has a level up); none beside — the scrap is paid
        for b in 1..self.buildings.len() {
            if !self.forked(b, "tigel") || !self.bt.units[self.buildings[b].unit].present() {
                continue;
            }
            let u = self.buildings[b].unit;
            let golems: Vec<usize> = self.bt.live().filter(|&k| k != u && self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.dist(u, k) <= 1).filter_map(|k| self.member_of[k]).collect();
            let mut fit: Vec<(usize, String)> = vec![];
            for &m in &golems {
                for f in &data::finds().modules {
                    if !f.core && !self.run.is_locked(&f.key) && (self.run.fits(m, &f.key) || self.run.raises(m, &f.key)) {
                        fit.push((m, f.key.clone()));
                    }
                }
            }
            let mut done = false;
            if !fit.is_empty() {
                let (m, k) = fit[self.rng.die(fit.len() as u32) as usize - 1].clone();
                let o = Offer { key: k.clone(), units: vec![], price: 0, find: Find::Module(k) };
                done = self.run.take_find(&o, Some(&Target::Member(m)));
            }
            if done {
                self.refit_all();
            } else {
                self.pay(TIGEL_SCRAP * self.buildings[b].level as f32, Src::Loot);
            }
        }
        // Артель мастеров (the Architect's summit): his masons standing build the ruins of the base again, one each
        if self.grown("builder_guild") {
            let masons = self.bt.live().filter(|&k| self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.units[k].t.name == "Каменщик").count();
            let ruins: Vec<usize> = (1..self.buildings.len()).filter(|&b| self.buildings[b].ruined && self.restorable(b)).take(masons).collect();
            for b in ruins {
                self.restore_with(b, true);
            }
        }
        self.battle_from = self.bt.units.len();
        self.eaten_from = self.bt.eaten[0].len();
        self.tell(n);
    }

    /// Wave `n`'s battle told (`summaries`): how long since it came; what was done since the last one was broken.
    fn tell(&mut self, n: u32) {
        let mut dealt: Vec<(String, i32)> = vec![];
        for (k, &d) in self.bt.dealt.iter().enumerate() {
            let d = d - self.from_dealt.get(k).copied().unwrap_or(0);
            if d <= 0 || self.bt.units[k].side != 0 {
                continue;
            }
            let name = self.bt.units[k].t.name.to_string();
            match dealt.iter_mut().find(|e| e.0 == name) {
                Some(e) => e.1 += d,
                None => dealt.push((name, d)),
            }
        }
        dealt.sort_by_key(|e| (std::cmp::Reverse(e.1), e.0.clone()));
        let (s, f) = (&self.stats, &self.from_stats);
        self.summaries.push(Summary {
            wave: n,
            rounds: self.came.iter().find(|c| c.0 == n).map(|c| self.bt.round + 1 - c.1).unwrap_or(0),
            kills: s.kills - f.kills,
            lost: s.lost - f.lost,
            lost_buildings: s.lost_buildings - f.lost_buildings,
            earned: s.earned - f.earned,
            dealt,
        });
        self.came.retain(|c| c.0 != n);
        self.from_stats = self.stats.clone();
        self.from_dealt = self.bt.dealt.clone();
    }

    /// The Maniac's scrap heap: an enemy fallen within 4 of it leaves a part — bolted on a building or golem beside
    /// the heap (two at most a body; the golems' are gone with the battle, the buildings' stay).
    fn scrap(&mut self, fallen: usize) {
        let Some(heap) = self.buildings.iter().find(|b| !b.ruined && b.key == "svalka" && self.bt.units[b.unit].present() && self.bt.dist(b.unit, fallen) <= 4).map(|b| b.unit) else { return };
        let g = self
            .bt
            .live()
            .filter(|&k| {
                let v = &self.bt.units[k];
                v.side == 0 && v.present() && v.trophies < 2 && (v.t.golem || v.t.has(Trait::Building)) && self.bt.dist(heap, k) <= 1
            })
            .min_by_key(|&k| (self.bt.dist(heap, k), k));
        if let Some(g) = g {
            self.bt.bolt_on(g, fallen, heap);
        }
    }

    /// Metal / biomass paid from `src`: the whole of it now, a fraction kept for the next.
    fn pay(&mut self, amount: f32, src: Src) {
        // Голодный год (the Devourer's way): the corpses eaten and dragged pay twice
        let amount = if src == Src::Loot && self.way("w_famine") { 2.0 * amount } else { amount };
        self.stats.income[src as usize] += amount;
        self.purse += amount;
        let whole = self.purse.floor();
        self.purse -= whole;
        self.run.money += whole as i32;
        self.stats.earned += whole as i32;
    }

    /// The swarm's acid eats bone: twice as strong at the undead (the glands, the acid ramparts).
    fn bone_eater(&self, k: usize) -> i32 {
        if self.bt.units[k].t.has(Trait::Undead) {
            2
        } else {
            1
        }
    }

    /// The dead within `reach` of chamber `u` it can drag in — the enemy's alone if `enemies` (the swarm's own fallen
    /// pay nothing): not used up (or used up but still holding trophies — burnt), the richest first, then the oldest.
    fn carcasses(&self, u: usize, reach: i32, enemies: bool) -> Vec<usize> {
        let (ux, uy, uf) = (self.bt.units[u].x, self.bt.units[u].y, self.bt.units[u].fp());
        // the bodies tracked (those born in this very pass are not dead yet) and paid for (one fallen in this very pass
        // pays after the round, its trophies with it)
        let mut dead: Vec<usize> = (0..self.loot.len().min(self.bt.units.len()))
            .filter(|&k| {
                let v = &self.bt.units[k];
                !v.alive
                    && !self.seen[k]
                    && (!enemies || v.side == 1)
                    && (!v.spent || self.loot[k] > 0.0)
                    && v.on_field
                    && v.inside.is_none()
                    && v.t.is_army()
                    && rect_dist(v.x, v.y, v.fp(), ux, uy, uf) <= reach
            })
            .collect();
        dead.sort_by(|&a, &b| self.loot[b].total_cmp(&self.loot[a]).then(a.cmp(&b)));
        dead
    }

    /// The trophies on the corpses within `reach` of `u` taken, at most `n` of them, `mult` of their worth paid: the
    /// corpses spent (they rise no more). How many were taken.
    /// The deeds of the round for the trials: the damage the walls took, the Devourer's third stage; Сытый рой — his
    /// meals turned into bodies beside him (two a meal, under the limit).
    fn count_deeds(&mut self) {
        let seen = &mut self.deeds.wall_seen;
        if seen.len() < self.bt.units.len() {
            seen.resize(self.bt.units.len(), i32::MIN);
        }
        for k in self.bt.live() {
            let v = &self.bt.units[k];
            if v.side != 0 || !v.t.has(Trait::Wall) {
                continue;
            }
            let hp = if v.alive { v.hp } else { 0 };
            if seen[k] != i32::MIN && hp < seen[k] {
                self.deeds.wall_damage += (seen[k] - hp) as u32;
            }
            seen[k] = hp;
        }
        let lead = self.leader_unit();
        if let Some(l) = lead {
            if self.bt.units[l].growth >= 3 {
                self.deeds.third = true;
            }
            // the leader's kills (a body's own are counted anew each wave, and a leader come back is a new body)
            let k = self.bt.units[l].kills;
            let (pu, pk) = self.deeds.leader_seen;
            self.deeds.leader_kills += if pu == l && k >= pk { k - pk } else { k };
            self.deeds.leader_seen = (l, k);
        }
        if self.way("w_sated") {
            let meals = self.bt.tally[0].meals;
            let due = meals.saturating_sub(self.deeds.sated_meals);
            self.deeds.sated_meals = meals;
            if let Some(l) = lead {
                let (x, y, f) = (self.bt.units[l].x, self.bt.units[l].y, self.bt.units[l].fp());
                self.hatch_round(2 * due, x + f, y);
            }
        }
    }

    /// The trophies off the corpses within `reach` of `u`, `n` at most, `mult` times their worth (Сортировка, `sort`:
    /// those in iron and plate twice, the rest nothing); what they are worth (the caller pays it).
    fn take_trophies(&mut self, u: usize, reach: i32, n: i32, mult: f32, sort: bool) -> f32 {
        let (ux, uy, uf) = (self.bt.units[u].x, self.bt.units[u].y, self.bt.units[u].fp());
        let mut took = 0;
        let mut paid = 0.0;
        for &k in &self.trophies {
            if took >= n {
                break;
            }
            let v = &self.bt.units[k];
            if self.loot[k] > 0.0 && rect_dist(v.x, v.y, v.fp(), ux, uy, uf) <= reach {
                let by = if !sort {
                    1.0
                } else if matches!(v.t.armor_type, ArmorType::Plate | ArmorType::Chain | ArmorType::Iron | ArmorType::Cast) {
                    2.0
                } else {
                    0.0
                };
                paid += self.loot[k] * mult * by;
                self.loot[k] = 0.0;
                self.bt.units[k].spent = true;
                took += 1;
            }
        }
        paid
    }

    /// Откорм: the whole swarm a health more, for good — the bodies on the field and every one to hatch.
    fn fatten(&mut self) {
        self.feast += 1;
        self.body = None;
        for k in self.bt.live().collect::<Vec<_>>() {
            let v = &mut self.bt.units[k];
            if v.side == 0 && v.present() && !v.t.has(Trait::Building) && !v.t.has(Trait::Leader) && v.t.is_army() {
                v.t.hp += 1;
                v.hp += 1;
            }
        }
    }

    /// A building fallen: its last deed; the core's fall ends the defense; a Foundry's leaves scrap.
    fn ruin(&mut self, b: usize) {
        self.buildings[b].ruined = true;
        self.stats.lost_buildings += 1;
        if b == 0 {
            self.over = true;
            return;
        }
        if self.buildings[b].key == "psi" {
            self.deeds.spires_lost += 1;
        }
        // Всё на запчасти (the Maniac's way): a building fallen gives back half it was paid
        if self.way("w_scrap") {
            self.run.money += self.buildings[b].paid / 2;
        }
        // a Foundry's building leaves scrap where it stood: trophies for a scrap yard
        if self.run.class == Class::Foundry {
            let u = self.buildings[b].unit;
            self.loot[u] = self.worth_of(b) as f32 * data::defense().scrap;
            self.fell[u] = self.bt.round;
            self.trophies.push(u);
        }
        if self.buildings[b].key == "dok" {
            self.refit_all();
        }
        // Это должно работать! (the Maniac's summit): the building bursts into parts over the enemies round it
        if self.run.class == Class::Foundry && self.grown("maniac_junk") {
            let u = self.buildings[b].unit;
            let near: Vec<usize> = self.bt.live().filter(|&k| self.bt.units[k].side == 1 && self.bt.units[k].present() && self.bt.dist(u, k) <= JUNK_REACH).collect();
            for k in near {
                let raw = self.rng.damage(8, 0);
                self.bt.hurt_by(u, k, raw, Dmg::Pierce);
            }
        }
        let (key, u, lv) = (self.buildings[b].key.clone(), self.buildings[b].unit, self.buildings[b].level as i32);
        let foes = |d: &Defense, r: i32| -> Vec<usize> {
            d.bt.live().filter(|&k| d.bt.units[k].side == 1 && d.bt.units[k].present() && d.bt.dist(u, k) <= r).collect()
        };
        match key.as_str() {
            // a slipway: the golem it was casting comes out as it is — half made
            "stapel" => {
                if let Some((k, _)) = self.buildings[b].casting.take() {
                    self.run.add(data::unit(&k));
                    let m = self.run.army.len() - 1;
                    if let Some(g) = self.come_out_or_wait(m, u) {
                        let hp = self.bt.units[g].hp;
                        self.bt.units[g].hp = (hp / 2).max(1);
                    }
                }
            }
            // the forge spills its melt: fire round it
            "gorn" => {
                for k in foes(self, 2) {
                    let raw = self.rng.damage(6, 2 * lv);
                    self.bt.hurt_by(u, k, raw, Dmg::Fire);
                    self.bt.set_burning(k, 2);
                }
            }
            // a wall falls on those at it: they are stunned under the rubble. Завал: those within 2, and the rubble
            // stands `RUBBLE_ROUNDS` more, a wall still
            "stena" => {
                let zaval = self.fork_of(b) == "zaval";
                for k in foes(self, if zaval { 2 } else { 1 }) {
                    self.bt.stun(k);
                }
                if zaval {
                    let mut t = data::building("stena").body.clone();
                    t.name = "Завал".into();
                    t.hp /= 2;
                    let (x, y) = (self.bt.units[u].x, self.bt.units[u].y);
                    if let Some(k) = self.bt.arrive(0, t, x, y, 0) {
                        self.track();
                        self.rubble.push((k, self.bt.round + 1 + RUBBLE_ROUNDS));
                    }
                }
            }
            // Полый: the bodies sitting in the rampart come out as it falls
            "val" if self.fork_of(b) == "polyy" => {
                for _ in 0..2 * lv {
                    if self.swarm_points() >= self.run.limit() || self.hatch_at(u).is_none() {
                        break;
                    }
                }
            }
            // the scrap yard caves in: the scrap knocks those at it down
            "sklad" => {
                for k in foes(self, 1) {
                    let raw = self.rng.damage(6, 0);
                    self.bt.hurt_by(u, k, raw, Dmg::Blunt);
                    self.bt.stun(k);
                }
            }
            // a generator bursts: lightning into everyone within 2 — its own too: metal carries it
            "generator" => {
                let all: Vec<usize> = self.bt.live().filter(|&k| k != u && self.bt.units[k].present() && self.bt.dist(u, k) <= 2).collect();
                for k in all {
                    let raw = self.rng.damage(8, 2);
                    self.bt.hurt_by(u, k, raw, Dmg::Shock);
                }
            }
            // a clutch bursts: its bodies come out at once
            "kladka" => {
                for _ in 0..4 * lv {
                    self.hatch_at(u);
                }
            }
            // the feeding chamber and the gland burst with acid
            "kormovaya" | "zheleza" => {
                for k in foes(self, 2) {
                    let raw = self.rng.damage(6, lv);
                    self.bt.hurt_by(u, k, raw, Dmg::Acid);
                }
            }
            _ => {}
        }
        self.track();
    }

    // ---------------------------------------------------------------- the bot

    /// A simple player for the tools: grows its leader, buys at the trader, casts golems, builds a ruin again first,
    /// then after its strategy's plan (`strategy`) — economy near the core, towers and walls toward the line, a pair
    /// beside its partner; raises a level what its strategy wants first.
    /// In the lull it rests, keeps the trader for the night and takes the building shift (its levels for half), shops
    /// and builds as ever, then orders the dawn.
    pub fn bot(&mut self) {
        if self.over {
            return;
        }
        if self.lull.is_some() {
            for s in [Shift::Rest, Shift::Night, Shift::Build] {
                if self.can_shift(s) {
                    self.order(Order::Shift { s });
                }
            }
        }
        self.bot_round();
        if self.lull.is_some() {
            self.order(Order::Dawn);
        }
    }

    fn bot_round(&mut self) {
        let strat = match self.strategy {
            Strategy::Counter => {
                let f = self.coming().faction;
                Strategy::against(self.run.class, &f)
            }
            s => s,
        };
        let r = data::defense();
        // Скряга: once its base stands, it keeps what pays the most Запас (the swarm, whose purse is thinner, three
        // tens); it calls the next wave as the field clears
        let miser = self.strategy == Strategy::Miser;
        let keep = if self.run.class == Class::Swarm { 3 } else { r.interest_cap };
        let reserve = if miser && self.buildings.len() >= 5 { r.interest_per * keep } else { 0 };
        // once its army is whole again — the swarm hatched to nine tenths of its limit, the Foundry's broken golems
        // back (called as the field cleared, the next wave met the swarm half-grown)
        let ready = match self.run.class {
            Class::Swarm => self.swarm_points() * 10 >= self.run.limit() * 9,
            Class::Foundry => self.returning.is_empty(),
        };
        if miser && ready && self.waves.is_empty() && self.call_gain() > 0 {
            self.order(Order::Call);
        }
        let pick = self.growth.iter().find(|k| data::growth_by_key(k).is_some_and(|g| g.path == self.path)).or(self.growth.first()).cloned();
        if let Some(k) = pick {
            self.order(Order::Grow { key: k });
        }
        // the trader: the finds first (to the first place they go), then bodies, an artifact with money to spare
        if let Some(shop) = self.shop.clone() {
            for (i, (o, sold)) in shop.offers.iter().enumerate() {
                if *sold || self.run.money - o.price < reserve {
                    continue;
                }
                let to = self.run.targets(o).first().cloned();
                if matches!(o.find, Find::Module(_) | Find::Mutation(_)) && to.is_none() {
                    continue;
                }
                self.order(Order::Buy { i, to });
            }
            for i in 0..shop.artifacts.len() {
                if self.run.money >= shop.artifacts[i].1 + 15 + reserve {
                    self.order(Order::BuyArtifact { i });
                }
            }
        }
        // «В атаку!» when a wave stands: it has been on the field well past the army's hold
        if self.can_charge() && !self.waves.is_empty() && self.bt.round >= self.wave_at + r.hold_rounds + 4 {
            self.order(Order::Charge);
        }
        // golems: the Foundry casts what its leadership holds, the kinds in turn — the next in turn that fits (waiting
        // for room for a guard, the bot left its leadership idle and cast one or two golems a defense)
        if self.run.class == Class::Foundry && self.queue.is_empty() {
            let from = self.stats.cast as usize;
            let pick = (0..CASTABLE.len()).map(|i| CASTABLE[(from + i) % CASTABLE.len()]).find(|k| self.can_cast(k) && self.run.money - self.cast_price(k) >= reserve);
            if let Some(pick) = pick {
                self.order(Order::Cast { key: pick.to_string() });
            }
        }
        // a ruin built again first — cheaper than anew (the cheapest first); without the money for it, the bot saves up
        if let Some(b) = (1..self.buildings.len()).filter(|&b| self.restorable(b)).min_by_key(|&b| (self.restore_price(b), b)) {
            if self.run.money >= self.restore_price(b) {
                self.order(Order::Restore { b });
            } else {
                return;
            }
        }
        // a third of the base raised a level at least (once it has six, its leader's own standing): the bot never had
        // money to spare for a level while there was room to build, and the levels and their forks went unplayed
        let raised = self.buildings.iter().filter(|b| !b.ruined && b.level > 1).count();
        let own_up = self.buildable().into_iter().filter(|b| b.leader.is_some()).all(|o| self.standing(&o.key).is_some());
        if self.buildings.len() >= 6 && own_up && raised * 3 < self.buildings.len() && self.bot_raise(reserve, strat) {
            return;
        }
        // the plan: what to build next
        let own_plan: Option<Vec<&str>> = self.plan.as_ref().map(|p| p.iter().map(String::as_str).collect());
        let plan: &[&str] = if let Some(p) = &own_plan { p } else { strat.plan(self.run.class) };
        let standing = |k: &str| self.buildings.iter().skip(1).filter(|b| !b.ruined && b.key == k).count();
        // the leader's own building as the third, and again first when it has fallen
        if let Some(own) = self.buildable().into_iter().find(|b| b.leader.is_some()).filter(|_| self.plan.is_none()) {
            if self.buildings.len() >= 3 && standing(&own.key) == 0 && self.run.money - self.price(&own.key) >= reserve {
                // the Mother's incubator beside a clutch: it makes the clutches beside it lay more
                let at = if own.key == "inkubator" { self.spot_beside(&own.key, "kladka").or_else(|| self.spot(&own.key)) } else { self.spot(&own.key) };
                if let Some((x, y)) = at {
                    self.order(Order::Build { key: own.key.clone(), x, y });
                    return;
                }
            }
        }
        // the first the plan (round and round) wants more of than there stand; a mine with no vein free and in reach is
        // passed over — but the swarm's miner chains its chambers toward a free one
        let chain = strat == Strategy::Miner && self.run.class == Class::Swarm;
        let mut wanted: Vec<(&str, usize)> = vec![];
        let (mut key, mut partner) = (plan[0], None);
        for i in 0..plan.len() * 8 {
            let (k, p) = match plan[i % plan.len()].split_once('@') {
                Some((k, p)) => (k, Some(p)),
                // the Mother's clutches go beside her incubator while it stands
                None if plan[i % plan.len()] == "kladka" && standing("inkubator") > 0 => ("kladka", Some("inkubator")),
                None => (plan[i % plan.len()], None),
            };
            let n = match wanted.iter_mut().find(|(w, _)| *w == k) {
                Some(w) => {
                    w.1 += 1;
                    w.1
                }
                None => {
                    wanted.push((k, 1));
                    1
                }
            };
            // (no slipway for a foundry that does not cast: the Father's)
            let casts = k != "stapel" || !data::defense().no_cast.iter().any(|l| l == self.leader()) || self.run.forge_awake;
            if n > standing(k) && casts && self.allowed(k) && (!data::building(k).mine || self.spot(k).is_some() || (chain && !self.free_veins().is_empty())) {
                (key, partner) = (k, p);
                break;
            }
        }
        if !self.allowed(key) {
            return;
        }
        if self.run.class == Class::Foundry && self.power_free() < self.power_of(key) && self.run.money - self.price("generator") >= reserve {
            if let Some((x, y)) = self.spot("generator") {
                self.order(Order::Build { key: "generator".to_string(), x, y });
            }
            return;
        }
        let at = match partner {
            Some(p) => self.spot_beside(key, p).or_else(|| self.spot(key)),
            None => self.spot(key),
        };
        match at {
            Some((x, y)) if self.run.money - self.price(key) >= reserve => {
                self.order(Order::Build { key: key.to_string(), x, y });
            }
            // the chain toward a far vein: a clutch on the way
            None if chain && data::building(key).mine && self.run.money - self.price("kladka") >= reserve => {
                if let Some((x, y)) = self.chain_spot("kladka") {
                    self.order(Order::Build { key: "kladka".to_string(), x, y });
                }
            }
            _ => {}
        }
        // money to spare: the buildings up a level
        if self.run.money - reserve > 40 {
            self.bot_raise(reserve, strat);
        }
    }

    /// The bot raises a building a level — what the strategy wants first, then the lowest (the core last) — taking its
    /// fork at II; whether it did (it waits for the money).
    fn bot_raise(&mut self, reserve: i32, strat: Strategy) -> bool {
        let first = strat.upgrade_first();
        let pick = (0..self.buildings.len())
            .filter(|&b| !self.buildings[b].ruined && self.buildings[b].level < MAX_LEVEL)
            .min_by_key(|&b| (first.iter().position(|k| *k == self.buildings[b].key).unwrap_or(first.len()), b == 0, self.buildings[b].level, b));
        let Some(b) = pick else { return false };
        if self.run.money - self.upgrade_price(b) < reserve {
            return false;
        }
        if self.buildings[b].level == 1 && data::building(&self.buildings[b].key).forks.len() == 2 {
            let f = self.bot_fork(b);
            self.order(Order::Fork { b, f })
        } else {
            self.order(Order::Upgrade { b })
        }
    }

    /// The fork the bot takes for building `b` at level II: a building's own (`fork_of_key`), `forks` if set, else its
    /// own pick — the second for the pit, the nest and the gland, the first for the rest (the scrap yard: sorting held
    /// more waves than forging, docs/BALANCE.md).
    fn bot_fork(&self, b: usize) -> u8 {
        if let Some(&(_, f)) = self.fork_of_key.iter().find(|(k, _)| *k == self.buildings[b].key) {
            return f;
        }
        if self.forks > 0 {
            return self.forks;
        }
        match self.buildings[b].key.as_str() {
            "yama" | "gnezdo" | "zheleza" => 2,
            _ => 1,
        }
    }

    /// The veins no building stands over (a mine to go on them).
    pub fn free_veins(&self) -> Vec<(i32, i32, u32)> {
        let claimed = |vx: i32, vy: i32| {
            self.buildings.iter().any(|b| {
                let u = &self.bt.units[b.unit];
                !b.ruined && vx >= u.x && vx < u.x + u.fp() && vy >= u.y && vy < u.y + u.fp()
            })
        };
        self.veins.iter().copied().filter(|&(vx, vy, _)| !claimed(vx, vy)).collect()
    }

    /// The swarm's chain toward a far vein: where a chamber of `key` goes nearest a free vein.
    fn chain_spot(&self, key: &str) -> Option<(i32, i32)> {
        let f = footprint(data::building(key).body.size);
        let veins = self.free_veins();
        let mut best: Option<(i32, i32, i32)> = None;
        for x in 0..=ZONE - f {
            for y in 0..=H - f {
                // not over a vein: the chain's own would cover the vein it goes for
                if !self.fits(key, x, y) || self.vein_at(x, y, f).is_some() {
                    continue;
                }
                let d = veins.iter().map(|&(vx, vy, _)| rect_dist(x, y, f, vx, vy, 1)).min()?;
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, x, y));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Where the bot puts a building of `key` beside a standing `partner` (a pair): beside the partner with the
    /// fewest of `key` beside it yet; a wall or a rampart on its front side, the rest by its middle.
    fn spot_beside(&self, key: &str, partner: &str) -> Option<(i32, i32)> {
        let f = footprint(data::building(key).body.size);
        let wall = data::building(key).body.has(Trait::Wall);
        let mut partners: Vec<usize> = self.buildings.iter().filter(|b| !b.ruined && b.key == partner && self.bt.units[b.unit].present()).map(|b| b.unit).collect();
        partners.sort_by_key(|&p| (self.beside(p, key), p));
        for p in partners {
            let (px, py, pf) = (self.bt.units[p].x, self.bt.units[p].y, self.bt.units[p].fp());
            let mut at: Vec<(i32, i32)> = (px - f - 1..=px + pf + 1)
                .flat_map(|x| (py - f - 1..=py + pf + 1).map(move |y| (x, y)))
                .filter(|&(x, y)| rect_dist(x, y, f, px, py, pf) <= 1 && self.fits(key, x, y))
                .collect();
            at.sort_by_key(|&(x, y)| (self.vein_at(x, y, f).is_some(), if wall { -x } else { 0 }, (y - py).abs(), x, y));
            if let Some(&s) = at.first() {
                return Some(s);
            }
        }
        None
    }

    /// Where the bot puts a building of `key`: walls and ramparts at the front of the zone, towers, forges and
    /// glands a little behind, the rest by the core; rows from the middle out.
    fn spot(&self, key: &str) -> Option<(i32, i32)> {
        let f = footprint(data::building(key).body.size);
        // a mine: over the vein nearest the core (the safest) it fits on
        if data::building(key).mine {
            let mut veins = self.veins.clone();
            veins.sort_by_key(|&(x, y, _)| (x, (y - H / 2).abs(), y));
            return veins.iter().find_map(|&(vx, vy, _)| {
                (vy - f + 1..=vy).flat_map(|y| (vx - f + 1..=vx).map(move |x| (x, y))).find(|&(x, y)| self.fits(key, x, y))
            });
        }
        let col = match key {
            "stena" | "val" | "gnezdo" => ZONE - f,
            "bashnya" | "gorn" | "zheleza" | "tesla" | "svalka" | "bastion" | "psi" | "zheludok" | "sporovnik" => ZONE - f - 3,
            // the trophies' takers near the fight: its corpses lie at the zone's edge and past it
            "sklad" | "kormovaya" => ZONE - f - 1,
            _ => 5,
        };
        let mid = (H - f) / 2;
        let mut rows = vec![mid];
        for k in 1..H {
            for y in [mid - k, mid + k] {
                if y >= 0 && y + f <= H {
                    rows.push(y);
                }
            }
        }
        let cols: Vec<i32> = (0..ZONE).flat_map(|d| [col - d, col + d]).filter(|&x| x >= 0 && x + f <= ZONE).collect();
        // off the veins (they are for the mines) if there is room, on them if not
        let off = |x: i32, y: i32| self.fits(key, x, y) && self.vein_at(x, y, f).is_none();
        for &y in &rows {
            for &x in cols.iter().take(6) {
                if off(x, y) {
                    return Some((x, y));
                }
            }
        }
        cols.iter()
            .find_map(|&x| rows.iter().find(|&&y| off(x, y)).map(|&y| (x, y)))
            .or_else(|| cols.iter().find_map(|&x| rows.iter().find(|&&y| self.fits(key, x, y)).map(|&y| (x, y))))
    }

    /// Plays the defense with the bot to its end, to `waves` waves broken, or to `max_rounds`; the waves broken.
    pub fn play_bot(&mut self, waves: u32, max_rounds: u32) -> u32 {
        while !self.over && self.bt.round < max_rounds && self.broken < waves {
            self.bot();
            self.step();
        }
        self.broken
    }
}

/// A wave's body a rank up: twice the health, the blow's mean twice (the bonus up by the die's mean), and seasoned once
/// more — what its blow does not need goes on into twice as many enemies beside the struck one (`Trait::Seasoned`).
/// The waves broken that hold a frontier (docs/DEFENSE.md, «Рубежи»): a win for Heat, the map, the trials.
pub const HOLD: u32 = 15;

/// Перековка: the trophies' metal that forges a module a level up; Перегной: the corpses that grow a chamber beside a
/// level; Откорм: the corpses that give the whole swarm a health; Струя: how far behind its target the spit runs;
/// Завал: how many rounds a fallen wall's rubble stands; Тигель: the metal its scrap pays a level when no golem stands
/// beside it.
const FORGE: f32 = 10.0;
const ROT: u32 = 6;
const FATTEN: u32 = 8;
const JET: i32 = 6;
const RUBBLE_ROUNDS: u32 = 3;
const TIGEL_SCRAP: f32 = 5.0;

/// What a clutch hatches (its fork): the swarm's body, a larva (Скороспелки), a rank up (Тяжёлая кладка).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Brood {
    Body,
    Larva,
    Big,
}

fn rank_up(t: &mut Template) {
    t.hp *= 2;
    t.bonus += crate::power::mean_raw(t.die, t.bonus).round() as i32;
    t.traits.push(Trait::Seasoned);
}
