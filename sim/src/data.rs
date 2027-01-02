//! The game's units, modules and armies, read from the data files in sim/data (RON): units.ron (every unit's
//! numbers), modules.ron (what a module gives), swarm.ron (the swarm's castes × forms), armies.ron (starting armies
//! and test squads). The files are built into the program (the simulation stays a pure function: no file can be
//! missing at run time); a new unit, module or army is a change of data, not of code. The functions here are the
//! ways the code asks for them, under the names the tools and the game have always used.

use crate::model::{Ability, ArmorType, Dmg, Template, Trait};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Caste {
    Worker,
    Soldier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Form {
    Ant,
    Wasp,
    Scorpion,
    Barrel,
    Beetle,
    Isopod,
    Grasshopper,
    Mantis,
    Firefly,
    Spitter,
}

pub const FORMS: [Form; 10] = [
    Form::Ant,
    Form::Wasp,
    Form::Scorpion,
    Form::Barrel,
    Form::Beetle,
    Form::Isopod,
    Form::Grasshopper,
    Form::Mantis,
    Form::Firefly,
    Form::Spitter,
];

impl Form {
    pub fn name(self) -> &'static str {
        DATA.swarm.forms.iter().find(|d| d.form == self).map(|d| d.name.as_str()).unwrap_or("?")
    }
}

// ---------------------------------------------------------------- the files' shapes

#[derive(Deserialize)]
struct CasteDef {
    suffix: String,
    size: u32,
    die: u32,
    bonus: i32,
    dmg: Dmg,
    init: u32,
    armor: i32,
    morale: u32,
    speed: u32,
}

#[derive(Deserialize)]
struct FormDef {
    form: Form,
    name: String,
    hp: (i32, i32),
    #[serde(default)]
    dmg: Option<Dmg>,
    #[serde(default)]
    armor_type: Option<ArmorType>,
    #[serde(default)]
    range: Option<u32>,
    #[serde(default)]
    die: i32,
    #[serde(default)]
    bonus: i32,
    #[serde(default)]
    armor: i32,
    #[serde(default)]
    init: i32,
    #[serde(default)]
    speed: i32,
    #[serde(default)]
    add: (Vec<Trait>, Vec<Trait>),
    #[serde(default)]
    remove: Vec<Trait>,
    #[serde(default)]
    abilities: (Vec<Ability>, Vec<Ability>),
}

#[derive(Deserialize)]
struct SwarmDef {
    castes: BTreeMap<Caste, CasteDef>,
    armor_type: ArmorType,
    traits: Vec<Trait>,
    forms: Vec<FormDef>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    unit: Option<String>,
    #[serde(default)]
    swarm: Option<(Caste, Form)>,
    #[serde(default = "one")]
    count: usize,
    #[serde(default)]
    smaller: bool,
    #[serde(default)]
    modules: Vec<String>,
    #[serde(default)]
    abilities: Vec<Ability>,
    /// Finds of finds.ron on the body from the start, at level I: what each gives, and its picture.
    #[serde(default)]
    finds: Vec<String>,
}

fn one() -> usize {
    1
}

/// What a find gives a body (finds.ron): a module of modules.ron, abilities and traits outright, additions, a new kind
/// of damage.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Give {
    pub module: Option<String>,
    pub abilities: Vec<Ability>,
    /// Abilities that take the place of one of the same kind the body has (a leader's grown stronger), else added.
    pub better: Vec<Ability>,
    pub traits: Vec<Trait>,
    pub hp: i32,
    pub armor: i32,
    pub bonus: i32,
    pub range: i32,
    pub speed: i32,
    /// More (or less) initiative: who strikes first in a round.
    pub init: i32,
    pub dmg: Option<Dmg>,
    /// A new kind of armor (a swarm's heavy chitin).
    pub armor_type: Option<ArmorType>,
    /// Traits it takes away (the mantis's blades leave no room for the flock).
    pub remove: Vec<Trait>,
    /// One more copy of a habit the body has: the habit stronger (a mutation's level — `Template::level`).
    pub level: Vec<Trait>,
}

impl Give {
    /// The body with the find on it.
    pub fn apply(&self, t: &mut Template) {
        if let Some(m) = &self.module {
            t.abilities.push(module(m));
        }
        t.abilities.extend(self.abilities.iter().copied());
        for b in &self.better {
            match t.abilities.iter_mut().find(|a| std::mem::discriminant(*a) == std::mem::discriminant(b)) {
                Some(a) => *a = a.stronger(*b),
                None => t.abilities.push(*b),
            }
        }
        for tr in &self.traits {
            if !t.traits.contains(tr) {
                t.traits.push(*tr);
            }
        }
        t.hp = (t.hp + self.hp).max(1);
        t.armor += self.armor;
        t.bonus += self.bonus;
        t.range = (t.range as i32 + self.range).max(1) as u32;
        t.speed = (t.speed as i32 + self.speed).max(1) as u32;
        t.init = (t.init as i32 + self.init).max(0) as u32;
        if let Some(d) = self.dmg {
            t.dmg = d;
        }
        if let Some(a) = self.armor_type {
            t.armor_type = a;
        }
        t.traits.retain(|x| !self.remove.contains(x));
        t.traits.extend(self.level.iter().copied());
    }

    /// A mutation's next level onto a body that has the ones before: a habit of the same kind with other numbers
    /// (a stronger venom) takes the place of the old one, the rest as `apply`.
    pub fn apply_over(&self, t: &mut Template) {
        for tr in &self.traits {
            t.traits.edit(|l| {
                if let Some(old) = l.iter_mut().find(|x| std::mem::discriminant(*x) == std::mem::discriminant(tr)) {
                    *old = *tr;
                }
            });
        }
        self.apply(t);
    }
}

