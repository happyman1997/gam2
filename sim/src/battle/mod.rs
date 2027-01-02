//! The battle: rounds and phases as in docs/CONCEPT.md («Ходы», «Удар и числа»).
//!
//! The parts: `field` (the field from outside the round), `round` (its phases), `movement`, `fear` (and the turn's
//! order, the battle's beginning), `acts` (a body's act), `blows` (the attack and its numbers), `effects` (what blows
//! and the field do beside the numbers), `lasting` (the round's end).

use crate::model::{Ability, Artifact, Build, Dmg, Element, Pair, Template, Trait, Weather};
use crate::rng::Rng;
use std::cmp::Reverse;
use std::collections::VecDeque;

mod acts;
mod blows;
mod effects;
mod fear;
mod field;
mod lasting;
mod movement;
mod round;

/// The field: wide and tall enough for armies of hundreds (a side's zone holds 450 cells, four small bodies to a
/// cell); the no man's land between the zones is 6 cells, as it always was, so armies meet as soon as before.
pub const W: i32 = 36;
pub const H: i32 = 30;
pub const EXHAUSTION_FROM: u32 = 50;
pub const MAX_ROUNDS: u32 = 150;
/// Deployment zone depth for each side.
pub const ZONE: i32 = 15;
/// How near an enemy's close fighter holds a unit in place (Удержание): within it the unit can only close on it.
pub const HOLD: i32 = 2;
/// The defense (docs/DEFENSE.md): the player's army holds its ground left of this column — it goes out only to the
/// enemies that have come this far, and steps back to it after them.
pub const HOLD_X: i32 = 20;
/// What a building of the defense gives the bodies beside it this round (`Unit::aura`): shots a cell farther…
pub const AURA_REACH: u8 = 1;
/// …shots and spells into it half as strong (steam, a wall's cover)…
pub const AURA_COVER: u8 = 2;
/// …its blows set what they hit burning (the forge's heat).
pub const AURA_FIRE: u8 = 4;
/// Тесла-сеть: how far apart two golems of the Inventor's can be for the lightning to run between them, and its die.
pub const TESLA_REACH: i32 = 5;
/// Свита: how far from its side's leader a retinue body keeps (the Father's plate-bearer, the Mother's nurse and
/// praetorian, the Mind's relay).
pub const RETINUE: i32 = 2;
/// Подносчик плит: the most plates it bolts on its leader.
pub const PLATED_MOST: u32 = 6;
/// Мясной мешок: how near its side's Devourer it must fall to be his meal.
pub const LARDER_EAT: i32 = 3;
/// Сборный: the trophies it takes (any other golem two).
pub const HOARD: u8 = 4;
pub const TESLA_DIE: u32 = 4;
/// How many walls a mason lays in a battle (Кладка стены).
pub const LAY_MAX: u8 = 3;
/// The defense (one endless battle, a wave a battle): no more of a side's laid and risen walls stand at once — else
/// the masons and the Architect's blueprint would wall the base up wave by wave.
pub const WALLS_STANDING: usize = 12;
/// Гарнизон: the Architect's army waits behind his walls up to this round at most.
pub const GARRISON_ROUNDS: u32 = 10;
/// Коса-маятник: how many enemies beside the target its swing goes on through.
pub const SWEEP_ARC: usize = 2;
/// Бойницы (the Architect's summit): how far his walls shoot.
pub const LOOPHOLE_WALL: u32 = 4;
/// Захват (the Hive Mind's summit): how far his thought reaches.
pub const CAPTURE_REACH: i32 = 4;
/// What a side's army has done in a battle, for the defense's trials (docs/DEFENSE.md, «Испытания героев»): the enemies
/// its buildings felled, the enemies it muddled and infected, the larvae out of its infected fallen, its Devourer's
/// meals.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tally {
    pub building_kills: u32,
    pub muddled: u32,
    pub infected: u32,
    pub plague_larvae: u32,
    pub meals: u32,
}

/// The ground of a cell (`Battle::ground`): bare, the slime a fallen body of the swarm leaves, the oil a broken
/// machine spills.
pub const GOO: u8 = 1;
pub const OIL: u8 = 2;
/// A frontier's land on a cell (`Battle::land`; docs/DEFENSE.md, «Рубежи»): rock — no one passes nor builds; water —
/// a body on foot that steps in wades no farther that round, no one builds.
pub const ROCK: u8 = 1;
pub const WATER: u8 = 2;
/// Slime fire has dried, or a dry-shelled swarm's fallen: a crust that neither burns nor carries a jolt.
pub const CRUST: u8 = 3;
/// Кадило: how many rounds the smoke holds (awoken, the whole battle).
pub const SMOKE: u32 = 3;
/// Смоляной горшок: how many of the first rounds the enemy's front stands stuck in the tar (held longer, it was
/// worse for the Foundry: the battle waits, and only the Architect's walls gain by it — docs/BALANCE.md, «Артефакты»).
pub const TAR_HOLD: u32 = 1;
/// How many artifacts there are (`Battle::marks`).
const ARTS: usize = Artifact::ALL.len();
/// How many scraps the Maniac pulls out of the oil a battle, how much the Devourer heals a cell of oil it drinks.
pub const SCRAP_MAX: u8 = 3;
pub const OIL_DRINK: i32 = 3;
/// Rounds a patch of oil burns once it is set alight.
pub const OIL_BURNS: u8 = 3;
/// How far a jolt runs through the slime from where it struck (cells), and what share of it reaches the others.
pub const SURGE_REACH: u32 = 3;
/// Ночь: how far a shooter sees what neither burns nor glows.
pub const NIGHT_SIGHT: i32 = 2;
/// Ненасытность: how much the leeches bring a Devourer at full health makes one meal.
pub const GORGE: u32 = 8;
/// Цепная пила: how much deeper each blow in a row at the same one bites, and how deep it goes.
pub const SAW_BITE: i32 = 3;
pub const SAW_DEEP: i32 = 9;
/// Магнит: how far it pulls from.
pub const MAGNET_REACH: i32 = 3;
/// Ноги-пилы: the cut's die (slashing).
pub const SAW_LEGS_DIE: u32 = 4;
/// Пружинный рывок: how far it springs.
pub const SPRING_REACH: i32 = 6;
/// Развёртывание: how near an enemy deploys a construction golem.
pub const DEPLOY_NEAR: i32 = 3;
/// Бойницы: how much farther the tower shoots.
pub const LOOPHOLE_REACH: u32 = 2;
/// Громовая вышка: how often, how far.
pub const TOWER_EVERY: u32 = 2;
pub const TOWER_REACH: i32 = 4;
/// Смоляной котёл: how often, how deep before it.
pub const CAULDRON_EVERY: u32 = 3;
pub const CAULDRON_DEPTH: i32 = 2;
/// Подъёмная стрела: how often, how far it sets the lifted one down.
pub const CRANE_EVERY: u32 = 3;
pub const CRANE_REACH: i32 = 2;
/// Полевая кузня: how often, how far, how much.
pub const FORGE_EVERY: u32 = 2;
pub const FORGE_REACH: i32 = 2;
pub const FORGE_MEND: i32 = 6;
/// The Devourer at his second stage: his size on the field (3×3 cells).
pub const DEVOURER_BIG: u32 = 6;
/// Гаснет: how many rounds the firebox stays out.
pub const DOUSE: u32 = 2;
/// Once-a-battle modules spent (`Unit::once` bits): Огненная стена.
const ONCE_FIREWALL: u8 = 1;
/// Сопла: the dash spent.
const ONCE_NOZZLES: u8 = 2;
/// Огненный смерч: the firestorm raised.
const ONCE_STORM: u8 = 4;
/// Сопла: the farthest a dash goes.
const DASH: i32 = 4;
/// Скачущее ядро: the bounces after the hit.
const BOUNCES: usize = 3;
/// Огненный смерч: the fires (burning cells and burning bodies) within `STORM_REACH` cells that it takes to raise one,
/// and the rounds it roams.
const STORM_FIRES: usize = 2;
const STORM_REACH: i32 = 3;
const STORM_ROUNDS: u32 = 3;
/// Бомба с фитилём: rounds the fuse hisses before the bomb bursts.
pub const FUSE: u32 = 2;
/// Гроза: strikes from the sky a round. Землетрясение: the ground splits every this many rounds, at most this often.
pub const STRIKES: u32 = 2;
pub const QUAKE_EVERY: u32 = 4;
pub const RIFTS: u32 = 3;
/// Зов стаи: how many wolves one caller keeps on the field at once — a boss no one breaks does not pour them in behind
/// the defense without end.
pub const CALLED: usize = 4;
/// Кегли: how many bodies a knocked one can bowl over in a row.
pub const BOWL: u32 = 3;
/// Обложен: how many enemies close to the Warden cost it no armor; every one more takes a point off.
pub const BESET_FREE: usize = 2;
/// The block an army of the usual size stands in: as deep and as tall as the whole zone once was. A bigger army
/// widens it in the same proportions, up to the whole zone.
pub const BLOCK: (i32, i32) = (6, 14);

