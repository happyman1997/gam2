//! The defense (docs/DEFENSE.md): one endless battle at the player's base. The base's core (the Foundry's foundry, the
//! swarm's hive) makes the army, the buildings round it each do three things — their own deed, something for their
//! neighbours, something under a blow — and the world's factions come in waves from the right, five a faction, every
//! fifth a boss, stronger and stronger. The player spends what the fallen pay on buildings, golems cast and the
//! trader's goods; the run is over when the core falls.
//!
//! Deterministic: a seed and the list of orders by round (`Defense::orders`) play the same defense again.
//!
//! The parts: `lull` (the lull after a boss), `sortie`, `orders` (the player's), `waves` (the round and its waves),
//! `deeds` (what the base makes every round), `aftermath` (after the round), `bot`.

use crate::battle::{body_points, footprint, machine, rect_dist, Battle, AURA_COVER, AURA_FIRE, AURA_REACH, H, ZONE};
use crate::data::{self, BuildingDef, Deed, FrontRule, Frontier};
use crate::model::{Ability, Affix, ArmorType, Dmg, Template, Trait, Weather};
use crate::rng::Rng;
use crate::run::{BattleResult, Burden, Class, Effect, EventOut, Find, Kind, Member, Offer, Reward, Run, Shop, Target, BOSS_EVERY, DIGEST};

mod aftermath;
mod bot;
mod deeds;
mod lull;
mod orders;
mod sortie;
mod waves;

/// Golems the foundry can cast (units.ron keys), plain — their modules come from the trader: the Foundry's own, every
/// leader's (each has his own besides, `own_units`).
pub const CASTABLE: [&str; 5] = ["strazh", "mudrets", "gorn", "orudie", "mekhanik"];
/// Подопытный (the Inventor's): the augments it is cast with, and the most it carries (one more a wave broken).
pub const SUBJECT_START: usize = 2;
pub const SUBJECT_MOST: usize = 4;
/// Сборный (the Maniac's): the most parts of a scrap heap's pile it is bolted out of, and the health each gives (the
/// blow: +1 each).
pub const HOARD_PARTS: u32 = 4;
pub const HOARD_HP: i32 = 8;

/// Свои бойцы лидеров: the bodies only `leader` casts or hatches for metal (units.ron keys; defense.ron, `own_units`).
pub fn own_units(leader: &str) -> Vec<String> {
    data::defense().own_units.get(leader).cloned().unwrap_or_default()
}
/// The highest level of a building.
pub const MAX_LEVEL: u8 = 3;
/// The elite of a faction's five waves (the third): the whole wave with a face — an affix (Heat: two).
pub const ELITE_AT: u32 = 3;
/// The Inventor's tesla tower: the gun towers this near it throw bolts as if beside a generator (Разрядник).
pub const TESLA_HUB: i32 = 2;
/// Это должно работать! (the Maniac's summit): how far a fallen building's parts fly.
pub const JUNK_REACH: i32 = 2;
/// Куча хлама: the parts the Maniac's scrap heap piles up at most (those with no room beside it) — each one more to
/// what it hurls.
pub const HEAP_MAX: u32 = 10;
/// Куча хлама: how far the heap hurls, and at how many besides the one it aims at (within a cell of it).
pub const HEAP_REACH: i32 = 6;
pub const HEAP_SPLASH: usize = 3;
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
    /// A body of `key` (`Defense::castable`) ordered: the Foundry's into the casting queue, the swarm's hatched.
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
#[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Road {
    pub faction: String,
    pub weather: Weather,
    pub rich: bool,
}