/// A module of the Foundry: its key (the icon's name, the game's words) and the frames it goes on (none — any).
#[derive(Clone, Debug, Deserialize)]
pub struct ModuleFind {
    pub key: String,
    #[serde(rename = "for")]
    pub frames: Vec<String>,
    pub give: Give,
    /// Its element: three of one in the army make a set.
    #[serde(default)]
    pub tag: Option<crate::model::Element>,
    /// Offered only to the army this leader leads (its key in units.ron): the Inventor's augments, the Maniac's mad
    /// modules, the Architect's construction modules.
    #[serde(default)]
    pub leader: Option<String>,
    /// A rare module (CONCEPT.md, «Редкие модули»): offered a third as often as the others.
    #[serde(default)]
    pub rare: bool,
    /// A core (CONCEPT.md, «Ядро»): not in a cell — a golem has one, and a new one takes the old one's place
    /// (`run::Member::core`); any but the cast one costs a quarter of its health.
    #[serde(default)]
    pub core: bool,
}

/// The cast core: every golem's from the start (no find on it).
pub const CAST_CORE: &str = "cast";

/// A mutation of the swarm (CONCEPT.md, «Рой — масса и мутации»): every body of the swarm takes it, now and in the
/// brood to come; it comes only with its leader (`leader`, the key in units.ron). Taken again, it goes a level up:
/// `levels` — what each adds on top of those before (I, II, III).
#[derive(Clone, Debug, Deserialize)]
pub struct MutationFind {
    pub key: String,
    pub leader: String,
    /// The leader's own mutation: it goes onto the leader, not onto the swarm.
    #[serde(default)]
    pub personal: bool,
    /// A graft (привой): the mutation it grows on — offered only once the swarm has that one, and a mutation takes one
    /// graft (CONCEPT.md, «Привои»). One level.
    #[serde(default)]
    pub on: Option<String>,
    pub levels: Vec<Give>,
    /// Its element: three of one in the swarm make a set.
    #[serde(default)]
    pub tag: Option<crate::model::Element>,
}

impl MutationFind {
    /// The highest level it goes to.
    pub fn max(&self) -> u8 {
        self.levels.len() as u8
    }

    /// A body with it at `level` (1 — I).
    pub fn apply(&self, t: &mut Template, level: u8) {
        for g in self.levels.iter().take(level as usize) {
            g.apply_over(t);
        }
    }
}

/// A swarm mutation by its key.
pub fn mutation(key: &str) -> Option<&'static MutationFind> {
    DATA.finds.mutations.iter().find(|m| m.key == key)
}

/// A swarm leader's pool (its key in units.ron).
pub fn pool(leader: &str) -> impl Iterator<Item = &'static MutationFind> + '_ {
    DATA.finds.mutations.iter().filter(move |m| m.leader == leader)
}

/// A plain body of the swarm, before any mutation (CONCEPT.md, «Рой — масса и мутации»).
pub fn osob() -> Template {
    unit("osob")
}

/// A leader's growth after a boss (growth.ron): onto the leader, onto the rest of the army, more cells, more bodies.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub key: String,
    /// Its leader's path (1 or 2) and its step on it (1–3): a step is offered once the one before it is taken; the
    /// third is the path's summit.
    pub path: u8,
    pub step: u8,
    pub leader: Give,
    pub army: Give,
    /// More cells for every golem of the army.
    pub cells: usize,
    /// More cells for the leader alone (the Father of the Colossus).
    pub own_cells: usize,
    pub units: Vec<String>,
}

/// The difficulty curve (curve.ron): the enemy's strength by the battle's number, in reference fighters, for each
/// class, and what a dangerous road, an elite and a boss put on top of it.
#[derive(Debug, Deserialize)]
pub struct Curve {
    /// The enemy's strength for a player of each class, battles 1..15: the classes meet different enemies (the
    /// Foundry the swarm, the swarm golems), and reference fighters measure them differently — a swarm the
    /// reference beats is still a hard match for metal that acid eats.
    pub foundry: Vec<f32>,
    pub swarm: Vec<f32>,
    pub danger: f32,
    pub elite: f32,
    pub boss: f32,
}

/// The run's rules that hold each class to its idea (run.ron): the Foundry's leadership — few golems, each strong;
/// the swarm's limit in points — a crowd, the brood overflowing it and the extra eaten.
#[derive(Debug, Deserialize)]
pub struct RunRules {
    pub lead_start: BTreeMap<String, u32>,
    pub lead_fixed: Vec<String>,
    pub lead_fight: u32,
    pub lead_boss: u32,
    pub lead_cost: BTreeMap<String, u32>,
    pub limit_start: BTreeMap<String, u32>,
    pub limit_fight: u32,
    pub limit_boss: u32,
    /// The leaders whose limit grows half as fast (the Plague: her swarm is the enemy's bodies).
    #[serde(default)]
    pub limit_slow: Vec<String>,
    pub clutch: usize,
    pub eaten_per_biomass: u32,
    /// How many enemies the Devourer's swarm must kill in a run before it is fed (Голод).
    pub devourer_fed: u32,
    /// The world's enemies (CONCEPT.md, «Враги»): a run goes through all three, an act of five battles each.
    pub factions: Vec<Faction>,
    /// Пробуждение (CONCEPT.md, «Артефакты»): how much of its own count (`battle::Battle::marks`) an artifact must do
    /// in a run to wake, for each class — artifact key → (the Foundry's, the swarm's).
    pub wake: BTreeMap<String, (u32, u32)>,
}

/// A faction of the world's enemies: its fighters with how often each comes, its boss and the boss's escort.
#[derive(Clone, Debug, Deserialize)]
pub struct Faction {
    pub key: String,
    /// (units.ron key, weight)
    pub units: Vec<(String, u32)>,
    pub boss: String,
    /// The boss's own guard, the first of his army (the rest of it his faction's fighters).
    pub escort: Vec<String>,
    /// How many of them, against the fit.ron table, for each class (`foundry`, `swarm`): the class's reference army
    /// hits some faction's weakness a real army does not (a Forge's heat routs the beasts), so the table alone sizes
    /// that faction wrong for the players' own armies; this puts it right, tuned on every leader's start.
    #[serde(default)]
    pub scale: BTreeMap<String, f32>,
}

/// A faction by its key.
pub fn faction(key: &str) -> Option<&'static Faction> {
    DATA.rules.factions.iter().find(|f| f.key == key)
}

/// The faction a fighter of the world is of, by its name (None for a class's own).
pub fn faction_of_unit(name: &str) -> Option<&'static Faction> {
    let key = unit_key(name)?;
    DATA.rules.factions.iter().find(|f| f.boss == key || f.units.iter().any(|(k, _)| k == key))
}