/// What a mimic swarm has taken up from the machines it saw fall (Мимикрия).
pub const MIMIC_SHOCK: u8 = 1;
pub const MIMIC_FIRE: u8 = 2;
pub const MIMIC_SHELL: u8 = 4;
pub const MIMIC_BLUNT: u8 = 8;
pub const MIMIC_MEND: u8 = 16;
pub const MIMIC_EDGE: u8 = 32;

/// Side length of the square a unit occupies.
pub fn footprint(size: u32) -> i32 {
    match size {
        0..=4 => 1,
        5 => 2,
        6 => 3,
        _ => 4,
    }
}

/// Share of a cell (out of 4): size 1 — up to 4 per cell, size 2 — up to 2, bigger — alone.
fn cell_cost(size: u32) -> u8 {
    match size {
        1 => 1,
        2 => 2,
        _ => 4,
    }
}

/// What a body takes of the swarm's limit: a small one 1, a mid 3, a big 6, more 10.
pub fn body_points(t: &Template) -> u32 {
    match t.size {
        0 | 1 => 1,
        2 => 3,
        3 => 6,
        _ => 10,
    }
}

/// A body of the Foundry: a golem, or one of its leaders in their machines (they break, spill oil, are taken apart).
pub fn machine(t: &Template) -> bool {
    t.golem || matches!(t.name.as_ref(), "Изобретатель" | "Маньяк" | "Зодчий" | "Отец колосса")
}

pub fn rect_dist(ax: i32, ay: i32, af: i32, bx: i32, by: i32, bf: i32) -> i32 {
    let dx = (bx - (ax + af - 1)).max(ax - (bx + bf - 1)).max(0);
    let dy = (by - (ay + af - 1)).max(ay - (by + bf - 1)).max(0);
    dx.max(dy)
}

fn center_d2(ax: i32, ay: i32, af: i32, bx: i32, by: i32, bf: i32) -> i32 {
    let (acx, acy) = (2 * ax + af - 1, 2 * ay + af - 1);
    let (bcx, bcy) = (2 * bx + bf - 1, 2 * by + bf - 1);
    (acx - bcx).pow(2) + (acy - bcy).pow(2)
}

/// What a unit is for, read from its numbers and traits — where the automatic formation stands it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Role {
    /// A big leader who fights in melee and keeps up (Пожиратель): first, in the middle of the front.
    LeaderFront,
    /// Any other leader — shoots, lays, is slow or small (Матка, Разум улья, Чума): the middle of the back
    /// rank, taken before the shooters fill it.
    LeaderBack,
    /// Holds the line: a shield, thorns, curling up, heavy armour.
    Front,
    /// Melee that deals the damage: the front, beside the shields.
    Strike,
    /// Flies, leaps or runs fast: the ends of the front.
    Flank,
    /// Does not attack, mends or feeds the others: just behind the front.
    Support,
    /// Shoots or casts: the back ranks.
    Ranged,
}

pub fn role(t: &Template) -> Role {
    if t.has(Trait::Leader) {
        return if t.range <= 1 && t.speed >= 2 && t.size >= 5 && !t.has(Trait::NoAttack) { Role::LeaderFront } else { Role::LeaderBack };
    }
    if t.range > 1 || t.has(Trait::Caster) {
        Role::Ranged
    } else if t.has(Trait::NoAttack) {
        Role::Support
    } else if t.has(Trait::Flyer) || t.has(Trait::Leap) || t.speed >= 4 {
        Role::Flank
    } else if t.has(Trait::Zaslon)
        || t.has(Trait::CurlUp)
        || t.traits.iter().any(|x| matches!(x, Trait::Thorns { .. }))
        || t.armor >= 4
    {
        Role::Front
    } else {
        Role::Strike
    }
}

const DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Unit {
    pub id: usize,
    pub side: u8,
    pub t: Template,
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    pub armor: i32,
    pub alive: bool,
    pub on_field: bool,
    pub fleeing: bool,
    pub stunned: bool,
    pub burn: u32,
    /// What the defense's buildings beside it give it this round (`AURA_*` bits), set by the defense before the round.
    pub aura: u8,
    pub plates: u32,
    pub intercept_used: bool,
    /// Poison still to come; 10% of it (at least 1) each round.
    pub poison: i32,
    /// Attacks miss up to and including this round (Вспышка светляка).
    pub blind_until: u32,
    /// The round acid last ate at its armor (one point a round at most, however many hit it).
    pub corroded: u32,
    /// Round the unit appeared in: summons do not act in it.
    pub born: u32,
    pub charged: bool,
    pub kills: u32,
    /// Enemies the Devourer has eaten this battle — its own kills and every enemy that fell beside it.
    pub meals: u32,
    /// Its place in the army it was deployed from (None for one summoned in the battle).
    pub src: Option<usize>,
    pub growth: u32,
    pub last_meal: u32,
    /// Side whose larvae hatch from this unit when it dies (Чума).
    pub infected: Option<u8>,
    pub curled: bool,
    /// Silent (no spells, no modules) up to and including this round (Замыкание).
    pub silenced_until: u32,
    /// Hits twice as hard in this round (Перегрузка).
    pub overloaded: u32,
    /// Glued to its cell: cannot walk up to and including this round (Плевок паука).
    pub glued_until: u32,
    /// Has split once already (Почкование): a body buds only the first time it is wounded.
    pub budded: bool,
    /// Помутнение: till this round it strikes its own.
    pub muddled: u32,
    /// Half torn out of the enemy's web: the next action frees it.
    pub struggling: bool,
    /// Marked by a puppeteer's blow (Кукловод): falling, it rises for that side.
    pub hooked: Option<u8>,
    /// The Devourer's belly: whom it has swallowed (Глотает целиком).
    pub belly: Option<usize>,
    /// Swallowed: inside whom it is (off the field, alive).
    pub inside: Option<usize>,
    /// Parts bolted on it by the Maniac this battle (Трофеи).
    pub trophies: u8,
    /// Walls a mason has laid this battle (scraps the Maniac has pulled out of oil).
    pub laid: u8,
    /// Its kind among those the Hive Mind can remember (`model::KNOWN`), if it is one of them.
    pub kind: Option<u8>,
    /// Fallen into the earthquake's crack: walks no farther up to and including this round.
    pub stuck_until: u32,
    /// A boss gone into its second phase; one Живучий that has cheated death once.
    pub phased: bool,
    pub defied: bool,
    /// Мученик: +1 to every blow for each chaplain of its side that fell within 2 cells of it.
    pub zeal: i32,
    /// Its health as the round began (Песочные часы), whether its time has turned back already; the Colossus's
    /// plates fallen off so far (Сброс плит).
    pub hp_round: i32,
    pub rewound: bool,
    pub shed: u8,
    /// Почкование: 1 — a bud, 2 — a bud grown to a whole body (the mutation's third level).
    pub bud: u8,
    /// Стрекот: the round the chirr of the bodies round it shook it.
    pub shaken: u32,
    /// Ржа: how many points its blade has dulled by (at most 3).
    pub dulled: u8,
    /// What the last blow that struck it was (Собирается снова: fire or a blunt blow breaks a skeleton for good).
    pub last_dmg: Option<Dmg>,
    /// A corpse used up: raised by the Necromancer, or eaten.
    pub spent: bool,
    /// Зов стаи: the one that called it onto the field (the Master of the Thicket's wolves) — `CALLED` of them at most
    /// alive at once.
    pub called_by: Option<usize>,
    /// Цепь каторжника: chained up to this round (it killed one that carried the chain).
    pub shackled: u32,
    /// Its modules a level up from an Inventor's augment (once: a new battle's start does not raise them again).
    pub augmented: bool,
    /// A sergeant's or an alpha's last close blow: whom those of his beside him strike too.
    pub focus: Option<usize>,
    /// Второе сердце: the Colossus's heart has beaten once this battle; his quake is owed at once.
    pub hearted: bool,
    pub heart_quake: bool,
    /// Мясорубка: the round the Maniac acts first and strikes twice (the one after his kill).
    pub frenzy: u32,
    /// Многоствольник: how many barrels turn (1–3) and the round they last fired.
    pub spin: u8,
    pub spun: u32,
    /// Цепная пила: whom it is biting into and how deep (+3, +6, up to +9).
    pub bite_on: Option<usize>,
    pub bite: i32,
    /// The one whose blow killed it (Месть выводка: its larva hatches there).
    pub slain_by: Option<usize>,
    /// Ненасытность: what the leeches brought the Devourer past his full health, toward his next meal.
    pub gorged: u32,
    /// Клешня: the enemy it holds — till its next grab, while beside it.
    pub grip: Option<usize>,
    /// Раскалённая броня: the round it last set a striker alight (one a round).
    pub hot_at: u32,
    /// Удержание: held, it is going round its own to its holder, up to this round (it keeps on, not turns back).
    pub rounding: u32,
    /// Отражатель: its one reflection is spent (a battle's, a wave's in the defense).
    pub reflected: bool,
    /// Якорь: rooted for good — an enemy came beside it (a battle's, a wave's in the defense).
    pub rooted: bool,
    /// A construction golem deployed (a building now: it walks no more, nothing moves it).
    pub deployed: bool,
    /// Гаснет: its firebox out — heat and fire modules silent up to and including this round.
    pub doused_until: u32,
    /// Ноги-пилы: the round a saw last cut it (one cut a round).
    pub sawn: u32,
    /// Пресс: its one crush is spent.
    pub pressed: bool,
    /// Once-a-battle modules spent (`ONCE_*` bits): the wall of fire.
    pub once: u8,
    /// Кран: the golems it has caught this battle.
    pub hoists: u8,
    /// Раскалённые клинки: the round its blows set alight all they strike.
    pub blazing: u32,
    /// Маслёнка: the round it acts first of all.
    pub greased: u32,
    /// Масляный бак: doused with oil — it burns twice as hard.
    pub soaked: bool,
    /// Жадная топка: the burning enemies its firebox has swallowed toward its next fireball.
    pub furnace: u8,
    /// Колёса-жернова: the way it rolls, a step on each axis ((0, 0) — none: it is set at its goal).
    pub roll: (i32, i32),
}