/// The lull going on: the field quiet, the next wave waiting for its dawn.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Strategy {
    /// A little of everything (the bot of stage 1).
    #[default]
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
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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
    /// Сход broken: the defense won (wave `HOLD`); it may go on for the record.
    pub won: bool,
    /// Сход: each of the two other factions' share of the finale (defense.ron `final_share`); the tools may change it.
    pub final_share: f32,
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
    /// The fallen lying on the field, seen fallen after a round (or fallen before the defense first saw them): those
    /// the feeding chamber and the stomach may drag in (`carcasses`). Only these are looked at, not every body the
    /// battle ever had; those risen, eaten whole, taken off or spent leave it as the next round ends.
    dead: Vec<usize>,
    /// Пир (the Devourer's stomach): the health each body of the swarm has eaten on the field this wave — digested,
    /// taken off again, as the wave is broken.
    fed: Vec<i32>,
    /// Пир: the meals eaten on the field not laid again yet (`FEAST_EGG` of them — a body out of the hive).
    feast_eggs: u32,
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
    /// The swarm's leader's own the hive keeps, of each kind: ordered once, laid again as they fall.
    pub castes: std::collections::BTreeMap<String, u32>,
    /// The swarm's own fallen: the kind and the round the hive lays it again (`return_rounds` after).
    pub relaying: Vec<(String, u32)>,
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
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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

    fn with(run: Run, bt: Battle, front: &str) -> Defense {
        let r = data::defense();
        let final_share = r.final_share.get(class_key(run.class)).copied().unwrap_or(0.0);
        let seed = run.seed;
        let curve = r.curve[class_key(run.class)];
        let mut d = Defense {
            run,
            bt,
            buildings: vec![],
            wave: 0,
            broken: 0,
            next_wave: r.first_wave,
            curve,
            won: false,
            final_share,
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
            dead: vec![],
            fed: vec![],
            feast_eggs: 0,
            veins: vec![],
            wave_at: 0,
            shop: None,
            trader_until: 0,
            growth: vec![],
            queue: vec![],
            owed: 0,
            returning: vec![],
            castes: Default::default(),
            relaying: vec![],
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
                // the body as the defense makes it (the Father's welding, `member_body`)
                let t = d.member_body(idx[s]);
                d.bt.refit(u, t);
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

    /// The member of the army a body of the battle is (a golem, the leader, a body of the swarm's army), if any.
    pub fn member_of(&self, u: usize) -> Option<usize> {
        self.member_of.get(u).copied().flatten()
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
    pub fn leader_unit(&self) -> Option<usize> {
        self.bt.live().find(|&k| self.bt.units[k].present() && self.member_of.get(k).copied().flatten().is_some_and(|m| self.run.is_leader(&self.run.army[m])))
    }

    /// Member `m`'s body as it comes out: the run's, and the Colossus as strong as his dock makes him (half his health
    /// again and +2 to his blow a level of it) and as his welding (`welded`: `WELD_HP` health a point of it, +1 to his
    /// blow every `WELD_BLOW`). (Литейня проснулась paid with half the dock's health once — the bot held 13 % fewer
    /// waves with it than without; it pays with the gate now, `deeds`.)
    fn member_body(&self, m: usize) -> Template {
        let mut body = self.run.body(&self.run.army[m]);
        if self.run.is_leader(&self.run.army[m]) {
            if let Some(lv) = self.standing("dok") {
                body.hp += body.hp * lv as i32 / 2;
                body.bonus += 2 * lv as i32;
            }
            let w = self.welded() as i32;
            body.hp += WELD_HP * w;
            body.bonus += w / WELD_BLOW;
        }
        body
    }

    /// Наплавка: the Father's foundry casts nothing — what it would cast is welded onto the Colossus, the leadership no
    /// golem holds (it grows with every wave broken and a boss, as the others'), a point of it a layer. With the
    /// foundry awake (Литейня проснулась) it casts golems on top, and the Colossus stays welded with the whole of it:
    /// the way's price is the gate. (With the golems taking theirs off him the Father awake held 17 waves against
    /// 23 without the way: the bot cast at once, the Colossus was bare at the start, and the 5th and the 7th wave broke
    /// him.)
    pub fn welded(&self) -> u32 {
        if self.run.class != Class::Foundry || !data::defense().no_cast.iter().any(|k| k == self.leader()) {
            return 0;
        }
        if self.run.forge_awake {
            return self.run.lead_cap();
        }
        self.run.lead_cap().saturating_sub(self.run.lead_used())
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

    /// An enemy put on the field by hand (a test's) worth `w` as a wave's body is: it pays so much falling.
    pub fn set_worth(&mut self, k: usize, w: f32) {
        self.track();
        self.worth[k] = w;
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
        // (Корни: a rampart's growth a tenth of its health; the scrap heap's `grown` is its pile, no health)
        let thick = if bl.key == "val" { bl.grown as i32 } else { 0 };
        body.hp = base.hp + base.hp * (bl.level as i32 - 1) / 2 + base.hp * thick / 10;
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

    /// A building's price as the leader and the burdens make it: the Architect builds a quarter cheaper, rounded (the
    /// fraction dropped made it up to two fifths — a wall 3 for 5, a tower 7 for 10 — and he held the Gathering in 64 %
    /// of the defenses, the other three in 47–50 %); Heat: dear — `heat.dear` tenths of it.
    fn building_price(&self, c: i32) -> i32 {
        self.dear(if self.leader() == "zodchiy" { (c * 3 + 2) / 4 } else { c })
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
        let r = data::defense();
        if self.run.class == Class::Swarm {
            // a swarm's own: `own_price` a point of the limit it takes, and as much again
            return self.dear(r.own_price * (body_points(&data::unit(key)) as i32 + 1));
        }
        // (Город-крепость: twice)
        let twice = if self.way("w_citadel") { 2 } else { 1 };
        self.dear(twice * r.cast_price * Run::lead_cost(&data::unit(key)) as i32)
    }

    /// What can be ordered now, in its order: the Foundry — its five frames (not the Father's while his foundry sleeps:
    /// his metal is the Colossus's) and the leader's own; the swarm — its leader's own (its bodies the hive hatches
    /// itself).
    pub fn castable(&self) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        if self.run.class == Class::Foundry && (!data::defense().no_cast.iter().any(|k| k == self.leader()) || self.run.forge_awake) {
            v.extend(CASTABLE.iter().map(|k| k.to_string()));
        }
        v.extend(own_units(self.leader()));
        v
    }

    /// How many bodies of `key` the swarm has on the field and ordered.
    pub fn own_count(&self, key: &str) -> u32 {
        let queued = self.queue.iter().filter(|k| *k == key).count() as u32;
        if self.run.class == Class::Swarm {
            // the hive's: what it keeps (laid again as they fall)
            return self.castes.get(key).copied().unwrap_or(0) + queued;
        }
        let name = data::unit(key).name;
        let on = self.bt.live().filter(|&k| self.bt.units[k].side == 0 && self.bt.units[k].present() && self.bt.units[k].t.name == name).count();
        on as u32 + queued
    }

    /// Whether a body of `key` can be ordered: one of `castable`, the money; the Foundry's leadership — the swarm's
    /// `own_most` of a kind (it hatches past the limit, as bought: the hive hatches the fewer after).
    pub fn can_cast(&self, key: &str) -> bool {
        if self.over || !self.castable().iter().any(|k| k == key) || self.run.money < self.cast_price(key) {
            return false;
        }
        match self.run.class {
            Class::Foundry => self.lead_held() + Run::lead_cost(&data::unit(key)) <= self.run.lead_cap(),
            Class::Swarm => self.own_count(key) < data::defense().own_most,
        }
    }

    /// Whether «В атаку!» can be ordered now.
    pub fn can_charge(&self) -> bool {
        !self.over && self.lull.is_none() && self.bt.round >= self.charge_ready
    }

    /// Whether the army is charging this coming round.
    pub fn charging(&self) -> bool {
        self.bt.round < self.charge_until
    }
}

/// A wave's body a rank up: twice the health, the blow's mean twice (the bonus up by the die's mean), and seasoned once
/// more — what its blow does not need goes on into twice as many enemies beside the struck one (`Trait::Seasoned`).
/// The waves broken that hold a frontier (docs/DEFENSE.md, «Рубежи»): a win for Heat, the map, the trials. Wave
/// `HOLD` is the finale, Сход — the three factions' bosses at once; broken, the defense is won (`Defense::won`).
pub const HOLD: u32 = 15;

/// Перековка: the trophies' metal that forges a module a level up (10 of it: the bot that always forged held a fifth
/// fewer waves than the one that sorted, 5 — a tenth); Перегной: the corpses that grow a chamber beside a
/// level; Откорм: the corpses that give the whole swarm a health; Струя: how far behind its target the spit runs;
/// Завал: how many rounds a fallen wall's rubble stands; Тигель: the metal its scrap pays a level when no golem stands
/// beside it.
const FORGE: f32 = 5.0;
/// Наплавка (`welded`): the Colossus's health a point of the leadership welded onto him, and the points for +1 to his
/// blow — a golem's worth of leadership (a Mechanic's 3) about a Mechanic's health on him.
const WELD_HP: i32 = 10;
const WELD_BLOW: i32 = 3;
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