/// The faction a road's enemy is of: by the faction's key or its boss's (`run::Node::enemy_key`).
pub fn faction_of(key: &str) -> Option<&'static Faction> {
    DATA.rules.factions.iter().find(|f| f.key == key || f.boss == key)
}

#[derive(Debug, Deserialize)]
pub struct Finds {
    pub modules: Vec<ModuleFind>,
    pub mutations: Vec<MutationFind>,
}

/// How big an enemy of the world is (fit.ron, written by the `fit` tool): for each class, faction and kind of battle
/// (`<class>.<faction>.fight|boss`), the steps of its ladder the class's reference army of each budget beats half the
/// time — (budget, steps), by budget.
#[derive(Debug, Default, Deserialize)]
#[serde(transparent)]
pub struct Fit(pub BTreeMap<String, Vec<(f32, f32)>>);

/// An event of the run (events.ron, CONCEPT.md «События»): once a run; offered at a fork among those that fit —
/// the class, the leader, the act's faction, a flag set by an event before (a chain), from a battle on.
#[derive(Clone, Debug, Deserialize)]
pub struct Event {
    pub key: String,
    #[serde(default)]
    pub class: Option<crate::run::Class>,
    /// The leader's key in units.ron.
    #[serde(default)]
    pub leader: Option<String>,
    /// The faction of the world (run.ron key) whose act it comes in.
    #[serde(default)]
    pub faction: Option<String>,
    /// A flag an event set before (`Effect::Flag`), at least three battles ago.
    #[serde(default)]
    pub needs: Option<String>,
    /// The first battle it can come before.
    #[serde(default)]
    pub from: u32,
    /// Its options, each a list of what it does (an empty one — leave with nothing).
    pub options: Vec<Vec<crate::run::Effect>>,
}

/// How much experience a run brings (unlocks.ron): for every battle won, more for every boss, for a run won, for every
/// level of Heat a won run was at.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct XpRates {
    pub battle: u32,
    pub boss: u32,
    pub win: u32,
    pub heat: u32,
}

/// A step of the unlocks: the experience it needs (in all) and the keys it opens.
#[derive(Clone, Debug, Deserialize)]
pub struct Tier {
    pub xp: u32,
    pub open: Vec<String>,
}

/// Открытия (unlocks.ron, CONCEPT.md «Открытия»): what is shut at first and opens with the experience of runs.
#[derive(Clone, Debug, Deserialize)]
pub struct Unlocks {
    pub xp: XpRates,
    pub tiers: Vec<Tier>,
}

impl Unlocks {
    /// Every key still shut at `xp` of experience.
    pub fn locked(&self, xp: u32) -> Vec<String> {
        self.tiers.iter().filter(|t| t.xp > xp).flat_map(|t| t.open.iter().cloned()).collect()
    }

    /// The experience the next step needs, if there is one left.
    pub fn next(&self, xp: u32) -> Option<&Tier> {
        self.tiers.iter().filter(|t| t.xp > xp).min_by_key(|t| t.xp)
    }
}

/// The defense (docs/DEFENSE.md, defense.ron): the waves, the economy, the buildings.
#[derive(Clone, Debug, Deserialize)]
pub struct DefenseRules {
    pub first_wave: u32,
    pub wave_rounds: u32,
    pub breather: u32,
    pub boss_hold: u32,
    /// Сход (the finale, wave `defense::HOLD`): the two other factions' bosses come with the act's own, each with his
    /// escort and this share of the wave's strength — by the class.
    #[serde(default)]
    pub final_share: std::collections::BTreeMap<String, f32>,
    pub hold_rounds: u32,
    pub rout: f32,
    /// The waves' own curve, by class (`foundry`, `swarm`).
    pub curve: BTreeMap<String, WaveCurve>,
    /// A wave of more bodies than this comes as half of them twice as strong, a rank up — as many times as it takes.
    pub wave_cap: usize,
    /// A faction's waves against a class this many times the curve, by class and faction.
    #[serde(default)]
    pub wave_scale: BTreeMap<String, BTreeMap<String, f32>>,
    /// The factions' fighters that join their waves from a circle of them on, by faction.
    pub tiers: BTreeMap<String, Vec<LaterFighter>>,
    /// Выслуга, Матёрость: of those that fled a faction's wave off the field, at most this share of its next wave
    /// come back sergeants (alphas).
    pub veterans: f32,
    /// Тлен: as the Graveyard's wave comes, at most this share of its number rise from the corpses on the field.
    pub rot: f32,
    /// The factions' plans (замыслы), by faction: every wave but a boss's goes by one.
    pub plans: BTreeMap<String, Vec<WavePlan>>,
    /// The bosses' ways in the defense: the Master's muster (every `muster_every` rounds a squad of `muster` comes),
    /// the Lord of the Thicket's roots (every `roots_every` rounds under a building: 1–`roots_die` + `roots_bonus`).
    pub muster_every: u32,
    pub muster: Vec<String>,
    pub roots_every: u32,
    pub roots_die: u32,
    pub roots_bonus: i32,
    pub bounty: f32,
    pub bounty_growth: f32,
    pub wave_bonus: i32,
    pub boss_bonus: i32,
    /// The economy's sources: the share of a fallen enemy's worth paid at once (the rest — trophies on its corpse, for
    /// `loot_rounds`); Запас (1 a wave broken for every `interest_per` unspent, at most `interest_cap`); Зов (`call_pay`
    /// a round sooner); a ruin built again for `restore` of its worth, a Foundry's fallen leaving `scrap` of it.
    pub kill_share: f32,
    pub loot_rounds: u32,
    /// The swarm's bodies gnaw the carcasses beside them: this share of the trophies.
    pub gnaw: f32,
    /// What a corpse leaves, by the class that takes it (`foundry`, `swarm`): the armor types that leave it whole; the
    /// rest leave `poor` of it.
    pub spoils: BTreeMap<String, Vec<crate::model::ArmorType>>,
    pub poor: f32,
    pub interest_per: i32,
    pub interest_cap: i32,
    pub call_pay: f32,
    pub restore: f32,
    pub scrap: f32,
    /// The veins in the player's zone: where each is drawn and what a mine on it pays a wave.
    pub veins: Vec<VeinDef>,
    pub trader_every: u32,
    pub trader_rounds: u32,
    pub cast_price: i32,
    pub cast_rounds: u32,
    pub return_rounds: u32,
    pub leader_return: u32,
    pub hatch: u32,
    pub power: i32,
    pub charge_rounds: u32,
    pub charge_every: u32,
    pub stipend: i32,
    /// The leaders whose foundry casts nothing (their metal goes into their own building).
    pub no_cast: Vec<String>,
    /// Свои бойцы лидеров: the bodies only each leader's foundry casts (the Foundry) or hive hatches for metal (the
    /// swarm) — by the leader's key; the faction's own (the Foundry's five frames, the swarm's body and larvae) are
    /// every leader's.
    #[serde(default)]
    pub own_units: std::collections::BTreeMap<String, Vec<String>>,
    /// What a swarm's own body costs: this for each point of the limit it takes, and as much again.
    #[serde(default)]
    pub own_price: i32,
    /// At most this many of one own kind of the swarm's on the field.
    #[serde(default)]
    pub own_most: u32,
    pub heat: DefenseHeat,
    pub lull: LullRules,
    pub buildings: Vec<BuildingDef>,
}