impl Unit {
    pub fn fp(&self) -> i32 {
        footprint(self.t.size)
    }
    pub fn present(&self) -> bool {
        self.alive && self.on_field
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Round(u32),
    Move { u: usize, x: i32, y: i32 },
    Hit { a: usize, t: usize, dmg: i32 },
    Absorbed { t: usize },
    Kill { t: usize },
    Flee { t: usize },
    Left { t: usize },
    Heal { u: usize, t: usize, amount: i32 },
    Knockback { t: usize },
    Burn { t: usize, dmg: i32 },
    Poison { t: usize, dmg: i32 },
    Summon { u: usize },
    Mark { t: usize },
    Blind { t: usize },
    Glue { t: usize },
    /// Stunned: skips its next attack (Сотрясение).
    Stun { t: usize },
    /// A module or a form's gift goes off: who, which, and on whom (an enemy it aims at, an ally it serves, or itself
    /// for what spreads round it). Only for the picture: its hits, heals and states come as their own events.
    Cast { u: usize, kind: Cast, t: usize },
    /// Бросок титана: `u` hurls `t` from where it was grabbed, `(fx, fy)`, and it lands at `(x, y)`.
    Thrown { u: usize, t: usize, fx: i32, fy: i32, x: i32, y: i32 },
    /// Тесла-сеть: lightning runs between `a` and `b` this round.
    Arc { a: usize, b: usize },
    /// Подмена: `a` (the swarm's) and `b` (the enemy's) swap places in a flash — from where they stood, `(ax, ay)` and
    /// `(bx, by)`; where they land is in the round's states.
    Swap { a: usize, b: usize, ax: i32, ay: i32, bx: i32, by: i32 },
    /// Глотает целиком: `u` swallows `t` (it leaves the field, into the belly).
    Swallow { u: usize, t: usize },
    /// `t` bursts out of the one that swallowed it, which has fallen.
    Burst { t: usize },
    /// Метаморфоз: the larva `from` pupates and comes out as `to` (a new body in its place).
    Morph { from: usize, to: usize },
    /// Кегли: the knocked `a` crashes into `b` and bowls it over.
    Bump { a: usize, b: usize },
    /// A jolt runs from `t` through the slime it stands in (the others in it are hit by their own `Hit`s).
    Surge { t: usize },
    /// Гроза: lightning from the sky strikes `t`.
    Strike { t: usize },
    /// Землетрясение: the ground splits along column `x`, top to bottom.
    Rift { x: i32 },
    /// What the field does to `t` (a strike from the sky, a fall into a rift): `dmg` with no one striking.
    Nature { t: usize, dmg: i32 },
    /// A boss `u` at half its health goes into its second phase.
    Phase { u: usize },
    /// Живучие: a blow that should have killed `t` leaves it on 1.
    Defy { t: usize },
    /// Песочные часы: `t`'s time turns back to the round's start.
    Rewind { t: usize },
    /// Кокон: the Plague `t` pupates instead of dying.
    Cocoon { t: usize },
    /// Знамя: the banner of `u`'s army rises (`u`: the one that picked it up).
    Banner { u: usize },
    /// Колокол тревоги: `u` rings.
    Bell { u: usize },
    /// Помутнение: `t` strikes its own (or no one) this round.
    Muddled { t: usize },
    /// Бомба с фитилём: a bomb on the cell `(x, y)`, its fuse hissing — `left` rounds to go; 0: it bursts.
    Bomb { x: i32, y: i32, left: u32 },
    /// Огненный смерч: a firestorm on the cell `(x, y)`, `left` rounds more to roam (0 — it dies down).
    Storm { x: i32, y: i32, left: u32 },
}

/// What goes off in an `Event::Cast`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cast {
    /// Захват (the Hive Mind): the enemy `t` is the swarm's now.
    Capture,
    /// Перегрузка: the ally hits twice as hard this round.
    Overload,
    /// Огненный шар: on the target's cell and round it.
    Fireball,
    /// Сотрясение: the ground round the caster.
    Quake,
    /// Маньяк: a module bolted on an ally.
    Tinker,
    /// Мортира: a shell on the target's cell and round it.
    Volley,
    /// Светляк: a flash round itself.
    Flash,
    /// Паук-плевун: a gob on the target.
    Spit,
    /// Грозовая катушка, Голова-катапульта: one bolt or stone at the target.
    Bolt,
    /// Картечь: a blast at the enemies beside it.
    PointBlank,
    /// The Devourer eats one fallen beside it (`t`: the eaten).
    Devour,
    /// The Devourer at its third stage tramples all small ones beside it with one blow.
    Trample,
    /// Жар горна: the Forge's heat sets an enemy beside it alight.
    Kindle,
    /// Бросок титана: the thrown body comes down on the target's place (`t`: the thrown).
    Hurl,
    /// Трофеи: the Maniac bolts a part torn off a fallen enemy on the golem `t`.
    Trophy,
    /// Эпидемия: the infection passes from `u` to `t`, one of its own beside it (or, as the battle begins, from the
    /// Plague to `t`).
    Contagion,
    /// Кладка стены, Чертёж: a wall `t` rises.
    Lay,
    /// Подъём мёртвых: the Necromancer raises the fallen `t`.
    Raise,
    /// Зов чащи: a wolf `t` comes out of the woods at the Master's call.
    Call,
    /// Молитва: the chaplain prays — its own round it mend.
    Pray,
    /// Мученик: the fallen chaplain's own round him mend and take heart (`u`: the chaplain).
    Martyr,
    /// Корни: roots come up round the Master of the Thicket and hold the enemies near him.
    Roots,
    /// An artifact's habit goes off on `t` (the drum's turned enemy, the chained killer, the trapped, the tar, the
    /// blinded shooter).
    Relic { a: Artifact },
    /// Плечевая турель: a shot from the shoulder at `t`.
    Turret,
    /// Клешня на плече: `t` grabbed and held.
    Claw,
    /// Ракетный короб: a rocket on `t`'s cell and round it.
    Rockets,
    /// Гарпун: `t` harpooned and dragged to `u` (its flight is the `Thrown` before it).
    Harpoon,
    /// Пневмомолот: a pile-drive at `t`.
    Piledriver,
    /// Магнит: `t` pulled up to `u`.
    Magnet,
    /// Отталкивание: `u` throws back all the enemies beside it.
    Repel,
    /// Отражатель: the blow at `u` comes back at `t`.
    Reflect,
    /// Отбойник: `t` crushed against what stands behind it — the blow double.
    Breaker,
    /// Ноги-пилы: `u` rolling past cuts `t`.
    SawCut,
    /// Гусеницы: `u` rolls over `t`.
    Crush,
    /// A construction golem `u` deploys.
    Deploy,
    /// Смоляной котёл: boiling tar poured before `u` (`t`: one caught in it).
    Cauldron,
    /// Пресс: `t` crushed.
    Press,
    /// Громовая вышка: lightning at `t`.
    Tower,
    /// Подъёмная стрела: `t` lifted out of the fight.
    Crane,
    /// Полевая кузня: `t` mended.
    Forge,
    /// Гаснет: `u`'s firebox put out.
    Douse,
    /// Разряд в землю: the ground round `u` jolts.
    Discharge,
    /// Огненная стена: a wall of fire laid under `t`'s feet.
    Firewall,
    /// Раскалённые клинки: the golem `t`'s blades glow this round.
    Blades,
    /// Паровой свисток: `u` shrieks.
    Whistle,
    /// Пасть топки: fire breathed at `t` and those beside it.
    Breath,
    /// Жадная топка: the burning `t` fallen by it feeds `u`'s firebox.
    Gulp,
    /// Бомба с фитилём: a bomb thrown onto `t`'s cell.
    Bomb,
    /// Маслёнка: `t` oiled — it acts first next round.
    Grease,
    /// Сварка: `t` welded up.
    Weld,
    /// Масляный бак: `t` doused with oil.
    Oil,
    /// Кран: `t`, falling beside `u`, caught and set on its feet.
    Hoist,
    /// Дымовая труба: the shot at `t` lost in `u`'s smoke.
    Smoke,
    /// Калёное ядро: the ball rolls on past `t`, a burning trail behind it.
    Hotshot,
    /// Сопла: `u` dashes at `t` on a jet of fire.
    Nozzles,
    /// Скачущее ядро: the ball bounces off `u` on to `t`.
    Bounce,
    /// Огненный смерч: the fires by `u` merge into a firestorm (`Event::Storm`).
    Storm,
    /// Щит-купол: `t`'s shot breaks on `u`'s dome.
    Dome,
    /// Кочерга: `t` thrown by `u` into the fire.
    Poker,
    /// Котёл-бомба: `u`, broken, blows up.
    CoreBlast,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    /// `Some(side)` or `None` for a draw (both gone, or the round limit).
    pub winner: Option<u8>,
    pub rounds: u32,
    /// Share of the side's total health left on living units.
    pub hp_left: [f32; 2],
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Grid {
    used: Vec<u8>,
    side: Vec<i8>,
    /// The size of those sharing a cell: small ones and big ones never stand in one cell together.
    size: Vec<u8>,
    /// The defense's buildings, on a layer of their own: the side whose building stands on a cell, -1 none. Its own
    /// walk through it (a gate for them), the enemy does not get in.
    block: Vec<i8>,
    /// A frontier's land: 0 bare, `ROCK`, `WATER`.
    land: Vec<u8>,
}

impl Grid {
    fn new() -> Self {
        let n = (W * H) as usize;
        Grid { used: vec![0; n], side: vec![-1; n], size: vec![0; n], block: vec![-1; n], land: vec![0; n] }
    }
    fn idx(x: i32, y: i32) -> usize {
        (y * W + x) as usize
    }
    fn can_place(&self, side: u8, size: u32, x: i32, y: i32) -> bool {
        self.can_place_cap(side, size, x, y, 4)
    }
    /// As can_place, with at most `cap` of a cell taken (two small ones to a cell against area blows).
    fn can_place_cap(&self, side: u8, size: u32, x: i32, y: i32, cap: u8) -> bool {
        let f = footprint(size);
        let c = cell_cost(size);
        if x < 0 || y < 0 || x + f > W || y + f > H {
            return false;
        }
        for yy in y..y + f {
            for xx in x..x + f {
                let i = Grid::idx(xx, yy);
                if self.land[i] == ROCK {
                    return false;
                }
                if self.side[i] != -1 && self.side[i] != side as i8 {
                    return false;
                }
                if self.block[i] != -1 && self.block[i] != side as i8 {
                    return false; // the enemy's building
                }
                if self.used[i] + c > cap.max(c) {
                    return false;
                }
                if self.used[i] > 0 && self.size[i] != size as u8 {
                    return false; // a big one does not squeeze in among small ones, nor small ones among big
                }
            }
        }
        true
    }
    fn add(&mut self, side: u8, size: u32, x: i32, y: i32) {
        let f = footprint(size);
        for yy in y..y + f {
            for xx in x..x + f {
                let i = Grid::idx(xx, yy);
                self.used[i] += cell_cost(size);
                self.side[i] = side as i8;
                self.size[i] = size as u8;
            }
        }
    }
    /// Whether a building of `size` goes at `(x, y)`: on the field, nobody and no building on its cells.
    fn can_build(&self, size: u32, x: i32, y: i32) -> bool {
        let f = footprint(size);
        if x < 0 || y < 0 || x + f > W || y + f > H {
            return false;
        }
        (y..y + f).all(|yy| (x..x + f).all(|xx| {
            let i = Grid::idx(xx, yy);
            self.used[i] == 0 && self.block[i] == -1 && self.land[i] == 0
        }))
    }
    fn add_block(&mut self, side: u8, size: u32, x: i32, y: i32) {
        let f = footprint(size);
        for yy in y..y + f {
            for xx in x..x + f {
                self.block[Grid::idx(xx, yy)] = side as i8;
            }
        }
    }
    fn sub_block(&mut self, size: u32, x: i32, y: i32) {
        let f = footprint(size);
        for yy in y..y + f {
            for xx in x..x + f {
                self.block[Grid::idx(xx, yy)] = -1;
            }
        }
    }
    fn sub(&mut self, size: u32, x: i32, y: i32) {
        let f = footprint(size);
        for yy in y..y + f {
            for xx in x..x + f {
                let i = Grid::idx(xx, yy);
                self.used[i] -= cell_cost(size);
                if self.used[i] == 0 {
                    self.side[i] = -1;
                    self.size[i] = 0;
                }
            }
        }
    }
}

/// Бомба с фитилём: a bomb lying on the cell `(x, y)`, its fuse hissing till round `at`; thrown by `by` of `side`.
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Bomb {
    x: i32,
    y: i32,
    at: u32,
    by: usize,
    side: u8,
    die: u32,
    bonus: i32,
}

/// Огненный смерч: a firestorm on the cell `(x, y)`, raised by `by` of `side`, `left` rounds more to roam.
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Storm {
    x: i32,
    y: i32,
    left: u32,
    by: usize,
    side: u8,
}

#[derive(Default)]
struct Hit {
    attacker: usize,
    target: usize,
    raw: i32,
    dmg: Dmg,
    probivnoy: bool,
    /// Метка under the Hive Mind: struck where the armor parts — the armor holds nothing.
    gaps: bool,
    melee: bool,
    knock: bool,
    venom: u32,
    infect: bool,
    ignite: bool,
    /// The blow stuns: the target skips its next attack (not the unstoppable).
    stun: bool,
    /// Knocked back away from this one rather than from the attacker (the body the Colossus hurled down on them).
    from: Option<usize>,
    /// Отбойник: it knocks back, or, no room behind, it strikes double.
    breaker: bool,
}

/// Матёрый: the most ranks that carry a blow on (`Battle::carry_on`): at the third, seven bodies beside the struck one —
/// as many as stand round a body.
pub const SEASONED_MOST: u32 = 3;

/// Голод ведёт (Пир): how far a hungry body looks for meat, how far past the line it goes for it, and how near an
/// enemy must be to keep it at its fight instead.
pub const LARDER_REACH: i32 = 4;
pub const LARDER_PAST: i32 = 3;
pub const LARDER_CALM: i32 = 3;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Battle {
    pub units: Vec<Unit>,
    /// The units still alive, in their order — a superset (it is thinned at each round's start; the dead never come
    /// back): the enemies are looked for among these, not among all the fallen of a long battle.
    live: Vec<usize>,
    /// Of `live`, those that hold others' nerve (`morale_key`): a sergeant, a pack's alpha, a praying chaplain, the
    /// Hive Mind and its will — the fear of every struck body looks among these, not the whole field.
    keys: Vec<usize>,
    /// The habits' levels of the fallen thinned out of `live`, per side (a side's level counts its fallen too).
    gone: [Vec<(Trait, u32)>; 2],
    grid: Grid,
    rng: Rng,
    pub round: u32,
    #[serde(with = "log_on")]
    pub log: Option<Vec<Event>>,
    /// Target marked by each side's Hive Mind.
    mark: [Option<usize>; 2],
    /// Якорь: whether a side has an anchor on the field (read as the battle begins).
    anchored: [bool; 2],
    /// The way-finding's own scratch (kept to spare an allocation a step): what each place costs to fight from, the
    /// first step of the way to each place; between two ways all of it blank (only the places a way `touched` are
    /// blanked after it — blanking the whole field each time was a tenth of a defense). Not saved.
    #[serde(skip)]
    aim: Vec<u8>,
    #[serde(skip)]
    hold: Vec<u8>,
    #[serde(skip)]
    first: Vec<(i32, i32)>,
    #[serde(skip)]
    touched: Vec<usize>,
    #[serde(skip)]
    ways: std::collections::VecDeque<(i32, i32, i32)>,
    /// Bodies that died live-bearing, per side: every third gives a larva (a whole swarm of them would double itself).
    births: [u32; 2],
    /// Midge bodies fallen, per side: every third becomes a cloud.
    clouds: [u32; 2],
    /// Восставшие: how many bodies of each side with the mutation have fallen.
    risen: [u32; 2],
    /// What each side's mimics have taken up from the last machine they broke (Мимикрия): one of `MIMIC_*`.
    mimicry: [u8; 2],
    /// The web on each cell: the side that spun it, -1 none (Паутина).
    web: Vec<i8>,
    /// The honey on each cell: the side whose dead flooded it, -1 none (Медовые соты).
    honey: Vec<i8>,
    /// Гарнизон of each side this round's movement (worked out once as it begins).
    garrison: [bool; 2],
    /// Память роя: the kinds of enemy each side's swarm remembers (`model::KNOWN` indexes), from its leader's traits.
    memory: [Vec<u8>; 2],
    /// Who each side's Devourer has eaten this battle (for its run: Ты — то, что ты ешь).
    pub eaten: [Vec<usize>; 2],
    /// The sky over the battle.
    pub weather: Weather,
    /// What lies on each cell: 0 bare, `GOO`, `OIL`.
    ground: Vec<u8>,
    /// Burning oil on each cell: rounds it still burns (0 none).
    flames: Vec<u8>,
    /// The cracks the earthquake has opened.
    rift: Vec<bool>,
    rifts: u32,
    /// A frontier's cracks (no quake opens or closes them), its oil's cells (it seeps up again with every wave).
    faults: Vec<bool>,
    seeps: Vec<usize>,
    /// Each side's sets of finds (`Element::bit`), from its leader's traits.
    sets: [u16; 2],
    /// The Inventor-boss's net overcharged (his second phase).
    overcharge: [bool; 2],
    /// How many of each side's army stood as the battle began; whether it came with a banner, whether the banner
    /// has risen (Знамя).
    army0: [usize; 2],
    bannered: [bool; 2],
    banner: [bool; 2],
    /// What each side's artifacts did this battle, by `Artifact::idx` — toward their awakening in the run.
    pub marks: [[u32; ARTS]; 2],
    /// Each side's artifacts awoken (`Artifact::idx` bits), its hidden pairs made (`Pair` bits), and the leader's
    /// artifacts it came with (the tar, the censer) — from its bodies' traits as the battle begins.
    woke: [u16; 2],
    bonds: [u8; 2],
    carry: [u16; 2],
    /// Медвежий капкан: the round each side's trap last caught someone (0 — not yet).
    sprung: [u32; 2],
    /// Enemies that ran this round within the drum's reach: they come over once the round's step is done.
    turning: Vec<usize>,
    /// The defense's endless battle (docs/DEFENSE.md): no round limit, no exhaustion, it never ends by itself — the
    /// defense ends it when the core falls.
    pub endless: bool,
    /// The player's army (side 0) holds its ground left of `HOLD_X` this round (the defense says when: as a wave
    /// comes, and with no enemy on the field); else it goes out after the enemy wherever it stands.
    pub holding: bool,
    /// The round before the battle began: 0, or, in the defense, the round before the last wave came (a wave is a
    /// battle — what happens as a battle begins happens again as each wave comes).
    began: u32,
    /// The swarm's limit in the defense, per side: past it no larva hatches — out of an enemy's body (the Plague's,
    /// the puppeteer's, a parasite's), a web's cocoon, a viviparous body, a brood — and the points each side holds
    /// this round.
    pub cap: [Option<u32>; 2],
    /// What each side's army has done in the battle (the defense's trials, docs/DEFENSE.md «Испытания героев»).
    pub tally: [Tally; 2],
    /// Сытый рой (the Devourer's way): the side's Devourer does not grow.
    pub stunted: [bool; 2],
    /// Пир (the defense, the Devourer's stomach): the corpses lying on the field by cell (-1: none), laid out by the
    /// defense before each round while the feast is on (empty: it is not) — the hungry of side 0 go to them
    /// (Голод ведёт, `go_to_larder`).
    pub larder: Vec<i32>,
    /// Пир: the stages a body may grow at the feast (the stomach's level) — one grown as far goes for no more meat.
    pub larder_stages: u32,
    /// Колосс держит ворота (the defense, the Father's dock): this body holds the enemies this many cells further than
    /// `HOLD` — the wave cannot slip past the giant to the towers behind him.
    pub gate: Option<(usize, i32)>,
    /// Чумной двор (the Plague's way): an infected enemy of the side's falling lets out twice the larvae.
    pub yard: [bool; 2],
    /// Мёртвое гниёт: the side's Plague stands (as the round's end found it) — her sickness takes the undead too.
    pub plague_up: [bool; 2],
    held: [u32; 2],
    /// «В атаку!» (the defense): side 0's army goes for everyone a step faster — no line, no waiting behind walls
    /// or behind its own.
    pub charge: bool,
    /// The damage each unit has done with its blows (and the defense's buildings with their deeds), for the defense's
    /// summary of a battle.
    pub dealt: Vec<i32>,
    /// Бомба с фитилём: the bombs lying on the field, their fuses hissing.
    bombs: Vec<Bomb>,
    storms: Vec<Storm>,
}

/// A battle put away keeps whether its events were being told, not the events (a round's, let go as it is shown).
mod log_on {
    use super::Event;
    pub fn serialize<S: serde::Serializer>(l: &Option<Vec<Event>>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bool(l.is_some())
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<Event>>, D::Error> {
        Ok(<bool as serde::Deserialize>::deserialize(d)?.then(Vec::new))
    }
}

impl Default for Grid {
    fn default() -> Self {
        Grid::new()
    }
}

impl Default for Battle {
    fn default() -> Self {
        Battle::new(0)
    }
}

impl Battle {
    pub fn new(seed: u64) -> Self {
        let n = (W * H) as usize;
        Battle {
            units: vec![],
            live: vec![],
            keys: vec![],
            gone: [vec![], vec![]],
            grid: Grid::new(),
            rng: Rng::new(seed),
            round: 0,
            log: None,
            mark: [None, None],
            anchored: [false, false],
            aim: vec![],
            hold: vec![],
            first: vec![],
            touched: vec![],
            ways: Default::default(),
            births: [0, 0],
            clouds: [0, 0],
            risen: [0, 0],
            mimicry: [0, 0],
            web: vec![-1; n],
            honey: vec![-1; n],
            garrison: [false; 2],
            memory: [vec![], vec![]],
            eaten: [vec![], vec![]],
            weather: Weather::Clear,
            ground: vec![0; n],
            flames: vec![0; n],
            rift: vec![false; n],
            rifts: 0,
            faults: vec![false; n],
            seeps: vec![],
            sets: [0, 0],
            overcharge: [false, false],
            army0: [0, 0],
            bannered: [false, false],
            banner: [false, false],
            marks: [[0; ARTS]; 2],
            woke: [0, 0],
            bonds: [0, 0],
            carry: [0, 0],
            sprung: [0, 0],
            turning: vec![],
            endless: false,
            holding: false,
            began: 0,
            cap: [None, None],
            tally: [Tally::default(); 2],
            stunted: [false; 2],
            larder: vec![],
            larder_stages: 0,
            gate: None,
            yard: [false; 2],
            plague_up: [false; 2],
            held: [0, 0],
            charge: false,
            dealt: vec![],
            bombs: vec![],
            storms: vec![],
        }
    }