/// The lull after a boss (DEFENSE.md, «Затишье»): `shifts` till dawn, a deed each. A sortie's own way (and its fight)
/// comes off at `sortie_base` percent and `sortie_per` more a golem of the squad (the swarm: a step of its brood);
/// the road scouted away from the one planned pays `rich` times a wave broken under a sky of its own; the night's
/// trader brings `night_arts` artifacts, his goods rare.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct LullRules {
    pub shifts: u8,
    pub sortie_base: u32,
    pub sortie_per: u32,
    pub rich: i32,
    pub night_arts: usize,
}

/// What Heat's burdens are in the defense where the run's would not do (DEFENSE.md, «Жар в обороне»): prices `dear`
/// tenths of themselves, pay `greed` of itself, a twin elite `twin_elite` times a wave, a tyrant boss `tyrant` times.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct DefenseHeat {
    pub dear: u32,
    pub greed: f32,
    pub twin_elite: f32,
    pub tyrant: f32,
}

/// A plan of a faction's wave (замысел): `bias` — a fighter of the faction drawn that many times its weight; `tier` —
/// its later fighters come from the first circle; `rot` — Тлен that many times; `front` — the wave comes on at that
/// many rows of the edge only (0 — the whole edge); `heads` — that many of it lead squads whoever got away.
#[derive(Clone, Debug, Deserialize)]
pub struct WavePlan {
    pub key: String,
    #[serde(default)]
    pub bias: BTreeMap<String, u32>,
    #[serde(default)]
    pub tier: bool,
    #[serde(default = "whole")]
    pub rot: f32,
    #[serde(default)]
    pub front: i32,
    #[serde(default)]
    pub heads: u32,
}

fn whole() -> f32 {
    1.0
}

/// Уклады (ways.ron, docs/DEFENSE.md «Испытания героев и уклады»): a hero's rules to begin a defense with, each opened
/// by a trial — a deed in one defense.
#[derive(Debug, Deserialize)]
pub struct Ways {
    pub ways: Vec<Way>,
}

/// A way: its hero (units.ron), its trial — the deed and how much of it, the summits of the hero's paths it brings
/// (growth.ron) and the buildings it shuts (defense.ron); the rest of what it does is the defense's code, by its key.
#[derive(Debug, Deserialize)]
pub struct Way {
    pub key: String,
    pub leader: String,
    pub deed: Deed,
    #[serde(default)]
    pub n: u32,
    #[serde(default)]
    pub grow: Vec<String>,
    #[serde(default)]
    pub ban: Vec<String>,
}

/// What a trial counts in a defense (`Defense::trial`).
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    /// The enemies the leader felled.
    LeaderKills,
    /// Waves broken one after another with the leader never fallen.
    LeaderStreak,
    /// The enemies the buildings felled.
    BuildingKills,
    /// Module levels raised (`Run::raised`: whetted, found again, melted into).
    Raised,
    /// Buildings lost — and the frontier held (`HOLD` waves broken).
    LostHeld,
    /// The damage the walls took.
    WallDamage,
    /// Ruins built again.
    Restored,
    /// Bodies hatched.
    Hatched,
    /// Enemies muddled.
    Muddled,
    /// `n` waves broken with a psi spire built and none lost.
    SpireHeld,
    /// The Devourer's meals.
    Meals,
    /// The Devourer at his third stage.
    ThirdStage,
    /// Enemies infected.
    Infected,
    /// Larvae out of the infected fallen.
    PlagueLarvae,
}

/// The map of the frontiers (frontiers.ron, docs/DEFENSE.md «Рубежи»): a defense is the defense of one of them; one
/// held to the 15th wave opens those it leads to.
#[derive(Debug, Deserialize)]
pub struct Frontiers {
    /// The one open from the start.
    pub start: String,
    pub frontiers: Vec<Frontier>,
}

/// A frontier: where it lies on the map, the ones it opens, its field — the land, the sky, the first faction, its rule
/// and how much harder its waves come.
#[derive(Debug, Deserialize)]
pub struct Frontier {
    pub key: String,
    pub at: (i32, i32),
    pub next: Vec<String>,
    #[serde(default)]
    pub terrain: Vec<Patch>,
    #[serde(default)]
    pub sky: Option<crate::model::Weather>,
    #[serde(default)]
    pub first: Option<String>,
    #[serde(default)]
    pub rule: FrontRule,
    #[serde(default = "whole")]
    pub curve: f32,
}

/// A patch of a frontier's land: its kind, its cells (`x`, `y`, `w` × `h`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct Patch {
    pub kind: Land,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The land of a frontier's field: rock no one passes nor builds on; water a body on foot wades (no farther in a
/// round once in it), no one builds on; oil that seeps up again with every wave; the swarm's slime; cracks no
/// quake closes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Land {
    Rock,
    Water,
    Oil,
    Goo,
    Fault,
}

/// A frontier's own rule: none; the veins a step richer; walls standing at the zone's front from the start; the
/// factions in turn wave by wave (the last frontier).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum FrontRule {
    #[default]
    Plain,
    Rich,
    Ruins,
    Last,
}