    /// The defense's endless battle (see `endless`).
    pub fn endless(mut self) -> Self {
        self.endless = true;
        self
    }

    /// A wave has come (the defense): the next round is as a battle's first — what happens as the battle begins
    /// happens again for everyone on the field (the sets, the augments, the blueprint, the pandemic, the leap…).
    pub fn wave_begins(&mut self) {
        self.began = self.round;
    }

    /// Whether this round is a battle's first (the defense: the first since the last wave came).
    pub fn first_round(&self) -> bool {
        self.round == self.began + 1
    }

    /// The web on the field, cell by cell (`y * W + x`): the side that spun it, -1 none.
    pub fn web(&self) -> &[i8] {
        &self.web
    }

    /// The sky changed in the middle of a battle (the defense: a faction's weather): an earlier quake's cracks close.
    pub fn set_weather(&mut self, w: Weather) {
        self.weather = w;
        self.rifts = 0;
        // (a frontier's own cracks stay)
        self.rift.copy_from_slice(&self.faults);
    }

    /// A frontier's land laid on the field (docs/DEFENSE.md, «Рубежи»), before anyone stands on it.
    pub fn lay_land(&mut self, patches: &[crate::data::Patch]) {
        use crate::data::Land;
        for p in patches {
            for y in p.y.max(0)..(p.y + p.h).min(H) {
                for x in p.x.max(0)..(p.x + p.w).min(W) {
                    let c = Grid::idx(x, y);
                    match p.kind {
                        Land::Rock => self.grid.land[c] = ROCK,
                        Land::Water => self.grid.land[c] = WATER,
                        Land::Oil => {
                            self.ground[c] = OIL;
                            self.seeps.push(c);
                        }
                        Land::Goo => self.ground[c] = GOO,
                        Land::Fault => {
                            self.faults[c] = true;
                            self.rift[c] = true;
                        }
                    }
                }
            }
        }
    }