/// A fighter that joins a faction's waves from circle `circle` on (a circle — the factions' waves once round): drawn
/// as the faction's own by `weight`, it takes `steps` of the wave's ladder.
#[derive(Clone, Debug, Deserialize)]
pub struct LaterFighter {
    pub unit: String,
    pub weight: u32,
    pub steps: u32,
    pub circle: u32,
}

/// A vein of the defense's field (жила): drawn in the columns `from`–`to` of the player's zone, a mine on it pays
/// `rich` a wave.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct VeinDef {
    pub from: i32,
    pub to: i32,
    pub rich: u32,
}

/// How strong the defense's waves are, in the class's reference army (as the run's curve, curve.ron): the first
/// `first`, every next `growth` times the one before.
#[derive(Default, Clone, Copy, Debug, Deserialize, serde::Serialize)]
pub struct WaveCurve {
    pub first: f32,
    pub growth: f32,
}

/// A building of the defense: whose (`foundry`, `swarm`; a leader's own — one of it at a time), the core or not, its
/// price, the power it eats (the Foundry's; a generator's is negative) and its body on the field.
#[derive(Clone, Debug, Deserialize)]
pub struct BuildingDef {
    pub key: String,
    pub class: String,
    #[serde(default)]
    pub leader: Option<String>,
    #[serde(default)]
    pub core: bool,
    /// A mine: it goes only over a vein, and pays as every wave comes.
    #[serde(default)]
    pub mine: bool,
    pub cost: i32,
    pub power: i32,
    pub body: Template,
    /// Развилки (docs/DEFENSE.md, «Прогрессия фракций»): its two ways at level II, the first and the second (none —
    /// it has no fork); what each does is the defense's code.
    #[serde(default)]
    pub forks: Vec<String>,
}

struct Data {
    units: BTreeMap<String, Template>,
    modules: BTreeMap<String, Ability>,
    swarm: SwarmDef,
    armies: BTreeMap<String, Vec<Entry>>,
    finds: Finds,
    growth: BTreeMap<String, Vec<Growth>>,
    curve: Curve,
    rules: RunRules,
    fit: Fit,
    events: Vec<Event>,
    unlocks: Unlocks,
    defense: DefenseRules,
    frontiers: Frontiers,
    ways: Ways,
}

fn parse<T: serde::de::DeserializeOwned>(file: &str, text: &str) -> T {
    ron::from_str(text).unwrap_or_else(|e| panic!("sim/data/{file}: {e}"))
}

static DATA: LazyLock<Data> = LazyLock::new(|| Data {
    units: parse("units.ron", include_str!("../data/units.ron")),
    modules: parse("modules.ron", include_str!("../data/modules.ron")),
    swarm: parse("swarm.ron", include_str!("../data/swarm.ron")),
    armies: parse("armies.ron", include_str!("../data/armies.ron")),
    finds: parse("finds.ron", include_str!("../data/finds.ron")),
    growth: parse("growth.ron", include_str!("../data/growth.ron")),
    curve: parse("curve.ron", include_str!("../data/curve.ron")),
    rules: parse("run.ron", include_str!("../data/run.ron")),
    fit: parse("fit.ron", include_str!("../data/fit.ron")),
    events: parse("events.ron", include_str!("../data/events.ron")),
    unlocks: parse("unlocks.ron", include_str!("../data/unlocks.ron")),
    defense: parse("defense.ron", include_str!("../data/defense.ron")),
    frontiers: parse("frontiers.ron", include_str!("../data/frontiers.ron")),
    ways: parse("ways.ron", include_str!("../data/ways.ron")),
});

/// The defense's rules and buildings (defense.ron).
pub fn defense() -> &'static DefenseRules {
    &DATA.defense
}

/// The map of the frontiers (frontiers.ron).
pub fn frontiers() -> &'static Frontiers {
    &DATA.frontiers
}

/// The heroes' ways (ways.ron).
pub fn ways() -> &'static [Way] {
    &DATA.ways.ways
}

/// A way by its key.
pub fn way(key: &str) -> Option<&'static Way> {
    DATA.ways.ways.iter().find(|w| w.key == key)
}

/// A hero's ways (its key in units.ron), in their order.
pub fn ways_of(leader: &str) -> Vec<&'static Way> {
    DATA.ways.ways.iter().filter(|w| w.leader == leader).collect()
}

/// A frontier by its key (none: the open field of the tools and the tests).
pub fn frontier(key: &str) -> Option<&'static Frontier> {
    DATA.frontiers.frontiers.iter().find(|f| f.key == key)
}

/// The frontiers open to a player who holds `held`: the first one, and every one a frontier held leads to.
pub fn frontiers_open(held: &[String]) -> Vec<&'static str> {
    let f = &DATA.frontiers;
    f.frontiers
        .iter()
        .filter(|x| x.key == f.start || held.contains(&x.key) || f.frontiers.iter().any(|h| held.contains(&h.key) && h.next.contains(&x.key)))
        .map(|x| x.key.as_str())
        .collect()
}

/// A building of the defense by its key.
pub fn building(key: &str) -> &'static BuildingDef {
    DATA.defense.buildings.iter().find(|b| b.key == key).unwrap_or_else(|| panic!("sim/data/defense.ron: no building \"{key}\""))
}

/// The run's events (events.ron), in their order (a road's `event` is an index here).
pub fn events() -> &'static [Event] {
    &DATA.events
}

/// What opens with experience (unlocks.ron).
pub fn unlocks() -> &'static Unlocks {
    &DATA.unlocks
}

/// The whole table of enemy sizes (fit.ron).
pub fn fit_table() -> &'static BTreeMap<String, Vec<(f32, f32)>> {
    &DATA.fit.0
}

/// The steps of a faction's ladder an enemy of `budget` has (fit.ron): between two of the table's budgets — along the
/// line between them; past its last — in proportion to the budget. None without a line for it.
pub fn fit_steps(class: crate::run::Class, faction: &str, boss: bool, budget: f32) -> Option<f32> {
    let c = match class {
        crate::run::Class::Foundry => "foundry",
        crate::run::Class::Swarm => "swarm",
    };
    let row = DATA.fit.0.get(&format!("{c}.{faction}.{}", if boss { "boss" } else { "fight" }))?;
    let (first, last) = (row.first()?, row.last()?);
    if budget <= first.0 {
        return Some(first.1 * budget / first.0.max(1e-6));
    }
    if budget >= last.0 {
        return Some(last.1 * budget / last.0.max(1e-6));
    }
    let k = row.iter().position(|p| p.0 >= budget)?;
    let (a, b) = (row[k - 1], row[k]);
    Some(a.1 + (b.1 - a.1) * (budget - a.0) / (b.0 - a.0).max(1e-6))
}

/// The run's finds: the Foundry's modules, the swarm's mutations.
pub fn finds() -> &'static Finds {
    &DATA.finds
}

/// The run's rules: leadership, the swarm's limit, the brood.
pub fn rules() -> &'static RunRules {
    &DATA.rules
}

/// The difficulty curve.
pub fn curve() -> &'static Curve {
    &DATA.curve
}

/// The ways a leader (its key in units.ron) can grow after a boss.
pub fn growth(leader: &str) -> &'static [Growth] {
    DATA.growth.get(leader).map(Vec::as_slice).unwrap_or(&[])
}

/// A growth by its key, whoever's it is.
pub fn growth_by_key(key: &str) -> Option<&'static Growth> {
    DATA.growth.values().flatten().find(|g| g.key == key)
}

/// The key in units.ron of the unit named `name` (the name a template carries).
pub fn unit_key(name: &str) -> Option<&'static str> {
    DATA.units.iter().find(|(_, t)| t.name == name).map(|(k, _)| k.as_str())
}

/// A unit by its key in units.ron.
pub fn unit(key: &str) -> Template {
    DATA.units.get(key).cloned().unwrap_or_else(|| panic!("sim/data/units.ron: no unit \"{key}\""))
}

/// A module by its key in modules.ron: the ability it gives.
pub fn module(key: &str) -> Ability {
    *DATA.modules.get(key).unwrap_or_else(|| panic!("sim/data/modules.ron: no module \"{key}\""))
}

/// An army by its key in armies.ron, every body written out.
pub fn army(key: &str) -> Vec<Template> {
    let entries = DATA.armies.get(key).unwrap_or_else(|| panic!("sim/data/armies.ron: no army \"{key}\""));
    let mut out = vec![];
    for e in entries {
        let mut t = match (&e.unit, e.swarm) {
            (Some(u), _) => unit(u),
            (None, Some((c, f))) => swarm(c, f),
            (None, None) => panic!("sim/data/armies.ron, \"{key}\": a line with neither unit nor swarm"),
        };
        if e.smaller {
            t = t.smaller();
        }
        for m in &e.modules {
            t = t.with(module(m));
            // the picture: the find that gives this module, at level I
            if let Some(f) = DATA.finds.modules.iter().find(|f| f.give.module.as_deref() == Some(m.as_str())) {
                t.mods.push((f.key.clone(), 1));
            }
        }
        for a in &e.abilities {
            t = t.with(*a);
        }
        for k in &e.finds {
            if let Some(f) = DATA.finds.modules.iter().find(|f| &f.key == k) {
                f.give.apply(&mut t);
                t.mods.push((k.clone(), 1));
            }
        }
        out.extend(std::iter::repeat_n(t, e.count));
    }
    out
}