    /// A wave coming: the frontier's oil seeps up again on its cells bare and not burning.
    pub fn seep(&mut self) {
        for &c in &self.seeps {
            if self.ground[c] == 0 && self.flames[c] == 0 {
                self.ground[c] = OIL;
            }
        }
    }

    /// The frontier's land, cell by cell (`y * W + x`): 0 bare, `ROCK`, `WATER`.
    pub fn land(&self) -> &[u8] {
        &self.grid.land
    }

    /// The battle under a sky (a road's weather).
    pub fn with_weather(mut self, w: Weather) -> Self {
        self.weather = w;
        self
    }

    /// What lies on the field, cell by cell: 0 bare, `GOO`, `OIL`.
    pub fn ground(&self) -> &[u8] {
        &self.ground
    }

    /// The burning oil, cell by cell: rounds it still burns.
    pub fn flames(&self) -> &[u8] {
        &self.flames
    }

    /// The earthquake's cracks, cell by cell.
    pub fn rift(&self) -> &[bool] {
        &self.rift
    }

    /// Pours `GOO` or `OIL` on a cell (a set piece, a test).
    pub fn pour(&mut self, x: i32, y: i32, kind: u8) {
        self.ground[Grid::idx(x, y)] = kind;
    }

    /// Sets a cell burning: oil poured and alight (a set piece, a test).
    pub fn set_fire(&mut self, x: i32, y: i32) {
        let c = Grid::idx(x, y);
        self.ground[c] = OIL;
        self.flames[c] = OIL_BURNS;
    }

    /// The honey on the field, cell by cell: the side whose dead flooded it, -1 none.
    pub fn honey(&self) -> &[i8] {
        &self.honey
    }

    /// What side `side`'s mimics have taken up (`MIMIC_*` bits).
    pub fn mimicry(&self, side: u8) -> u8 {
        self.mimicry[side as usize % 2]
    }

    /// Whether the Hive Mind of either side has marked this unit.
    pub fn marked(&self, i: usize) -> bool {
        self.mark.contains(&Some(i))
    }

    /// Whether this Devourer starves now: no meal for 3 rounds (hungry at the start of a run: 2) — it loses health
    /// each round until it eats.
    pub fn starving(&self, j: usize) -> bool {
        let u = &self.units[j];
        let hungry = u.t.traits.iter().any(|x| matches!(x, Trait::Hungry { .. }));
        let after = if hungry { 2 } else { 3 };
        u.present() && u.t.has(Trait::Grows) && u.t.has(Trait::Leader) && self.round >= u.last_meal + after
    }

    /// The kind of a mimic's blow: lightning taken up from a sage, a blunt blow from a gun, else its own.
    fn mimic_dmg(&self, i: usize, dmg: Dmg) -> Dmg {
        if !self.units[i].t.has(Trait::Mimic) {
            return dmg;
        }
        let m = self.mimicry[self.units[i].side as usize % 2];
        if m & MIMIC_SHOCK != 0 {
            Dmg::Shock
        } else if m & MIMIC_BLUNT != 0 {
            Dmg::Blunt
        } else {
            dmg
        }
    }

    /// The cells a unit stands on.
    fn cells_of(&self, i: usize) -> impl Iterator<Item = usize> {
        let (x, y, f) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        (y..y + f).flat_map(move |yy| (x..x + f).map(move |xx| Grid::idx(xx, yy)))
    }

    /// Whether a unit stands on something of its enemy's (web or honey) in `layer`.
    fn on_enemy(&self, i: usize, layer: &[i8]) -> bool {
        let side = self.units[i].side as i8;
        self.cells_of(i).any(|c| layer[c] != -1 && layer[c] != side)
    }

    pub fn with_log(mut self) -> Self {
        self.log = Some(vec![]);
        self
    }

    fn ev(&mut self, e: Event) {
        if let Some(l) = &mut self.log {
            l.push(e);
        }
    }

    /// Places one army with nothing to read about the enemy (tests, traces).
    pub fn add_army(&mut self, side: u8, army: &[Template]) {
        self.deploy(side, army, &[]);
    }

    /// Both armies, each reading the other: there is no deployment screen, the game stands the armies itself.
    pub fn add_armies(&mut self, a: &[Template], b: &[Template]) {
        self.deploy(0, a, b);
        self.deploy(1, b, a);
    }

    /// The automatic formation («Авторасстановка» in CONCEPT.md). Every unit gets a role from its numbers and
    /// traits; the roles stand in ranks from the front of the zone, rows filled from the middle outwards,
    /// flankers from the edges inwards; against area blows the small ones stand two to a cell instead of four.
    /// A kind of unit (a flock) is placed in one run, so it stands together.
    pub fn deploy(&mut self, side: u8, army: &[Template], enemy: &[Template]) {
        let area = enemy.iter().any(|t| t.has_ability(|a| matches!(a, Ability::Volley { .. })));
        // the block the army stands in: the cells it needs (a little more — kinds don't share a cell), in a block of
        // the usual proportions, at least the usual size, at most the zone; in the middle of the field's height
        let need: f32 = army
            .iter()
            .map(|t| match t.size {
                1 => if area { 0.5 } else { 0.25 },
                2 => 0.5,
                s => (footprint(s) * footprint(s)) as f32,
            })
            .sum::<f32>()
            * 1.2;
        let grow = (need / (BLOCK.0 * BLOCK.1) as f32).sqrt().max(1.0);
        let depth = ((BLOCK.0 as f32 * grow).ceil() as i32).clamp(BLOCK.0, ZONE);
        let tall = ((BLOCK.1 as f32 * grow).ceil() as i32).clamp(BLOCK.1, H);
        let (top, bottom) = ((H - tall) / 2, (H - tall) / 2 + tall);
        let mut order: Vec<(Role, usize)> = army.iter().enumerate().map(|(i, t)| (role(t), i)).collect();
        // leaders first (theirs are the middles), then the front and the strikers, the flanks, support, shooters; within a role the
        // toughest first; a kind together
        order.sort_by_key(|&(r, i)| (r, Reverse(army[i].armor * 4 + army[i].hp), army[i].name.clone()));
        for (r, i) in order {
            let t = &army[i];
            let f = footprint(t.size);
            let cap = if area && t.size == 1 { 2 } else { 4 };
            // ranks from the front of the block (side 0's front is its right edge); the rest of the zone behind it
            let d = depth.max(f);
            let ranks: Vec<i32> = match r {
                Role::LeaderFront | Role::Front | Role::Strike | Role::Flank => (0..d - f + 1).collect(),
                Role::Support => (1..d - f + 1).chain(0..1).collect(),
                Role::Ranged | Role::LeaderBack => (0..d - f + 1).rev().collect(),
            };
            let ranks: Vec<i32> = ranks.into_iter().chain(d - f + 1..ZONE - f + 1).collect();
            let cols: Vec<i32> = ranks.iter().map(|&k| if side == 0 { ZONE - f - k } else { W - ZONE + k }).collect();
            // rows from the middle outwards, those of the block first, then the rest of the zone's height
            let mid = (H - f) / 2;
            let mut rows = vec![mid];
            for k in 1..H {
                for y in [mid - k, mid + k] {
                    if y >= 0 && y + f <= H {
                        rows.push(y);
                    }
                }
            }
            let in_block = |y: i32| y >= top && y + f <= bottom;
            rows.sort_by_key(|&y| !in_block(y));
            if r == Role::Flank {                       // from the block's edges inwards, top and bottom in turn
                let (a, b) = (top, bottom - f);
                rows.sort_by_key(|&y| (!in_block(y), (y - a).min(b - y), y - a > b - y));
            }
            let mut placed = false;
            'outer: for &x in &cols {
                for &y in &rows {
                    if self.grid.can_place_cap(side, t.size, x, y, cap) {
                        let id = self.place(side, t.clone(), x, y);
                        self.units[id].src = Some(i);
                        placed = true;
                        break 'outer;
                    }
                }
            }
            if !placed {
                'any: for &x in &cols {
                    for &y in &rows {
                        if self.grid.can_place(side, t.size, x, y) {
                            let id = self.place(side, t.clone(), x, y);
                            self.units[id].src = Some(i);
                            placed = true;
                            break 'any;
                        }
                    }
                }
            }
            if !placed {
                eprintln!("no room for {} on side {}", t.name, side);
            }
        }
    }

    pub fn place(&mut self, side: u8, t: Template, x: i32, y: i32) -> usize {
        let id = self.units.len();
        let plates = t
            .abilities
            .iter()
            .find_map(|a| if let Ability::Plates(n) = a { Some(*n) } else { None })
            .unwrap_or(0);
        if t.has(Trait::Building) {
            self.grid.add_block(side, t.size, x, y);
        } else {
            self.grid.add(side, t.size, x, y);
        }
        self.live.push(id);
        if morale_key(&t) {
            self.keys.push(id);
        }
        self.dealt.push(0);
        self.units.push(Unit {
            id,
            side,
            hp: t.hp,
            armor: t.armor,
            t,
            x,
            y,
            alive: true,
            on_field: true,
            fleeing: false,
            stunned: false,
            burn: 0,
            aura: 0,
            plates,
            intercept_used: false,
            poison: 0,
            blind_until: 0,
            corroded: u32::MAX,
            born: self.round,
            charged: false,
            kills: 0,
            meals: 0,
            src: None,
            growth: 0,
            last_meal: self.round,
            infected: None,
            curled: false,
            silenced_until: 0,
            overloaded: 0,
            glued_until: 0,
            budded: false,
            muddled: 0,
            struggling: false,
            hooked: None,
            belly: None,
            inside: None,
            trophies: 0,
            laid: 0,
            kind: None,
            stuck_until: 0,
            phased: false,
            defied: false,
            zeal: 0,
            hp_round: 0,
            rewound: false,
            shed: 0,
            bud: 0,
            shaken: 0,
            dulled: 0,
            last_dmg: None,
            spent: false,
            shackled: 0,
            called_by: None,
            augmented: false,
            focus: None,
            hearted: false,
            heart_quake: false,
            frenzy: 0,
            spin: 0,
            spun: 0,
            bite_on: None,
            bite: 0,
            slain_by: None,
            gorged: 0,
            grip: None,
            hot_at: 0,
            rounding: 0,
            reflected: false,
            rooted: false,
            deployed: false,
            doused_until: 0,
            sawn: 0,
            pressed: false,
            once: 0,
            hoists: 0,
            blazing: 0,
            greased: 0,
            soaked: false,
            furnace: 0,
            roll: (0, 0),
        });
        self.units[id].kind = crate::data::unit_key(&self.units[id].t.name).and_then(|k| crate::model::KNOWN.iter().position(|x| *x == k)).map(|k| k as u8);
        id
    }