/// Every key the files name, checked: each army's units, swarm forms and modules exist (a test runs it).
pub fn check() -> Result<(), String> {
    for (key, entries) in &DATA.armies {
        for e in entries {
            if let Some(u) = &e.unit {
                if !DATA.units.contains_key(u) {
                    return Err(format!("armies.ron \"{key}\": no unit \"{u}\" in units.ron"));
                }
            }
            if let Some((_, f)) = e.swarm {
                if !DATA.swarm.forms.iter().any(|d| d.form == f) {
                    return Err(format!("armies.ron \"{key}\": no form {f:?} in swarm.ron"));
                }
            }
            if e.unit.is_none() && e.swarm.is_none() {
                return Err(format!("armies.ron \"{key}\": a line with neither unit nor swarm"));
            }
            for m in &e.modules {
                if !DATA.modules.contains_key(m) {
                    return Err(format!("armies.ron \"{key}\": no module \"{m}\" in modules.ron"));
                }
            }
            for k in &e.finds {
                if !DATA.finds.modules.iter().any(|f| &f.key == k) {
                    return Err(format!("armies.ron \"{key}\": no find \"{k}\" in finds.ron"));
                }
            }
        }
    }
    for f in FORMS {
        if !DATA.swarm.forms.iter().any(|d| d.form == f) {
            return Err(format!("swarm.ron: no form {f:?}"));
        }
    }
    // numbers the battle cannot run on: an ability every 0 rounds (a division by zero), a body of no size or health
    let ability = |where_: &str, a: &Ability| match a.every() {
        Some(0) => Err(format!("{where_}: {a:?} — every must be 1 or more")),
        _ => Ok(()),
    };
    let unit_ok = |where_: &str, t: &Template| -> Result<(), String> {
        if !(1..=7).contains(&t.size) || t.hp < 1 {
            return Err(format!("{where_}: \"{}\" — size must be 1–7 and hp 1 or more", t.name));
        }
        t.abilities.iter().try_for_each(|a| ability(where_, a))
    };
    for (key, a) in &DATA.modules {
        ability(&format!("modules.ron \"{key}\""), a)?;
    }
    for (key, t) in &DATA.units {
        unit_ok(&format!("units.ron \"{key}\""), t)?;
    }
    for c in [Caste::Worker, Caste::Soldier] {
        for f in FORMS {
            unit_ok("swarm.ron", &swarm(c, f))?;
        }
    }
    for key in DATA.armies.keys() {
        for t in army(key) {
            unit_ok(&format!("armies.ron \"{key}\""), &t)?;
        }
    }
    let gives = DATA.finds.modules.iter().map(|m| (&m.key, &m.give)).chain(DATA.finds.mutations.iter().flat_map(|m| m.levels.iter().map(move |g| (&m.key, g))));
    for (key, g) in gives {
        if let Some(m) = &g.module {
            if !DATA.modules.contains_key(m) {
                return Err(format!("finds.ron \"{key}\": no module \"{m}\" in modules.ron"));
            }
        }
        for a in g.abilities.iter().chain(&g.better) {
            ability(&format!("finds.ron \"{key}\""), a)?;
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for (leader, list) in &DATA.growth {
        if !DATA.units.contains_key(leader) {
            return Err(format!("growth.ron: no unit \"{leader}\" in units.ron"));
        }
        if list.len() < 2 {
            return Err(format!("growth.ron \"{leader}\": fewer than two to choose from"));
        }
        for g in list {
            let at = format!("growth.ron \"{}\"", g.key);
            if !seen.insert(&g.key) {
                return Err(format!("{at}: the key twice"));
            }
            for give in [&g.leader, &g.army] {
                if let Some(m) = &give.module {
                    if !DATA.modules.contains_key(m) {
                        return Err(format!("{at}: no module \"{m}\" in modules.ron"));
                    }
                }
                for a in give.abilities.iter().chain(&give.better) {
                    ability(&at, a)?;
                }
            }
            for u in &g.units {
                if !DATA.units.contains_key(u) {
                    return Err(format!("{at}: no unit \"{u}\" in units.ron"));
                }
            }
        }
    }
    for m in &DATA.finds.mutations {
        if !DATA.units.contains_key(&m.leader) {
            return Err(format!("finds.ron \"{}\": no leader \"{}\" in units.ron", m.key, m.leader));
        }
        if m.levels.is_empty() || m.levels.len() > 3 {
            return Err(format!("finds.ron \"{}\": one to three levels", m.key));
        }
        if let Some(base) = &m.on {
            match mutation(base) {
                Some(b) if b.leader == m.leader && b.on.is_none() => {}
                _ => return Err(format!("finds.ron \"{}\": grows on \"{base}\", not a mutation of its leader's", m.key)),
            }
            if m.levels.len() != 1 {
                return Err(format!("finds.ron \"{}\": a graft has one level", m.key));
            }
        }
        let mut t = osob();
        m.apply(&mut t, m.max());
        unit_ok(&format!("finds.ron \"{}\"", m.key), &t)?;
    }
    for m in &DATA.finds.modules {
        for f in &m.frames {
            if !DATA.units.contains_key(f) {
                return Err(format!("finds.ron \"{}\": no unit \"{f}\" in units.ron", m.key));
            }
        }
    }
    check_events()?;
    check_unlocks()
}

/// The events: keys once each, two or three options, the leaders, factions, units and flags they name there.
fn check_events() -> Result<(), String> {
    use crate::run::Effect;
    let mut keys = std::collections::BTreeSet::new();
    let mut flags_set = std::collections::BTreeSet::new();
    fn walk<'a>(fx: &'a [Effect], out: &mut Vec<&'a Effect>) {
        for e in fx {
            out.push(e);
            if let Effect::Chance(_, a, b) = e {
                walk(a, out);
                walk(b, out);
            }
        }
    }
    for ev in &DATA.events {
        let at = format!("events.ron \"{}\"", ev.key);
        if !keys.insert(ev.key.as_str()) {
            return Err(format!("{at}: the key twice"));
        }
        if !(2..=3).contains(&ev.options.len()) {
            return Err(format!("{at}: two or three options"));
        }
        if let Some(l) = &ev.leader {
            if !DATA.units.contains_key(l) {
                return Err(format!("{at}: no leader \"{l}\" in units.ron"));
            }
        }
        if let Some(f) = &ev.faction {
            if faction(f).is_none() {
                return Err(format!("{at}: no faction \"{f}\" in run.ron"));
            }
        }
        let mut all = vec![];
        for o in &ev.options {
            walk(o, &mut all);
        }
        for e in all {
            match e {
                Effect::Ally(u) if !DATA.units.contains_key(u) => return Err(format!("{at}: no unit \"{u}\" in units.ron")),
                Effect::Chance(p, _, _) if !(1..=99).contains(p) => return Err(format!("{at}: a chance is 1–99")),
                Effect::Hurt(n) if !(1..=2).contains(n) => return Err(format!("{at}: Hurt is 1 or 2")),
                Effect::Flag(f) => {
                    flags_set.insert(f.clone());
                }
                _ => {}
            }
        }
    }
    for ev in &DATA.events {
        if let Some(n) = &ev.needs {
            if !flags_set.contains(n) {
                return Err(format!("events.ron \"{}\": no event sets the flag \"{n}\"", ev.key));
            }
        }
    }
    Ok(())
}

/// The unlocks: every key a leader, a module, a mutation, an artifact or an event; the steps by growing experience;
/// the start leaves each class two leaders and each pool something to offer.
fn check_unlocks() -> Result<(), String> {
    let u = &DATA.unlocks;
    let mut last = 0;
    for t in &u.tiers {
        if t.xp <= last {
            return Err("unlocks.ron: the steps must need more and more experience".into());
        }
        last = t.xp;
        for k in &t.open {
            let known = DATA.units.contains_key(k)
                || DATA.finds.modules.iter().any(|m| &m.key == k)
                || DATA.finds.mutations.iter().any(|m| &m.key == k)
                || crate::model::Artifact::ALL.iter().any(|a| a.key() == k)
                || DATA.events.iter().any(|e| &e.key == k)
                || DATA.defense.buildings.iter().any(|b| &b.key == k && !b.core && b.leader.is_none());
            if !known {
                return Err(format!("unlocks.ron: \"{k}\" is no leader, module, mutation, artifact, event or building"));
            }
        }
    }
    let shut = u.locked(0);
    for class in [crate::run::Class::Foundry, crate::run::Class::Swarm] {
        let open = class.leader_keys().iter().filter(|k| !shut.iter().any(|s| s == *k)).count();
        if open < 2 {
            return Err(format!("unlocks.ron: fewer than two {class:?} leaders open at the start"));
        }
    }
    for (leader, _) in DATA.units.iter().filter(|(k, _)| DATA.finds.mutations.iter().any(|m| &m.leader == *k)) {
        if pool(leader).filter(|m| !shut.contains(&m.key)).count() < 3 {
            return Err(format!("unlocks.ron: \"{leader}\" keeps fewer than three mutations open at the start"));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the Foundry: frames and leaders
pub fn strazh() -> Template {
    unit("strazh")
}

/// Мудрец, the mage: the spell Разряд (lightning 1–8 +1, range 4), Питание, Замыкание.
pub fn mudrets() -> Template {
    unit("mudrets")
}

pub fn gorn() -> Template {
    unit("gorn")
}

pub fn orudie() -> Template {
    unit("orudie")
}

pub fn mekhanik() -> Template {
    unit("mekhanik")
}

pub fn kamenshchik() -> Template {
    unit("kamenshchik")
}

pub fn otets_kolossa() -> Template {
    unit("otets_kolossa")
}

pub fn izobretatel() -> Template {
    unit("izobretatel")
}

pub fn manyak() -> Template {
    unit("manyak")
}

pub fn zodchiy() -> Template {
    unit("zodchiy")
}

// ---------------------------------------------------------------- modules
pub fn mortira() -> Ability {
    module("mortira")
}

pub fn remont() -> Ability {
    module("remont")
}

pub fn grozovaya_katushka() -> Ability {
    module("grozovaya_katushka")
}

pub fn peregruzka() -> Ability {
    module("peregruzka")
}

pub fn ognenny_shar() -> Ability {
    module("ognenny_shar")
}

pub fn golova_katapulta() -> Ability {
    module("golova_katapulta")
}

// ---------------------------------------------------------------- the Swarm and others
pub fn rabochaya() -> Template {
    unit("rabochaya")
}

pub fn soldat() -> Template {
    unit("soldat")
}

/// Not in the concept's number table yet: a probe for "the swarm's answer to metal".
pub fn zhuk() -> Template {
    unit("zhuk")
}

/// Not in the concept's number table yet: an acid spitter, range 2.
pub fn kislotnik() -> Template {
    unit("kislotnik")
}

pub fn voin() -> Template {
    unit("voin")
}

pub fn many(t: Template, n: usize) -> Vec<Template> {
    vec![t; n]
}

// ---------------------------------------------------------------- armies
pub fn start_otets() -> Vec<Template> {
    army("start_otets")
}

pub fn start_izobretatel() -> Vec<Template> {
    army("start_izobretatel")
}

pub fn start_manyak() -> Vec<Template> {
    army("start_manyak")
}

pub fn start_zodchiy() -> Vec<Template> {
    army("start_zodchiy")
}

pub fn swarm_start() -> Vec<Template> {
    army("swarm_start")
}

pub fn humans_squad() -> Vec<Template> {
    army("humans_squad")
}

// ---------------------------------------------------------------- the reference squad (the yardstick)
// Neutral humans of size 3 with every physical damage type and armor type, so no class profits
// from the yardstick itself. A unit's strength is how many of them it beats half of the time.
pub fn kopeyshchik() -> Template {
    unit("kopeyshchik")
}

pub fn mechnik() -> Template {
    unit("mechnik")
}

pub fn bulavshchik() -> Template {
    unit("bulavshchik")
}

pub fn luchnik() -> Template {
    unit("luchnik")
}

pub fn etalon_types() -> Vec<Template> {
    army("etalon_types")
}

/// `n` fighters of the reference squad: spear, sword, mace, bow, spear, sword…
pub fn etalon(n: usize) -> Vec<Template> {
    let types = etalon_types();
    (0..n).map(|i| types[i % types.len()].clone()).collect()
}

// ---------------------------------------------------------------- the Swarm: castes × forms
/// Health of each form by caste (from swarm.ron; see the `swarm` tool for what each is worth).
pub fn swarm_hp() -> [[i32; 10]; 2] {
    let mut hp = [[0; 10]; 2];
    for (fi, f) in FORMS.iter().enumerate() {
        let d = DATA.swarm.forms.iter().find(|d| d.form == *f).expect("every form in swarm.ron");
        hp[0][fi] = d.hp.0;
        hp[1][fi] = d.hp.1;
    }
    hp
}

/// A swarm body: its caste's numbers, then its form's (swarm.ron).
pub fn swarm(c: Caste, f: Form) -> Template {
    let sw = &DATA.swarm;
    let k = &sw.castes[&c];
    let d = sw.forms.iter().find(|d| d.form == f).unwrap_or_else(|| panic!("sim/data/swarm.ron: no form {f:?}"));
    let soldier = c == Caste::Soldier;
    let mut traits: Vec<Trait> = sw.traits.iter().copied().filter(|t| !d.remove.contains(t)).collect();
    traits.extend(if soldier { &d.add.1 } else { &d.add.0 }.iter().copied());
    Template {
        name: format!("{} ({})", d.name, k.suffix).into(),
        size: k.size,
        hp: if soldier { d.hp.1 } else { d.hp.0 },
        die: (k.die as i32 + d.die) as u32,
        bonus: k.bonus + d.bonus,
        dmg: d.dmg.unwrap_or(k.dmg),
        init: (k.init as i32 + d.init) as u32,
        armor: k.armor + d.armor,
        morale: k.morale,
        speed: (k.speed as i32 + d.speed).max(1) as u32,
        range: d.range.unwrap_or(1),
        armor_type: d.armor_type.unwrap_or(sw.armor_type),
        golem: false,
        traits: traits.into(),
        abilities: if soldier { d.abilities.1.clone() } else { d.abilities.0.clone() },
        mods: vec![],
    }
}

// ---------------------------------------------------------------- the Swarm: leaders
pub fn matka() -> Template {
    unit("matka")
}

pub fn razum() -> Template {
    unit("razum")
}

pub fn pozhiratel() -> Template {
    unit("pozhiratel")
}

pub fn kukushka() -> Template {
    unit("kukushka")
}

// ---------------------------------------------------------------- the Swarm: starting armies
// The Swarm's limit is counted in points: a worker 1, a soldier 3 (1 point ≈ 0.33 of a reference
// fighter). A start is 30 points plus the leader.
pub fn start_matka() -> Vec<Template> {
    army("start_matka")
}

pub fn start_razum() -> Vec<Template> {
    army("start_razum")
}

pub fn start_pozhiratel() -> Vec<Template> {
    army("start_pozhiratel")
}

pub fn start_kukushka() -> Vec<Template> {
    army("start_kukushka")
}