    fn allies_adjacent(&self, i: usize) -> usize {
        let side = self.units[i].side;
        self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.dist(i, k) <= 1)
            .count()
    }

    /// Morale with «Стая» and the Hive Mind.
    fn morale_of(&self, j: usize) -> u32 {
        let u = &self.units[j];
        let base = u.t.morale_eff();
        if !u.t.has(Trait::Staya) {
            return base;
        }
        base + if self.hive(u.side) { 4 } else { self.allies_adjacent(j).min(4) as u32 }
    }

    /// Whether `side`'s Hive Mind stands on the field — or a relay of his (Ретранслятор) holds his bond.
    fn hive(&self, side: u8) -> bool {
        self.keys.iter().copied().any(|k| self.units[k].side == side && self.units[k].present() && (self.units[k].t.has(Trait::HiveMind) || self.units[k].t.has(Trait::Relay)))
    }

    /// `side`'s leader on the field (the Father in his Colossus too, no «leader» to the battle: a tank, not one who
    /// stands at the back).
    pub(super) fn leader_on(&self, side: u8) -> Option<usize> {
        self.live.iter().copied().find(|&k| {
            let u = &self.units[k];
            u.side == side && u.present() && (u.t.has(Trait::Leader) || crate::data::unit_key(&u.t.name) == Some("otets_kolossa"))
        })
    }

    /// Наследник: `i` an heir whose side's leader is off the field — its blows twice as hard.
    pub(super) fn orphaned(&self, i: usize) -> bool {
        self.units[i].t.has(Trait::Heir) && self.leader_on(self.units[i].side).is_none()
    }

    /// Free spot for a unit of `size` near `(x, y)`, closest first.
    fn free_spot_near(&self, side: u8, size: u32, x: i32, y: i32, radius: i32) -> Option<(i32, i32)> {
        let mut best: Option<(i32, i32, i32)> = None;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let (nx, ny) = (x + dx, y + dy);
                if self.grid.can_place(side, size, nx, ny) {
                    let d = dx * dx + dy * dy;
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, nx, ny));
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    fn spawn(&mut self, side: u8, t: Template, x: i32, y: i32) -> Option<usize> {
        let (nx, ny) = self.free_spot_near(side, t.size, x, y, 2)?;
        let id = self.place(side, t, nx, ny);
        self.ev(Event::Summon { u: id });
        Some(id)
    }

    pub fn dist(&self, i: usize, j: usize) -> i32 {
        let (a, b) = (&self.units[i], &self.units[j]);
        rect_dist(a.x, a.y, a.fp(), b.x, b.y, b.fp())
    }

    fn enemies_of(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let side = self.units[i].side;
        self.live.iter().copied().filter(move |&j| self.units[j].side != side && self.units[j].present())
    }

    /// The nearest enemy to go for — not a wall: walls are gone round, and broken only when they are in the way.
    fn nearest_enemy(&self, i: usize) -> Option<(usize, i32)> {
        self.enemies_of(i).filter(|&j| !self.is_wall(j)).map(|j| (j, self.dist(i, j))).min_by_key(|&(j, d)| (d, j))
    }

    /// Осада: in the defense, a siege body of the waves goes for buildings and walls — the nearest of them.
    fn besieges(&self, i: usize) -> bool {
        self.endless && self.units[i].side == 1 && self.units[i].t.has(Trait::Siege)
    }

    fn stone(&self, j: usize) -> bool {
        self.units[j].t.has(Trait::Building) || self.is_wall(j)
    }

    /// Where `i` goes: the nearest enemy that is not a wall; a siege body of the defense's waves, the nearest building
    /// or wall while one stands.
    fn goal(&self, i: usize) -> Option<(usize, i32)> {
        if self.besieges(i) {
            let g = self.enemies_of(i).filter(|&j| self.stone(j)).map(|j| (j, self.dist(i, j))).min_by_key(|&(j, d)| (d, j));
            if g.is_some() {
                return g;
            }
        }
        self.nearest_enemy(i)
    }

    /// The squad's head beside `i` (a sergeant within 2 cells, an alpha within 3 for a beast), if one stands.
    fn squad_head(&self, i: usize) -> Option<usize> {
        let (side, wild) = (self.units[i].side, self.units[i].t.has(Trait::Wild));
        self.keys.iter().copied().find(|&k| {
            let u = &self.units[k];
            k != i
                && u.side == side
                && u.present()
                && !u.fleeing
                && ((u.t.has(Trait::Sergeant) && self.dist(i, k) <= 2) || (wild && u.t.has(Trait::Alpha) && self.dist(i, k) <= 3))
        })
    }

    /// The units that may still be alive, in their order (the dead among them until the next round thins them).
    pub fn live(&self) -> impl Iterator<Item = usize> + '_ {
        self.live.iter().copied()
    }

    /// A wall of `side`'s (the blueprint's, a mason's, a shield-wall's): Бойницы (the Architect's summit) — it shoots
    /// the nearest enemy within `LOOPHOLE_WALL` cells.
    fn side_wall(&self, side: u8) -> Template {
        let mut wall = crate::data::unit("stena");
        if self.live.iter().any(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Loopholes)) {
            wall.traits.retain(|t| *t != Trait::NoAttack);
            wall.die = 4;
            wall.range = LOOPHOLE_WALL;
            wall.dmg = Dmg::Pierce;
            wall.init = 2;
        }
        wall
    }

    pub fn is_wall(&self, j: usize) -> bool {
        self.units[j].t.has(Trait::Wall)
    }

    /// Укрытие: `j` stands beside a wall of the Architect's own side (not the defense's buildings) — shots at it do half.
    pub fn behind_wall(&self, j: usize) -> bool {
        let side = self.units[j].side;
        !self.is_wall(j)
            && self.live.iter().any(|&k| {
                let u = &self.units[k];
                u.side == side && u.present() && u.t.has(Trait::Wall) && !u.t.has(Trait::Building) && self.dist(j, k) <= 1
            })
    }
}

/// A body that holds others' nerve (`Battle::keys`): a sergeant, a pack's alpha, a praying chaplain, the Hive Mind,
/// its will.
fn morale_key(t: &Template) -> bool {
    [Trait::Sergeant, Trait::Alpha, Trait::Prayer, Trait::HiveMind, Trait::Rally].iter().any(|&x| t.has(x))
}

/// One battle: side 0 against side 1 with a seed.
pub fn fight(a: &[Template], b: &[Template], seed: u64) -> Outcome {
    let mut bt = Battle::new(seed);
    bt.add_armies(a, b);
    bt.run()
}
