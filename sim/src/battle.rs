//! The battle: rounds and phases as in docs/CONCEPT.md («Ходы», «Удар и числа»).

use crate::model::{Ability, Artifact, Build, Dmg, Element, Pair, Template, Trait, Weather};
use crate::rng::Rng;
use std::cmp::Reverse;
use std::collections::VecDeque;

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
#[derive(Clone, Copy, Debug, Default)]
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
/// Кегли: how many bodies a knocked one can bowl over in a row.
pub const BOWL: u32 = 3;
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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

#[derive(Clone, Debug)]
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

#[derive(Clone)]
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
#[derive(Clone, Debug)]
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
#[derive(Clone, Debug)]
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

#[derive(Clone)]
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
    pub log: Option<Vec<Event>>,
    /// Target marked by each side's Hive Mind.
    mark: [Option<usize>; 2],
    /// Якорь: whether a side has an anchor on the field (read as the battle begins).
    anchored: [bool; 2],
    /// The way-finding's own scratch (kept to spare an allocation a step): what each place costs to fight from, the
    /// first step of the way to each place.
    aim: Vec<u8>,
    hold: Vec<u8>,
    first: Vec<(i32, i32)>,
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
    /// Чумной двор (the Plague's way): an infected enemy of the side's falling lets out twice the larvae.
    pub yard: [bool; 2],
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
            yard: [false; 2],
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

    /// Whether `side`'s Hive Mind stands on the field.
    fn hive(&self, side: u8) -> bool {
        self.keys.iter().copied().any(|k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::HiveMind))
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

    // ---------------------------------------------------------------- the defense's hands on the battle

    /// Whether a body of `size` of `side` fits at `(x, y)`.
    pub fn fits(&self, side: u8, size: u32, x: i32, y: i32) -> bool {
        self.grid.can_place(side, size, x, y)
    }

    /// Whether a building of `size` goes at `(x, y)`: no one and nothing stands on its cells.
    pub fn fits_building(&self, size: u32, x: i32, y: i32) -> bool {
        self.grid.can_build(size, x, y)
    }

    /// A unit's cells freed (it has fallen, left, been taken off): a building's layer or the bodies'.
    fn lift(&mut self, t: usize) {
        let (size, x, y) = (self.units[t].t.size, self.units[t].x, self.units[t].y);
        if self.units[t].t.has(Trait::Building) || self.gate(t) {
            self.grid.sub_block(size, x, y);
        } else {
            self.grid.sub(size, x, y);
        }
    }

    /// Створки: a golem deployed as a gate — on the buildings' layer: its own walk through it, the enemy does not.
    fn gate(&self, t: usize) -> bool {
        self.units[t].deployed && self.units[t].t.build() == Some(Build::Gates)
    }

    /// Whether nothing moves `j` (no knockback, pull, throw, swap): the unstoppable, one rooted by its anchor, a golem
    /// deployed.
    fn rooted(&self, j: usize) -> bool {
        let u = &self.units[j];
        u.t.has(Trait::Unstoppable) || u.t.has(Trait::Anchor) || u.deployed
    }

    /// Whether `i` walks no more: rooted by its anchor once an enemy came beside it, or deployed.
    fn planted(&mut self, i: usize) -> bool {
        if self.units[i].t.has(Trait::Anchor) && !self.units[i].rooted {
            let side = self.units[i].side;
            self.units[i].rooted = self.live.iter().any(|&k| self.units[k].side != side && self.units[k].present() && self.dist(i, k) <= 1);
        }
        self.units[i].rooted || self.units[i].deployed
    }

    /// A body put on the field mid-battle (a building, a golem cast, a body hatched), as close to `(x, y)` as there is
    /// room within `radius`; its index, or None without room. A building wants its cells empty.
    pub fn arrive(&mut self, side: u8, t: Template, x: i32, y: i32, radius: i32) -> Option<usize> {
        let spot = if t.has(Trait::Building) {
            let mut best: Option<(i32, i32, i32)> = None;
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let d = dx * dx + dy * dy;
                    if self.grid.can_build(t.size, x + dx, y + dy) && best.is_none_or(|b| d < b.0) {
                        best = Some((d, x + dx, y + dy));
                    }
                }
            }
            best.map(|b| (b.1, b.2))
        } else {
            self.free_spot_near(side, t.size, x, y, radius)
        };
        let (nx, ny) = spot?;
        let id = self.place(side, t, nx, ny);
        self.ev(Event::Summon { u: id });
        Some(id)
    }

    /// A wave comes onto the field from `side`'s own edge: its shooters and leaders at the very edge, the line in front
    /// of them, the rows from the middle outwards. The indexes of those that found room.
    pub fn enter(&mut self, side: u8, army: &[Template]) -> Vec<usize> {
        self.enter_in(side, army, None)
    }

    /// The same, the army coming in at rows `band` (its first row and how many) only, the middle of it first — the
    /// defense's wedge: the whole wave at one point of the line.
    pub fn enter_in(&mut self, side: u8, army: &[Template], band: Option<(i32, i32)>) -> Vec<usize> {
        let mut order: Vec<usize> = (0..army.len()).collect();
        order.sort_by_key(|&i| (Reverse(role(&army[i])), Reverse(army[i].armor * 4 + army[i].hp), army[i].name.clone()));
        let mut out = vec![];
        for i in order {
            let t = &army[i];
            let f = footprint(t.size);
            let cols: Vec<i32> = (0..ZONE).map(|k| if side == 0 { k } else { W - f - k }).collect();
            let (lo, hi) = band.map_or((0, H), |(y0, n)| (y0.max(0), (y0 + n).min(H)));
            let mid = (lo + hi - f) / 2;
            let mut rows = vec![mid];
            for k in 1..H {
                for y in [mid - k, mid + k] {
                    if y >= lo && y + f <= hi {
                        rows.push(y);
                    }
                }
            }
            let spot = cols.iter().find_map(|&x| rows.iter().find(|&&y| self.grid.can_place(side, t.size, x, y)).map(|&y| (x, y)));
            if let Some((x, y)) = spot {
                let id = self.place(side, t.clone(), x, y);
                self.units[id].src = Some(i);
                self.ev(Event::Summon { u: id });
                out.push(id);
            }
        }
        out
    }

    /// `raw` damage of `dmg` into `t` with no blow behind it (a building's fire, a burst): through its armor; it may
    /// kill. The damage done.
    pub fn hurt(&mut self, t: usize, raw: i32, dmg: Dmg) -> i32 {
        if !self.units[t].present() {
            return 0;
        }
        let d = self.calc(t, raw, dmg, false);
        self.units[t].hp -= d;
        self.ev(Event::Nature { t, dmg: d });
        if self.units[t].alive && self.units[t].hp <= 0 {
            self.kill(t);
        }
        d
    }

    /// The same, done by `a` (a building's deed): it counts toward what `a` has dealt.
    pub fn hurt_by(&mut self, a: usize, t: usize, raw: i32, dmg: Dmg) -> i32 {
        let d = self.hurt(t, raw, dmg);
        if let Some(x) = self.dealt.get_mut(a) {
            *x += d.max(0);
        }
        d
    }

    /// `t` mended by `amount` (by `u`), up to its health; what it took.
    pub fn mend(&mut self, u: usize, t: usize, amount: i32) -> i32 {
        if !self.units[t].present() {
            return 0;
        }
        let a = amount.min(self.units[t].t.hp - self.units[t].hp).max(0);
        if a > 0 {
            self.units[t].hp += a;
            self.ev(Event::Heal { u, t, amount: a });
        }
        a
    }

    /// `t` set burning for `rounds` (the fire-proof burn for one).
    pub fn set_burning(&mut self, t: usize, rounds: u32) {
        if self.units[t].present() {
            self.units[t].burn = self.units[t].burn.max(rounds);
        }
    }

    /// `t` stunned: it skips its next attack (not the unstoppable).
    pub fn stun(&mut self, t: usize) {
        if self.units[t].present() && !self.units[t].t.has(Trait::Unstoppable) && !self.units[t].stunned {
            self.units[t].stunned = true;
            self.ev(Event::Stun { t });
        }
    }

    /// `t`'s body changed mid-battle (a module bought, a mutation taken): its health and armor move by what the new
    /// body has more or less, the damage it has taken stays.
    pub fn refit(&mut self, t: usize, mut body: Template) {
        let u = &mut self.units[t];
        // an augment the battle gave stays on the new body
        if u.augmented {
            body.abilities = body.abilities.into_iter().map(|a| a.level_up()).collect();
        }
        let (dhp, darmor) = (body.hp - u.t.hp, body.armor - u.t.armor);
        u.hp = (u.hp + dhp).max(1);
        u.armor = (u.armor + darmor).max(0);
        let key = morale_key(&body);
        u.t = body;
        if key {
            if let Err(at) = self.keys.binary_search(&t) {
                self.keys.insert(at, t);
            }
        }
    }

    /// The points a side's army holds on the field (`body_points`; its leader is free).
    pub fn points_of(&self, side: u8) -> u32 {
        self.live
            .iter()
            .map(|&k| &self.units[k])
            .filter(|u| u.side == side && u.present() && u.t.is_army() && !u.t.has(Trait::Leader) && !u.t.has(Trait::Thrall))
            .map(|u| body_points(&u.t))
            .sum()
    }

    /// Whether a side has room under its limit for one more small body (always, with no limit); it takes it.
    fn room(&mut self, side: u8) -> bool {
        let s = side as usize % 2;
        match self.cap[s] {
            None => true,
            Some(c) if self.held[s] < c => {
                self.held[s] += 1;
                true
            }
            Some(_) => false,
        }
    }

    /// The mirage melts as its battle is over (the defense: a wave broken, the field clear): the ghosts leave the field.
    pub fn melt_ghosts(&mut self) {
        let ghosts: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].present() && self.units[k].t.has(Trait::Ghost)).collect();
        for k in ghosts {
            self.kill(k);
        }
        // the captured come to themselves and walk off (Захват, the drum's turncoats), the puppets fall apart (Крепкие
        // нити hold them to the end of the battle, not past it): no corpse, nothing paid again. The defense's late
        // waves are a rank up and up — kept, they piled into an army past any limit (a swarm's drum took 50 waves)
        let thralls: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].present() && (self.units[k].t.has(Trait::Thrall) || self.units[k].t.has(Trait::Puppet))).collect();
        for k in thralls {
            self.lift(k);
            self.units[k].on_field = false;
            self.units[k].alive = false;
            self.ev(Event::Left { t: k });
        }
    }

    /// The endless battle (the defense): who left the field alive and is not coming back — ran off it, was taken off
    /// it (`withdraw`), went over to the other side — is let go, out of the living, so that the rounds do not go over
    /// them for ever (a defense's swarm had thousands of the fled by wave 35). One swallowed whole is still inside
    /// someone and stays.
    pub fn let_go(&mut self) {
        for i in 0..self.live.len() {
            let u = &mut self.units[self.live[i]];
            if u.alive && !u.on_field && u.inside.is_none() {
                u.alive = false;
            }
        }
    }

    /// `t` taken off the field without dying (a golem hauled back to the foundry): its place is free.
    pub fn withdraw(&mut self, t: usize) {
        if self.units[t].present() {
            self.lift(t);
            self.units[t].on_field = false;
        }
    }

    // ---------------------------------------------------------------- the round
    pub fn run(&mut self) -> Outcome {
        loop {
            if let Some(o) = self.step() {
                return o;
            }
        }
    }

    /// One round; `Some` when the battle is over.
    pub fn step(&mut self) -> Option<Outcome> {
        self.round += 1;
        for u in &mut self.units {
            u.hp_round = u.hp;
        }
        let mut live = std::mem::take(&mut self.live);
        live.retain(|&j| {
            let u = &self.units[j];
            if !u.alive {
                let gone = &mut self.gone[(u.side % 2) as usize];
                for &x in &u.t.traits {
                    let lv = u.t.level(x);
                    match gone.iter_mut().find(|(t, _)| *t == x) {
                        Some(g) => g.1 = g.1.max(lv),
                        None => gone.push((x, lv)),
                    }
                }
            }
            u.alive
        });
        self.live = live;
        self.keys = self.live.iter().copied().filter(|&k| morale_key(&self.units[k].t)).collect();
        self.ev(Event::Round(self.round));
        if self.round > MAX_ROUNDS && !self.endless {
            return Some(self.outcome(None));
        }
        if !self.endless {
            self.exhaustion();
        }
        if let Some(o) = self.check_end() {
            return Some(o);
        }
        if self.first_round() {
            self.battle_begins();
        }
        self.held = [0, 1].map(|s| if self.cap[s].is_some() { self.points_of(s as u8) } else { 0 });
        self.movement();
        self.fear();
        self.turn_over();
        self.attacks();
        self.turn_over();
        if let Some(o) = self.check_end() {
            return Some(o);
        }
        self.persistent();
        self.turn_over();
        self.fade_ghosts();
        self.check_end()
    }

    /// A ghost a pair of bodies at most, the round long, not only as the mirage makes them: as the bodies with the
    /// mirage fall, the ghosts past half of those left melt, the newest first.
    fn fade_ghosts(&mut self) {
        let ghosts: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].present() && self.units[k].t.has(Trait::Ghost)).collect();
        if ghosts.is_empty() {
            return;
        }
        for s in 0..2u8 {
            let bodies = self.live.iter().filter(|&&k| self.units[k].side % 2 == s && self.units[k].present() && self.units[k].t.has(Trait::Mirage)).count();
            let mine: Vec<usize> = ghosts.iter().copied().filter(|&k| self.units[k].side % 2 == s).collect();
            for &k in mine.iter().rev().take(mine.len().saturating_sub(bodies.div_ceil(2))) {
                self.kill(k);
            }
        }
    }

    fn outcome(&self, winner: Option<u8>) -> Outcome {
        let mut left = [0f32; 2];
        let mut total = [0f32; 2];
        for u in self.units.iter().filter(|u| u.t.is_army()) {
            total[u.side as usize] += u.t.hp as f32;
            if u.alive {
                left[u.side as usize] += u.hp.max(0) as f32;
            }
        }
        Outcome {
            winner,
            rounds: self.round,
            hp_left: [left[0] / total[0].max(1.0), left[1] / total[1].max(1.0)],
        }
    }

    fn check_end(&self) -> Option<Outcome> {
        if self.endless {
            return None;
        }
        let mut present = [0; 2];
        // a midge cloud, a ghost, a puppet are no army: a side of them alone has lost
        for u in self.units.iter().filter(|u| u.t.is_army()) {
            if u.present() {
                present[u.side as usize] += 1;
            }
        }
        match (present[0], present[1]) {
            (0, 0) => Some(self.outcome(None)),
            (0, _) => Some(self.outcome(Some(1))),
            (_, 0) => Some(self.outcome(Some(0))),
            _ => None,
        }
    }

    /// From round 50: everyone takes growing damage past armor.
    fn exhaustion(&mut self) {
        if self.round < EXHAUSTION_FROM {
            return;
        }
        let d = (self.round - EXHAUSTION_FROM + 1) as i32;
        for i in 0..self.units.len() {
            if self.units[i].present() {
                self.units[i].hp -= d;
                if self.units[i].hp <= 0 {
                    self.kill(i);
                }
            }
        }
    }

    // ---------------------------------------------------------------- movement
    fn movement(&mut self) {
        self.garrison = [self.garrisoned(0), self.garrisoned(1)];
        // the grown Devourer spreads out where there was no room for him before
        for i in 0..self.units.len() {
            if self.units[i].growth >= 2 && self.units[i].t.size < DEVOURER_BIG && self.units[i].present() {
                self.swell(i);
            }
        }
        if self.first_round() {
            // Подкидыши: two larvae hatch behind the enemy's lines — beside its rearmost body; at the second level
            // (Из-под ног) they burst out under the enemy's feet, those beside them stunned; at the third (Кукушата)
            // they hatch adult, bodies of the swarm
            for side in 0..2u8 {
                let lv = self.side_level(side, Trait::Foundlings);
                if lv == 0 {
                    continue;
                }
                let rear = self.live.iter().copied()
                    .filter(|&j| self.units[j].side != side && self.units[j].present() && !self.is_wall(j))
                    .max_by_key(|&j| if side == 0 { self.units[j].x } else { -self.units[j].x });
                let adult = if lv >= 3 {
                    self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side && u.present() && u.t.has(Trait::Foundlings) && !u.t.has(Trait::Leader)).map(|u| u.t.clone()).next()
                } else {
                    None
                };
                if let Some(j) = rear {
                    let (x, y) = (self.units[j].x, self.units[j].y);
                    for _ in 0..2 {
                        if !self.room(side) {
                            break;
                        }
                        let body = adult.clone().unwrap_or_else(|| self.larva(side));
                        let Some(f) = self.spawn(side, body, x, y) else { continue };
                        if lv >= 2 {
                            let near: Vec<usize> = self.enemies_of(f).filter(|&v| self.dist(f, v) <= 1 && !self.units[v].t.has(Trait::Unstoppable)).collect();
                            for v in near {
                                if !self.units[v].stunned {
                                    self.units[v].stunned = true;
                                    self.ev(Event::Stun { t: v });
                                }
                            }
                        }
                    }
                }
            }
            for i in 0..self.units.len() {
                if self.units[i].present() && self.units[i].t.has(Trait::Leap) {
                    self.leap(i);
                }
                // Пружинный рывок: it springs to the nearest enemy
                if self.units[i].present() && self.units[i].t.has(Trait::Spring) {
                    self.jump(i, false);
                }
                if self.units[i].present() && self.units[i].t.has(Trait::Changeling) {
                    let side = self.units[i].side;
                    if let Some(w) = self.live.iter().copied().find(|&k| {
                        self.units[k].side == side && self.units[k].present() && self.units[k].t.size == 1 && !self.units[k].t.has(Trait::Leader)
                    }) {
                        self.leap(w);
                    }
                }
            }
        }
        self.deployment();
        for step in 1..=4u32 {
            for i in 0..self.units.len() {
                // three steps a round at most; «В атаку!»: side 0's army a step more
                let speed = self.units[i].t.speed.min(3) + u32::from(self.charge && self.units[i].side == 0 && self.units[i].t.speed > 0);
                if !self.units[i].present() || speed < step || self.units[i].glued_until >= self.round || self.units[i].stuck_until >= self.round {
                    continue;
                }
                // Вязкий мёд: in the swarm's honey a step a round, no more
                if (step > 1 && self.mired(i)) || self.planted(i) {
                    continue;
                }
                let at = (self.units[i].x, self.units[i].y);
                // Сопла: once a battle, a dash on a jet of fire at an enemy still far off
                if step == 1 && self.units[i].t.has(Trait::Nozzles) && self.units[i].once & ONCE_NOZZLES == 0 && self.dash(i) {
                    continue;
                }
                if self.units[i].t.has(Trait::Flyer) && !self.units[i].fleeing {
                    if step == 1 {
                        self.fly(i);
                    }
                } else if !(self.units[i].t.has(Trait::Mill) && !self.units[i].fleeing && self.roll_on(i)) {
                    self.step_unit(i);
                }
                // Ноги-пилы: rolling on, it cuts those it comes beside
                if self.units[i].present() && self.units[i].t.has(Trait::SawLegs) && (self.units[i].x, self.units[i].y) != at {
                    self.saw(i);
                }
            }
        }
    }

    /// Ноги-пилы: the enemies beside where it has rolled — 1–4 slashing, one cut a round each.
    fn saw(&mut self, i: usize) {
        let round = self.round;
        let near: Vec<usize> = self.enemies_of(i).filter(|&k| self.dist(i, k) <= 1 && self.units[k].sawn != round && !self.is_wall(k)).collect();
        for k in near {
            self.units[k].sawn = round;
            self.ev(Event::Cast { u: i, kind: Cast::SawCut, t: k });
            let raw = self.rng.damage(SAW_LEGS_DIE, 0);
            self.apply(Hit { attacker: i, target: k, raw, dmg: Dmg::Slash, melee: true, ..Default::default() });
        }
    }

    /// Развёртывание: the construction golems deploy — as an enemy comes within `DEPLOY_NEAR` cells, or all at once on
    /// the 2nd round while their Architect stands (Сигнал к развёртыванию).
    fn deployment(&mut self) {
        let signal = [0u8, 1].map(|s| self.live.iter().any(|&k| self.units[k].side == s && self.units[k].present() && self.units[k].t.has(Trait::Signal)));
        let signalled = self.round >= self.began + 2;
        let n = self.live.len();
        for k in 0..n {
            let i = self.live[k];
            let u = &self.units[i];
            if !u.present() || u.deployed || u.fleeing || u.t.build().is_none() {
                continue;
            }
            let near = self.enemies_of(i).any(|j| !self.is_wall(j) && self.dist(i, j) <= DEPLOY_NEAR);
            if near || (signalled && signal[u.side as usize % 2]) {
                self.unfold(i);
            }
        }
    }

    /// A construction golem deploys: a building from now on (`Build`).
    fn unfold(&mut self, i: usize) {
        let Some(b) = self.units[i].t.build() else { return };
        self.units[i].deployed = true;
        self.ev(Event::Cast { u: i, kind: Cast::Deploy, t: i });
        let (side, size, x, y, f) = (self.units[i].side, self.units[i].t.size, self.units[i].x, self.units[i].y, self.units[i].fp());
        match b {
            Build::Loopholes => self.units[i].t.range += LOOPHOLE_REACH,
            // a wall segment on either side of it, in line with its front
            Build::ShieldWall => {
                let front = if side % 2 == 0 { x + f - 1 } else { x };
                let wall = self.side_wall(side);
                for wy in [y - 1, y + f] {
                    if self.grid.can_place(side, wall.size, front, wy) {
                        let w = self.place(side, wall.clone(), front, wy);
                        self.ev(Event::Summon { u: w });
                        self.ev(Event::Cast { u: i, kind: Cast::Lay, t: w });
                    }
                }
            }
            // off the bodies' layer onto the buildings': its own walk through, the enemy does not
            Build::Gates => {
                self.grid.sub(size, x, y);
                self.grid.add_block(side, size, x, y);
            }
            _ => {}
        }
    }

    /// What a deployed golem does in its turn, besides its blow (`Build`).
    fn built(&mut self, i: usize, b: Build, hits: &mut Vec<Hit>) {
        let round = self.round;
        match b {
            // Пресс: the first enemy beside it is crushed — the biggest of those there
            Build::Press if !self.units[i].pressed => {
                let near = self.adjacent_enemies(i).into_iter().filter(|&j| !self.is_wall(j)).max_by_key(|&j| (self.units[j].t.size, self.units[j].hp, Reverse(j)));
                if let Some(j) = near {
                    self.units[i].pressed = true;
                    self.ev(Event::Cast { u: i, kind: Cast::Press, t: j });
                    hits.push(Hit { attacker: i, target: j, raw: self.rng.damage(21, 3), dmg: Dmg::Blunt, melee: true, ..Default::default() });
                }
            }
            Build::Tower if round.is_multiple_of(TOWER_EVERY) => {
                let near = self.enemies_of(i).filter(|&j| !self.is_wall(j) && self.dist(i, j) <= TOWER_REACH).min_by_key(|&j| (self.dist(i, j), j));
                if let Some(j) = near {
                    self.ev(Event::Cast { u: i, kind: Cast::Tower, t: j });
                    hits.push(Hit { attacker: i, target: j, raw: self.rng.damage(8, 2), dmg: Dmg::Shock, ..Default::default() });
                }
            }
            Build::Cauldron if round.is_multiple_of(CAULDRON_EVERY) && self.units[i].doused_until < round => self.cauldron(i),
            Build::Crane if round.is_multiple_of(CRANE_EVERY) => self.crane(i),
            Build::Forge if round.is_multiple_of(FORGE_EVERY) => self.field_forge(i),
            _ => {}
        }
    }

    /// Смоляной котёл: boiling tar on the cells before it, `CAULDRON_DEPTH` deep and a cell wider than it each way — the
    /// enemies on them are held fast next round, and the tar lies there and burns like oil. Only with someone to catch.
    fn cauldron(&mut self, i: usize) {
        let (side, x, y, f) = (self.units[i].side, self.units[i].x, self.units[i].y, self.units[i].fp());
        let ahead = if side % 2 == 0 { 1 } else { -1 };
        let front = if ahead > 0 { x + f } else { x - 1 };
        let mut cells = vec![];
        for d in 0..CAULDRON_DEPTH {
            for cy in y - 1..=y + f {
                let cx = front + ahead * d;
                if cx >= 0 && cy >= 0 && cx < W && cy < H {
                    cells.push(Grid::idx(cx, cy));
                }
            }
        }
        let caught: Vec<usize> =
            self.enemies_of(i).filter(|&j| !self.is_wall(j) && !self.units[j].t.has(Trait::Flyer) && self.cells_of(j).any(|c| cells.contains(&c))).collect();
        if caught.is_empty() {
            return;
        }
        self.ev(Event::Cast { u: i, kind: Cast::Cauldron, t: caught[0] });
        for &c in &cells {
            if self.ground[c] != CRUST {
                self.ground[c] = OIL;
            }
        }
        let round = self.round;
        for j in caught {
            if !self.units[j].t.has(Trait::Unstoppable) {
                self.units[j].stuck_until = self.units[j].stuck_until.max(round + 1);
            }
        }
    }

    /// Подъёмная стрела: a golem of its own beside it, below half its health with an enemy at it, lifted out of the
    /// fight — set down within `CRANE_REACH` of the crane where the enemy is farthest (farther than it was).
    fn crane(&mut self, i: usize) {
        let side = self.units[i].side;
        let lift = self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem && !self.rooted(k))
            .filter(|&k| self.dist(i, k) <= 1 && self.units[k].hp * 2 < self.units[k].t.hp && self.enemies_of(k).any(|j| self.dist(k, j) <= 1))
            .min_by_key(|&k| (self.units[k].hp, k));
        let Some(k) = lift else { return };
        let (size, x, y, f) = (self.units[k].t.size, self.units[k].x, self.units[k].y, self.units[k].fp());
        let (ix, iy, ifp) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        let safety = |b: &Battle, nx: i32, ny: i32| b.enemies_of(k).map(|j| rect_dist(nx, ny, f, b.units[j].x, b.units[j].y, b.units[j].fp())).min().unwrap_or(99);
        let here = safety(self, x, y);
        self.grid.sub(size, x, y);
        let mut best: Option<(i32, i32, i32)> = None;
        for ny in iy - CRANE_REACH - f..=iy + ifp + CRANE_REACH {
            for nx in ix - CRANE_REACH - f..=ix + ifp + CRANE_REACH {
                if rect_dist(nx, ny, f, ix, iy, ifp) <= CRANE_REACH && self.grid.can_place(side, size, nx, ny) {
                    let s = safety(self, nx, ny);
                    if s > here && best.is_none_or(|b| s > b.0) {
                        best = Some((s, nx, ny));
                    }
                }
            }
        }
        match best {
            Some((_, nx, ny)) => {
                self.ev(Event::Cast { u: i, kind: Cast::Crane, t: k });
                self.move_to(k, nx, ny);
            }
            None => self.grid.add(side, size, x, y),
        }
    }

    /// Полевая кузня: the most worn golem of its own within `FORGE_REACH` cells mended `FORGE_MEND`.
    fn field_forge(&mut self, i: usize) {
        let side = self.units[i].side;
        let worn = self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
            .filter(|&k| self.dist(i, k) <= FORGE_REACH && self.units[k].hp < self.units[k].t.hp && self.mendable(k))
            .max_by_key(|&k| (self.units[k].t.hp - self.units[k].hp, Reverse(k)));
        let Some(k) = worn else { return };
        let heal = FORGE_MEND.min(self.units[k].t.hp - self.units[k].hp);
        self.units[k].hp += heal;
        self.ev(Event::Cast { u: i, kind: Cast::Forge, t: k });
        self.ev(Event::Heal { u: i, t: k, amount: heal });
    }

    /// Магнит: the enemies within `MAGNET_REACH` cells (not bigger than it, not rooted) pulled up to it, a step at a time
    /// while there is room; one in the air comes down, stunned.
    fn magnet(&mut self, i: usize) {
        let me = self.units[i].t.size;
        let mut pulled: Vec<usize> = self
            .enemies_of(i)
            .filter(|&j| (2..=MAGNET_REACH).contains(&self.dist(i, j)) && !self.rooted(j) && !self.is_wall(j))
            .filter(|&j| !self.units[j].t.has(Trait::Building) && !self.units[j].t.has(Trait::Cloud) && self.units[j].t.size <= me)
            .collect();
        pulled.sort_by_key(|&j| (self.dist(i, j), j));
        let (mx, my, mf) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        for j in pulled {
            let (side, size, f) = (self.units[j].side, self.units[j].t.size, self.units[j].fp());
            let mut moved = false;
            for _ in 0..MAGNET_REACH {
                let (x, y) = (self.units[j].x, self.units[j].y);
                let d = rect_dist(x, y, f, mx, my, mf);
                if d <= 1 || !self.units[j].present() {
                    break;
                }
                self.grid.sub(size, x, y);
                let step = DIRS
                    .iter()
                    .map(|&(dx, dy)| (x + dx, y + dy))
                    .filter(|&(nx, ny)| self.grid.can_place(side, size, nx, ny))
                    .min_by_key(|&(nx, ny)| (rect_dist(nx, ny, f, mx, my, mf), center_d2(nx, ny, f, mx, my, mf)))
                    .filter(|&(nx, ny)| rect_dist(nx, ny, f, mx, my, mf) < d);
                let Some((nx, ny)) = step else {
                    self.grid.add(side, size, x, y);
                    break;
                };
                if !moved {
                    self.ev(Event::Cast { u: i, kind: Cast::Magnet, t: j });
                    moved = true;
                }
                self.move_to(j, nx, ny);
            }
            if moved && self.units[j].t.has(Trait::Flyer) {
                self.stun(j);
            }
        }
    }

    /// Отталкивание (the magnet's third level): with three or more enemies beside it, it throws them all back.
    fn repel(&mut self, i: usize) {
        let adj = self.adjacent_enemies(i);
        if adj.len() < 3 {
            return;
        }
        self.ev(Event::Cast { u: i, kind: Cast::Repel, t: i });
        let me = self.units[i].t.size;
        for j in adj {
            if self.units[j].present() && !self.rooted(j) && !self.is_wall(j) && !self.units[j].t.has(Trait::Building) && self.units[j].t.size <= me {
                self.knockback(j, i);
            }
        }
    }

    /// Гусеницы: the straight step toward `(tx, ty)` is shut by enemies two sizes smaller (and only them) — it rolls over
    /// them: each takes 1–6 +2 crushing, the survivors are thrown aside, and if the way is clear it rolls on. True when it
    /// has done so (the unit back on the grid); false leaves it off the grid for its plain step.
    fn crush_on(&mut self, i: usize, tx: i32, ty: i32, tf: i32) -> bool {
        let (x, y, f) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        let step = DIRS
            .iter()
            .map(|&(dx, dy)| (x + dx, y + dy))
            .filter(|&(nx, ny)| nx >= 0 && ny >= 0 && nx + f <= W && ny + f <= H)
            .min_by_key(|&(nx, ny)| (rect_dist(nx, ny, f, tx, ty, tf), center_d2(nx, ny, f, tx, ty, tf)));
        let Some((nx, ny)) = step else { return false };
        if rect_dist(nx, ny, f, tx, ty, tf) >= rect_dist(x, y, f, tx, ty, tf) {
            return false;
        }
        self.crush_cell(i, nx, ny)
    }

    /// Over the enemies in the cell `(nx, ny)` a step from `i` (its own cells lifted off the grid): all of them smaller
    /// by 2 sizes, they are rolled over — 1–6 +2 blunt, thrown aside — and it takes the cell if room is made. False if
    /// the cell is free or something there cannot be rolled over (it is left lifted then).
    fn crush_cell(&mut self, i: usize, nx: i32, ny: i32) -> bool {
        let (side, size, x, y, f) = (self.units[i].side, self.units[i].t.size, self.units[i].x, self.units[i].y, self.units[i].fp());
        if self.grid.can_place(side, size, nx, ny) {
            return false;
        }
        let under: Vec<usize> = self
            .live
            .iter()
            .copied()
            .filter(|&k| {
                let u = &self.units[k];
                k != i && u.present() && u.x < nx + f && nx < u.x + u.fp() && u.y < ny + f && ny < u.y + u.fp()
            })
            .collect();
        let crushable = |b: &Battle, k: usize| {
            let u = &b.units[k];
            u.side != side && !b.is_wall(k) && !u.t.has(Trait::Building) && !u.t.has(Trait::Flyer) && !b.rooted(k) && u.t.size + 2 <= size
        };
        if under.is_empty() || !under.iter().all(|&k| crushable(self, k)) {
            return false;
        }
        self.grid.add(side, size, x, y);
        self.ev(Event::Cast { u: i, kind: Cast::Crush, t: under[0] });
        let (dx, dy) = (nx - x, ny - y);
        for &k in &under {
            let raw = self.rng.damage(6, 2);
            self.apply(Hit { attacker: i, target: k, raw, dmg: Dmg::Blunt, melee: true, ..Default::default() });
            // thrown aside, off its way: to one side, the other, else on ahead
            if self.units[k].present() && !self.push(k, dy, dx) && !self.push(k, -dy, -dx) {
                self.push(k, dx, dy);
            }
        }
        if !self.units[i].present() {
            return true;
        }
        self.grid.sub(size, x, y);
        if self.grid.can_place(side, size, nx, ny) {
            self.move_to(i, nx, ny);
        } else {
            self.grid.add(side, size, x, y);
        }
        true
    }

    /// Jump next to the farthest enemy within 6 cells (into the back rows).
    fn leap(&mut self, i: usize) {
        self.jump(i, true);
    }

    /// A jump next to an enemy within `SPRING_REACH` cells: the farthest (`far`, into the back rows), else the nearest
    /// not beside it yet (Пружинный рывок — not when one is beside it already).
    fn jump(&mut self, i: usize, far: bool) {
        if !far && !self.adjacent_enemies(i).is_empty() {
            return;
        }
        let pick = self.enemies_of(i).filter(|&j| self.dist(i, j) <= SPRING_REACH && (far || !self.is_wall(j)));
        let tj = if far { pick.max_by_key(|&j| (self.dist(i, j), Reverse(j))) } else { pick.min_by_key(|&j| (self.dist(i, j), j)) };
        let Some(tj) = tj else { return };
        let (side, size, x, y, f) = {
            let u = &self.units[i];
            (u.side, u.t.size, u.x, u.y, u.fp())
        };
        let (tx, ty, tf) = (self.units[tj].x, self.units[tj].y, self.units[tj].fp());
        self.grid.sub(size, x, y);
        let mut best: Option<(i32, i32, i32)> = None;
        for ny in ty - f..=ty + tf {
            for nx in tx - f..=tx + tf {
                if rect_dist(nx, ny, f, tx, ty, tf) == 1 && self.grid.can_place(side, size, nx, ny) {
                    let d = center_d2(nx, ny, f, tx, ty, tf);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, nx, ny));
                    }
                }
            }
        }
        match best {
            Some((_, nx, ny)) => self.move_to(i, nx, ny),
            None => self.grid.add(side, size, x, y),
        }
    }

    /// Flyers go over everyone: archers and leaders first, otherwise the nearest enemy.
    fn fly(&mut self, i: usize) {
        if self.enemies_of(i).any(|j| self.dist(i, j) <= 1) {
            return;
        }
        // Налёт: in the defense a raider goes over the walls for the rear — a building that neither shoots nor holds
        let raid = self.endless && self.units[i].t.has(Trait::Raider);
        let rear = |b: &Battle, j: usize| {
            let t = &b.units[j].t;
            t.has(Trait::Building) && !t.has(Trait::Wall) && (t.range <= 1 || t.has(Trait::NoAttack))
        };
        let pri = |b: &Battle, j: usize| if raid { rear(b, j) } else { b.units[j].t.range > 1 || b.units[j].t.has(Trait::Leader) };
        let hold = self.holding && self.units[i].side == 0;
        let Some(tj) = self.enemies_of(i).filter(|&j| !hold || self.units[j].x < HOLD_X).min_by_key(|&j| (!pri(self, j), self.dist(i, j), j)) else { return };
        let (side, size, x, y, f, speed) = {
            let u = &self.units[i];
            (u.side, u.t.size, u.x, u.y, u.fp(), u.t.speed as i32)
        };
        let (tx, ty, tf) = (self.units[tj].x, self.units[tj].y, self.units[tj].fp());
        self.grid.sub(size, x, y);
        let mut best = (rect_dist(x, y, f, tx, ty, tf), center_d2(x, y, f, tx, ty, tf), x, y);
        for dy in -speed..=speed {
            for dx in -speed..=speed {
                let (nx, ny) = (x + dx, y + dy);
                if self.grid.can_place(side, size, nx, ny) {
                    let key = (rect_dist(nx, ny, f, tx, ty, tf), center_d2(nx, ny, f, tx, ty, tf));
                    if key < (best.0, best.1) {
                        best = (key.0, key.1, nx, ny);
                    }
                }
            }
        }
        if (best.2, best.3) != (x, y) {
            self.move_to(i, best.2, best.3);
        } else {
            self.grid.add(side, size, x, y);
        }
    }

    fn step_unit(&mut self, i: usize) {
        let (side, size, x, y, f) = {
            let u = &self.units[i];
            (u.side, u.t.size, u.x, u.y, u.fp())
        };
        if self.units[i].fleeing {
            self.grid.sub(size, x, y);
            let dir = if side == 0 { -1 } else { 1 };
            let nx = x + dir;
            if nx < 0 || nx + f > W {
                self.units[i].on_field = false;
                self.ev(Event::Left { t: i });
                return;
            }
            for (cx, cy) in [(nx, y), (nx, y - 1), (nx, y + 1), (x, y - 1), (x, y + 1)] {
                if self.grid.can_place(side, size, cx, cy) {
                    self.move_to(i, cx, cy);
                    return;
                }
            }
            self.grid.add(side, size, x, y);
            return;
        }
        let Some((tj, d)) = self.goal(i) else { return };
        // Гусеницы: small enemies in its way — the one it goes for too — are rolled over, not walked round
        if self.units[i].t.has(Trait::Tracks) {
            let (tx, ty, tf) = (self.units[tj].x, self.units[tj].y, self.units[tj].fp());
            self.grid.sub(size, x, y);
            if self.crush_on(i, tx, ty, tf) {
                return;
            }
            self.grid.add(side, size, x, y);
        }
        let reach = self.units[i].t.range.max(1) as i32;
        if d <= reach {
            return;
        }
        let siege = self.besieges(i);
        // the defense: nothing has come as far as the line yet — hold it, and step back to it from beyond
        if self.holding && side == 0 && self.units[tj].x >= HOLD_X && d > HOLD {
            if x + f > HOLD_X {
                self.grid.sub(size, x, y);
                if self.grid.can_place(side, size, x - 1, y) {
                    self.move_to(i, x - 1, y);
                } else {
                    self.grid.add(side, size, x, y);
                }
            }
            return;
        }
        // a leader who stands at the back is no tank: he stays behind his army while it stands, steps out only to
        // meet an enemy that has come within two cells, or when no one of his is left
        // (the defense's waves come one after another — an enemy leader waiting for his men to fall would wait for ever)
        let charging = self.charge && side == 0;
        if role(&self.units[i].t) == Role::LeaderBack && d > reach + 1 && !(self.endless && side == 1) && !charging {
            let guarded = self.live.iter().copied().any(|k| {
                k != i && self.units[k].side == side && self.units[k].present() && !self.units[k].t.has(Trait::Leader)
            });
            if guarded {
                return;
            }
        }
        // Гарнизон: the Architect's army waits behind his walls while they stand, and steps out only to an enemy close by
        if d > 3 && self.garrison[side as usize % 2] && !charging {
            return;
        }
        // Удержание: caught within two cells of an enemy's close fighter, it cannot slip past it — no going round to
        // its flank or its back, no running on to the archers: it closes on that one
        if let Some(h) = self.held_by(i) {
            let (hx, hy, hf) = (self.units[h].x, self.units[h].y, self.units[h].fp());
            self.grid.sub(size, x, y);
            let mut best = (rect_dist(x, y, f, hx, hy, hf), center_d2(x, y, f, hx, hy, hf), x, y);
            for (dx, dy) in DIRS {
                let (nx, ny) = (x + dx, y + dy);
                if self.grid.can_place(side, size, nx, ny) {
                    let key = (rect_dist(nx, ny, f, hx, hy, hf), center_d2(nx, ny, f, hx, hy, hf));
                    if key.0 < best.0 || (key.0 == best.0 && key.0 > 1 && key.1 < best.1) {
                        best = (key.0, key.1, nx, ny);
                    }
                }
            }
            // no step closes in — its own in the way (its side's walls, its own line): round them to the one that holds
            // it (a Guard held by a barrow-wight behind the Architect's walls stood there to the end); once it has set
            // out round them, it keeps on — the sidestep to face its holder would turn it straight back
            let rounding = self.units[i].rounding >= self.round;
            let closer = best.0 < rect_dist(x, y, f, hx, hy, hf);
            if closer || ((best.2, best.3) != (x, y) && !rounding) {
                self.move_to(i, best.2, best.3);
            } else if let Some((nx, ny)) = self.way_round(i, &[h], reach, 12, false) {
                self.units[i].rounding = self.round + 1;
                self.move_to(i, nx, ny);
            } else if (best.2, best.3) != (x, y) {
                self.move_to(i, best.2, best.3);
            } else {
                self.grid.add(side, size, x, y);
            }
            return;
        }
        let (tx, ty, tf) = {
            let t = &self.units[tj];
            (t.x, t.y, t.fp())
        };
        self.grid.sub(size, x, y);
        // a flanker (fast, on the wings) goes round the line for the archers and the leader behind it
        if role(&self.units[i].t) == Role::Flank && d > reach {
            let back: Vec<usize> = self.enemies_of(i).filter(|&j| self.units[j].t.range > 1 || self.units[j].t.has(Trait::Leader)).collect();
            if let Some((nx, ny)) = self.way_round(i, &back, reach, 16, true) {
                self.move_to(i, nx, ny);
                return;
            }
        }
        // close to the fight, a melee fighter picks where to strike from: round the enemy's flank or to its back when
        // that is not much longer than straight into its front
        if reach == 1 && d <= 4 && !self.units[i].fleeing && !siege {
            let all: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= 8).collect();
            if let Some((nx, ny)) = self.way_round(i, &all, reach, 8, true) {
                self.move_to(i, nx, ny);
                return;
            }
        }
        let mut best = (d, center_d2(x, y, f, tx, ty, tf), x, y);
        for (dx, dy) in DIRS {
            let (nx, ny) = (x + dx, y + dy);
            if !self.grid.can_place(side, size, nx, ny) {
                continue;
            }
            let key = (rect_dist(nx, ny, f, tx, ty, tf), center_d2(nx, ny, f, tx, ty, tf));
            if key < (best.0, best.1) {
                best = (key.0, key.1, nx, ny);
            }
        }
        // the way ahead shut (its own in front, the enemy's line too thick): round them to the flank — the
        // shortest way to a free place next to any enemy
        if best.0 >= d {
            let all: Vec<usize> = if siege { vec![tj] } else { self.enemies_of(i).collect() };
            if let Some((nx, ny)) = self.way_round(i, &all, reach, 12, true) {
                self.move_to(i, nx, ny);
                return;
            }
        }
        if (best.2, best.3) != (x, y) {
            self.move_to(i, best.2, best.3);
        } else {
            self.grid.add(side, size, x, y);
        }
    }

    /// Гарнизон: the side's Architect with his blueprint stands, and a wall of his still stands — up to round
    /// `GARRISON_ROUNDS`, then his army goes out whatever stands.
    fn garrisoned(&self, side: u8) -> bool {
        if self.round > self.began + GARRISON_ROUNDS {
            return false;
        }
        let mine = || self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side && u.present());
        let architect = mine().any(|u| u.t.has_ability(|a| matches!(a, Ability::Blueprint { .. })));
        architect && mine().any(|u| u.t.has(Trait::Wall))
    }

    /// Whether `j` holds the enemies near it (Удержание): a fighter of the close fight on its feet — it strikes in
    /// melee; not one that flies, flees, is a cloud of midges or does not strike at all.
    fn holds(&self, j: usize) -> bool {
        let u = &self.units[j];
        u.present() && !u.fleeing && u.t.range <= 1 && !u.t.has(Trait::NoAttack) && !u.t.has(Trait::Flyer) && !u.t.has(Trait::Cloud)
    }

    /// Whether the enemy's close fighters can hold `i`: not one in the air, the unstoppable, one that flees.
    fn holdable(&self, i: usize) -> bool {
        let u = &self.units[i];
        !(u.fleeing || u.t.has(Trait::Flyer) || u.t.has(Trait::Unstoppable) || u.t.has(Trait::Cloud) || self.has_set(u.side, Element::Wing))
    }

    /// How far `j`'s side holds: a cell farther with the iron set (Стальная стена).
    fn hold_of(&self, j: usize) -> i32 {
        if self.has_set(self.units[j].side, Element::Iron) {
            HOLD + 1
        } else {
            HOLD
        }
    }

    /// The enemy that holds `i` in place, if one does: the nearest of the enemy's close fighters within `HOLD` cells.
    /// Those in the air, the unstoppable and those that flee are not held.
    fn held_by(&self, i: usize) -> Option<usize> {
        if !self.holdable(i) {
            return None;
        }
        self.enemies_of(i).filter(|&j| self.holds(j)).map(|j| (self.dist(i, j), j)).filter(|&(d, j)| d <= self.hold_of(j)).min().map(|(_, j)| j)
    }

    /// Where to go to fight: the first step of the best way (eight directions, round everyone in the way) to a place
    /// within `reach` of one of `goals`, no longer than `limit` steps; a place at an enemy's back counts as the
    /// nearest, at its side one step farther, at its front three (so a unit goes round when that is up to two or three
    /// steps longer — it flanks). None if no place can be reached. The unit is off the grid. `held`: the ground the
    /// enemy's close fighters hold binds the way (Удержание) — not when a held one goes round its own to its holder.
    fn way_round(&mut self, i: usize, goals: &[usize], reach: i32, limit: i32, held: bool) -> Option<(i32, i32)> {
        if goals.is_empty() {
            return None;
        }
        let (side, size, f, x, y) = (self.units[i].side, self.units[i].t.size, self.units[i].fp(), self.units[i].x, self.units[i].y);
        let n = (W * H) as usize;
        let mut aim = std::mem::take(&mut self.aim);
        let mut first = std::mem::take(&mut self.first);
        aim.clear();
        aim.resize(n, u8::MAX);
        first.clear();
        first.resize(n, (-1, -1));
        // what a place next to an enemy costs, by where it is on the enemy: its back 0, its side 1, its front 3
        for &j in goals {
            let t = &self.units[j];
            let (tf, tx, ty) = (t.fp(), t.x, t.y);
            for ny in (ty - f - reach + 1).max(0)..=(ty + tf + reach - 1).min(H - f) {
                for nx in (tx - f - reach + 1).max(0)..=(tx + tf + reach - 1).min(W - f) {
                    if rect_dist(nx, ny, f, tx, ty, tf) <= reach {
                        let c = nx as f32 + f as f32 / 2.0;
                        let (back, front) = if t.side == 0 { (c <= tx as f32, c >= (tx + tf) as f32) } else { (c >= (tx + tf) as f32, c <= tx as f32) };
                        let cost = if back { 0 } else if front { 3 } else { 1 };
                        let k = Grid::idx(nx, ny);
                        aim[k] = aim[k].min(cost);
                    }
                }
            }
        }
        // Удержание: the ground within `HOLD` of the enemy's close fighters is held — a way that has come into it goes
        // on only closer to them, not along their line nor past them (no slipping round to their flank or their back)
        let mut hold = std::mem::take(&mut self.hold);
        hold.clear();
        hold.resize(n, u8::MAX);
        if held && self.holdable(i) {
            let holders: Vec<(i32, i32, i32, i32)> =
                self.enemies_of(i).filter(|&j| self.holds(j)).map(|j| (self.units[j].x, self.units[j].y, self.units[j].fp(), self.hold_of(j))).collect();
            for (hx, hy, hf, reach) in holders {
                for ny in (hy - f - reach + 1).max(0)..=(hy + hf + reach - 1).min(H - f) {
                    for nx in (hx - f - reach + 1).max(0)..=(hx + hf + reach - 1).min(W - f) {
                        let d = rect_dist(nx, ny, f, hx, hy, hf);
                        if d <= reach {
                            let k = Grid::idx(nx, ny);
                            hold[k] = hold[k].min(d as u8);
                        }
                    }
                }
            }
        }
        let mut best: Option<(i32, (i32, i32))> = None;
        first[Grid::idx(x, y)] = (x, y);
        let mut queue = VecDeque::from([(x, y, 0)]);
        while let Some((cx, cy, depth)) = queue.pop_front() {
            // nothing farther can beat what is found
            if depth >= limit || best.is_some_and(|b| depth + 1 >= b.0) {
                break;
            }
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx + f > W || ny + f > H || first[Grid::idx(nx, ny)].0 >= 0 {
                    continue;
                }
                let held = hold[Grid::idx(cx, cy)];
                if held != u8::MAX && hold[Grid::idx(nx, ny)] >= held {
                    continue; // in held ground a way only closes in
                }
                if !self.grid.can_place(side, size, nx, ny) {
                    first[Grid::idx(nx, ny)] = (-2, -2);
                    continue;
                }
                let step = if depth == 0 { (nx, ny) } else { first[Grid::idx(cx, cy)] };
                first[Grid::idx(nx, ny)] = step;
                let c = aim[Grid::idx(nx, ny)];
                if c != u8::MAX {
                    let total = depth + 1 + c as i32;
                    if best.is_none_or(|b| total < b.0) {
                        best = Some((total, step));
                    }
                    continue; // a place to fight from: no need to go through it
                }
                queue.push_back((nx, ny, depth + 1));
            }
        }
        self.aim = aim;
        self.hold = hold;
        self.first = first;
        best.map(|b| b.1)
    }

    /// Expects the unit already lifted off the grid.
    fn move_to(&mut self, i: usize, x: i32, y: i32) {
        let (side, size) = (self.units[i].side, self.units[i].t.size);
        self.units[i].x = x;
        self.units[i].y = y;
        self.grid.add(side, size, x, y);
        self.ev(Event::Move { u: i, x, y });
        // walked into the enemy's web: stuck, no farther this round (and it tears free instead of its next blow)
        if self.on_enemy(i, &self.web) {
            self.units[i].glued_until = self.units[i].glued_until.max(self.round);
        }
        // stepped into the earthquake's crack: it climbs out next round (the wing set leaps it)
        let side = self.units[i].side;
        if !self.units[i].t.has(Trait::Flyer) && !self.has_set(side, Element::Wing) && self.cells_of(i).any(|c| self.rift[c]) {
            self.units[i].stuck_until = self.round;
        }
        // waded into a frontier's water: no farther this round (the flyers over it)
        if !self.units[i].t.has(Trait::Flyer) && self.cells_of(i).any(|c| self.grid.land[c] == WATER) {
            self.units[i].stuck_until = self.round;
        }
        // Якорь: an enemy on foot that steps beside a rooted anchor is held there for the round
        if !self.units[i].t.has(Trait::Flyer) && self.anchored[1 - side as usize % 2] {
            let held = self.live.iter().any(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Anchor) && self.dist(i, k) <= 1);
            if held {
                self.units[i].stuck_until = self.units[i].stuck_until.max(self.round);
            }
        }
        // Трясина: in the nest set's slime the enemy sinks and walks no farther this round
        if !self.units[i].t.has(Trait::Flyer) && self.has_set(1 - side % 2, Element::Nest) && self.on_ground(i, GOO) {
            self.units[i].stuck_until = self.round;
        }
    }

    // ---------------------------------------------------------------- fear
    fn fear(&mut self) {
        let mut sources: Vec<(usize, u32, u32)> = self.live.iter().copied()
            .filter(|&i| self.units[i].present() && !self.units[i].fleeing)
            .filter_map(|i| self.units[i].t.fear().map(|(die, r)| (i, die, r)))
            .collect();
        // Ужас пасти (the tribute's third level): the enemies within two cells of the Devourer fear for their lives
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.present() && u.t.has(Trait::Grows) && u.t.has(Trait::Leader) && u.t.fear().is_none() && self.side_level(u.side, Trait::Tribute) >= 3 {
                sources.push((i, 8, 2));
            }
        }
        // Под знамёна (the banner and the drum): the leader with the drum is terrible — the enemies near it lose heart
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.present() && u.t.has(Trait::Drum) && u.t.has(Trait::Bond { p: Pair::Znamena }) {
                sources.push((i, 12, 2));
            }
        }
        for (i, die, radius) in sources {
            let victims: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= radius as i32).collect();
            for j in victims {
                self.fear_check(j, die);
            }
        }
    }

    fn fear_check(&mut self, j: usize, die: u32) {
        let u = &self.units[j];
        if !u.present() || u.fleeing {
            return;
        }
        // Воля роя: a swarm with the Hive Mind's will does not run
        let side = u.side;
        if self.keys.iter().map(|&k| &self.units[k]).any(|k| k.side == side && k.present() && k.t.has(Trait::Rally)) {
            return;
        }
        // Молитва: beside a praying chaplain no one runs
        if self.keys.iter().copied().any(|k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Prayer) && self.dist(j, k) <= 2) {
            return;
        }
        // Сержант, Вожак: he does not run, nor his squad
        if self.units[j].t.has(Trait::Sergeant) || self.units[j].t.has(Trait::Alpha) || self.squad_head(j).is_some() {
            return;
        }
        // Знамя, awoken: no one of the army runs
        if self.awake(side, Artifact::Znamya) {
            return;
        }
        let morale = self.morale_of(j);
        if self.rng.die(die) > morale {
            self.units[j].fleeing = true;
            self.ev(Event::Flee { t: j });
            if !self.turning.contains(&j) {
                self.turning.push(j);
            }
        }
    }

    /// Вербовочный барабан: the enemies that ran, anywhere on the field, come over to the drum's side — with the
    /// health they had (awoken, mended whole).
    fn turn_over(&mut self) {
        for j in std::mem::take(&mut self.turning) {
            let side = self.units[j].side;
            let t = &self.units[j].t;
            if !self.units[j].present() || !t.is_army() || t.has(Trait::Leader) || t.has(Trait::Boss) || t.has(Trait::Puppet) {
                continue;
            }
            let drum = self.live.iter().copied().find(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Drum));
            let Some(d) = drum else { continue };
            let by = self.units[d].side;
            let (x, y, size, hp) = (self.units[j].x, self.units[j].y, self.units[j].t.size, self.units[j].hp);
            let mut body = self.units[j].t.clone();
            // it leaves its own and stands up for the drum — till the battle is over (`melt_ghosts`)
            body.traits.push(Trait::Thrall);
            self.grid.sub(size, x, y);
            self.units[j].on_field = false;
            self.ev(Event::Left { t: j });
            if let Some(p) = self.spawn(by, body, x, y) {
                if !self.units[d].t.has(Trait::Awake { a: Artifact::Baraban }) {
                    self.units[p].hp = hp;
                }
                self.note(by, Artifact::Baraban, 1);
                self.ev(Event::Cast { u: d, kind: Cast::Relic { a: Artifact::Baraban }, t: p });
            }
        }
    }

    /// Смоляной горшок: as the battle begins, tar under the enemy's front (awoken, under its whole army) — held fast
    /// its first round, and the tar burns like oil; Огненный вал (the lantern and the tar): the tar alight.
    fn tar(&mut self) {
        for s in 0..2u8 {
            if !self.carries(s, Artifact::Smola) {
                continue;
            }
            let foes: Vec<usize> = self.live.iter().copied()
                .filter(|&j| self.units[j].side != s && self.units[j].present() && self.units[j].t.is_army() && !self.units[j].t.has(Trait::Flyer))
                .collect();
            // the enemy's front: its column nearest to the side, and the one behind it
            let near = |u: &Unit| if s == 0 { u.x } else { -(u.x + u.fp() - 1) };
            let Some(front) = foes.iter().map(|&j| near(&self.units[j])).min() else { continue };
            let whole = self.awake(s, Artifact::Smola);
            let lit = self.bond(s, Pair::Val);
            for j in foes {
                if !whole && near(&self.units[j]) > front + 1 {
                    continue;
                }
                let cells: Vec<usize> = self.cells_of(j).filter(|&c| self.ground[c] != CRUST).collect();
                for c in cells {
                    self.ground[c] = OIL;
                    if lit {
                        self.flames[c] = self.flames[c].max(OIL_BURNS);
                    }
                }
                if !self.units[j].t.has(Trait::Unstoppable) {
                    self.units[j].stuck_until = self.units[j].stuck_until.max(self.began + TAR_HOLD);
                    self.note(s, Artifact::Smola, 1);
                }
                if lit && !self.units[j].t.armor_type.immune(Dmg::Fire) {
                    self.units[j].burn = 3;
                }
            }
            if let Some(b) = self.live.iter().copied().find(|&k| self.units[k].side == s && self.units[k].present() && self.units[k].t.has(Trait::Tar)) {
                self.ev(Event::Cast { u: b, kind: Cast::Relic { a: Artifact::Smola }, t: b });
            }
        }
    }

    /// What an artifact did for `side`, toward its awakening in the run (`marks`).
    fn note(&mut self, side: u8, a: Artifact, n: u32) {
        let m = &mut self.marks[side as usize % 2][a.idx()];
        *m = m.saturating_add(n);
    }

    /// Whether `side` came with the artifact `a` awoken.
    fn awake(&self, side: u8, a: Artifact) -> bool {
        self.woke[side as usize % 2] & (1 << a.idx()) != 0
    }

    /// Whether `side` came with the hidden pair `p` made.
    fn bond(&self, side: u8, p: Pair) -> bool {
        self.bonds[side as usize % 2] & (1 << p as u8) != 0
    }

    /// Whether `side`'s leader brought the artifact (the tar, the censer).
    fn carries(&self, side: u8, a: Artifact) -> bool {
        self.carry[side as usize % 2] & (1 << a.idx()) != 0
    }

    /// A shooter or a caster: what the spyglass looks for first, what the glint blinds.
    fn shooter(&self, j: usize) -> bool {
        self.units[j].t.range > 1 || self.units[j].t.has(Trait::Caster)
    }

    /// A blow's roll; Шулер (the dice and the spark): two rolls, the better one counts.
    fn roll(&mut self, i: usize, die: u32, bonus: i32) -> i32 {
        let r = self.rng.damage(die, bonus);
        if self.bond(self.units[i].side, Pair::Shuler) {
            r.max(self.rng.damage(die, bonus))
        } else {
            r
        }
    }

    /// Кровавая чаша: those of `side` beside `from` (Причастие, the chalice and the censer: within 2 cells) mended 2.
    fn chalice(&mut self, from: usize, side: u8) {
        let reach = if self.bond(side, Pair::Prichastie) { 2 } else { 1 };
        let near: Vec<usize> = self.live.iter().copied()
            .filter(|&k| self.units[k].side == side && self.units[k].present() && self.dist(from, k) <= reach && self.units[k].hp < self.units[k].t.hp)
            .filter(|&k| self.mendable(k))
            .collect();
        for k in near {
            let amount = 2.min(self.units[k].t.hp - self.units[k].hp);
            self.units[k].hp += amount;
            self.note(side, Artifact::Chasha, amount as u32);
            self.ev(Event::Heal { u: from, t: k, amount });
        }
    }

    /// Цепь каторжника: whoever kills one that carries the chain is chained where it stands for 2 rounds (Срок, the
    /// hourglass and the chain: and stunned while it serves its term).
    fn shackle(&mut self, t: usize, a: usize) {
        let side = self.units[t].side;
        if !self.units[t].t.has(Trait::Shackle) || !self.units[a].present() || self.units[a].side == side || self.units[a].t.has(Trait::Unstoppable) {
            return;
        }
        self.units[a].stuck_until = self.units[a].stuck_until.max(self.round + 2);
        self.units[a].shackled = self.round + 2;
        self.note(side, Artifact::Tsep, 1);
        self.ev(Event::Cast { u: t, kind: Cast::Relic { a: Artifact::Tsep }, t: a });
        if self.bond(side, Pair::Srok) {
            self.units[a].stunned = true;
            self.ev(Event::Stun { t: a });
        }
    }

    /// What happens as the battle begins, the armies stood: the Inventor's augments.
    fn battle_begins(&mut self) {
        // what a side brings is read anew (a wave in the defense: the bodies on the field now)
        self.memory = [vec![], vec![]];
        self.sets = [0, 0];
        self.woke = [0, 0];
        self.bonds = [0, 0];
        self.carry = [0, 0];
        self.army0 = [0, 0];
        self.bannered = [false, false];
        // what is once a battle comes back with a new one (a wave in the defense): the reflection, the press
        for u in &mut self.units {
            u.reflected = false;
            u.pressed = false;
            u.rooted = false;
            u.once = 0;
            u.hoists = 0;
            u.furnace = 0;
            u.roll = (0, 0);
        }
        self.anchored = [0u8, 1].map(|s| self.live.iter().map(|&k| &self.units[k]).any(|u| u.side == s && u.present() && u.t.has(Trait::Anchor)));
        self.banner = [false, false];
        self.overcharge = [false, false];
        for u in self.live.iter().map(|&k| &self.units[k]).filter(|u| u.present()) {
            for tr in &u.t.traits {
                if let Trait::Knows { k } = *tr {
                    self.memory[u.side as usize % 2].push(k);
                }
                if let Trait::Set { e } = *tr {
                    self.sets[u.side as usize % 2] |= e.bit();
                }
                // the artifacts the side brought: which have woken, which pairs are made, what its leader carries
                let s = u.side as usize % 2;
                match *tr {
                    Trait::Awake { a } => self.woke[s] |= 1 << a.idx(),
                    Trait::Bond { p } => self.bonds[s] |= 1 << p as u8,
                    Trait::Tar => self.carry[s] |= 1 << Artifact::Smola.idx(),
                    Trait::Censer => self.carry[s] |= 1 << Artifact::Kadilo.idx(),
                    Trait::Trap => self.carry[s] |= 1 << Artifact::Kapkan.idx(),
                    _ => {}
                }
            }
        }
        for u in self.live.iter().map(|&k| &self.units[k]).filter(|u| u.present()) {
            if u.t.is_army() {
                self.army0[u.side as usize % 2] += 1;
            }
            if u.t.has(Trait::Banner) {
                self.bannered[u.side as usize % 2] = true;
            }
        }
        // a living torch is alight from the start
        for u in self.units.iter_mut().filter(|u| u.alive && u.on_field) {
            if u.t.has(Trait::Torch) {
                u.burn = 3;
            }
        }
        self.tar();
        // Блик (the mirror and the spyglass): the sun off the glass — the enemy's shooters and casters blinded 2 rounds
        for s in 0..2u8 {
            if !self.bond(s, Pair::Blik) {
                continue;
            }
            let eyes: Vec<usize> = self.live.iter().copied().filter(|&j| self.units[j].side != s && self.units[j].present() && self.shooter(j)).collect();
            for j in eyes {
                self.units[j].blind_until = self.units[j].blind_until.max(self.began + 2);
                self.ev(Event::Cast { u: j, kind: Cast::Relic { a: Artifact::Zerkalo }, t: j });
            }
        }
        // an elite standing in oil or in slime from the start
        for i in 0..self.units.len() {
            let kind = if self.units[i].t.has(Trait::Oily) {
                OIL
            } else if self.units[i].t.has(Trait::Slimy) {
                GOO
            } else {
                continue;
            };
            let cells: Vec<usize> = self.cells_of(i).collect();
            for c in cells {
                self.ground[c] = kind;
            }
        }
        // the Architect's blueprint: the walls rise before anyone moves
        let architects: Vec<(usize, u32)> = (0..self.units.len())
            .filter(|&i| self.units[i].present())
            .filter_map(|i| self.units[i].t.abilities.iter().find_map(|a| if let Ability::Blueprint { n } = a { Some((i, *n)) } else { None }))
            .collect();
        for (i, n) in architects {
            self.blueprint(i, n);
        }
        // the Plague's pandemic: some of the enemy come to the battle infected already
        let plagues: Vec<(usize, u32)> = (0..self.units.len())
            .filter(|&i| self.units[i].present())
            .filter_map(|i| self.units[i].t.abilities.iter().find_map(|a| if let Ability::Pandemic { n } = a { Some((i, *n)) } else { None }))
            .collect();
        for (i, n) in plagues {
            let side = self.units[i].side;
            let mut foes: Vec<usize> = self.enemies_of(i).filter(|&j| self.units[j].t.is_army() && self.units[j].infected.is_none()).collect();
            for _ in 0..n {
                if foes.is_empty() {
                    break;
                }
                let j = foes.swap_remove(self.rng.die(foes.len() as u32) as usize - 1);
                if self.infect(j, side) {
                    self.ev(Event::Cast { u: i, kind: Cast::Contagion, t: j });
                }
            }
        }
        // the Hive Mind's mirage: every second body of the swarm gets a ghost twin beside it
        let mirage: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && self.units[i].t.has(Trait::Mirage)).collect();
        // a ghost a pair of bodies at most: the ghosts still on the field (the defense, a wave come before the last is
        // broken) count
        let mut have = [0, 1].map(|s| self.live.iter().filter(|&&k| self.units[k].side == s && self.units[k].present() && self.units[k].t.has(Trait::Ghost)).count());
        for (n, i) in mirage.into_iter().enumerate() {
            // every second body; at the mutation's third level (Кусачие призраки) the ghosts bite
            let lv = self.units[i].t.level(Trait::Mirage);
            if n % 2 != 0 {
                continue;
            }
            let s = self.units[i].side as usize % 2;
            if have[s] > 0 {
                have[s] -= 1;
                continue;
            }
            let mut ghost = self.units[i].t.clone();
            // the ghost keeps the body's wings and leap — and its graft, Лопающийся мираж
            ghost.traits.retain(|t| matches!(t, Trait::Flyer | Trait::Leap | Trait::Pop));
            ghost.traits.extend([Trait::Ghost, Trait::Mindless]);
            if lv < 3 {
                ghost.traits.push(Trait::NoAttack);
            }
            ghost.abilities.clear();
            ghost.hp = 1;
            let (side, x, y) = (self.units[i].side, self.units[i].x, self.units[i].y);
            self.spawn(side, ghost, x, y);
        }
        for i in 0..self.units.len() {
            if !self.units[i].present() || !self.units[i].t.abilities.contains(&Ability::Augment) {
                continue;
            }
            let side = self.units[i].side;
            let allies: Vec<usize> = self
                .live
                .iter()
                .copied()
                .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem && !self.units[k].augmented)
                // Прототип: every golem of his on the field, not only those within 2 cells
                .filter(|&k| self.units[i].t.has(Trait::Prototype) || self.dist(i, k) <= 2)
                .collect();
            for k in allies {
                let up: Vec<Ability> = self.units[k].t.abilities.iter().map(|a| a.level_up()).collect();
                self.units[k].t.abilities = up;
                self.units[k].augmented = true;
            }
        }
    }

    // ---------------------------------------------------------------- attacks
    fn attacks(&mut self) {
        for u in &mut self.units {
            u.intercept_used = false;
        }
        // Стрекот: who the chirr shakes this round, worked out before anyone strikes (its second level makes them take
        // blows harder all round long)
        let round = self.round;
        let shaken: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && self.resonates(i)).collect();
        for i in shaken {
            if !self.steady(i) {
                self.units[i].shaken = round;
            }
        }
        self.turrets();
        let mut order: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && !self.units[i].fleeing).collect();
        // Маслёнка: the oiled one acts first of all
        // Мясорубка: the Maniac after his kill too
        let init = |b: &Battle, i: usize| if b.units[i].greased == round || b.units[i].frenzy == round { u32::MAX } else { b.units[i].t.init };
        order.sort_by_key(|&i| (Reverse(init(self, i)), i));
        let mut k = 0;
        while k < order.len() {
            let first = init(self, order[k]);
            let group: Vec<usize> = order[k..].iter().copied().take_while(|&i| init(self, i) == first).collect();
            let mut hits = vec![];
            for &i in &group {
                let u = &self.units[i];
                if !u.present() || u.fleeing {
                    continue;
                }
                if u.stunned {
                    self.units[i].stunned = false;
                    continue;
                }
                if (u.born == self.round && self.round > 0) || u.blind_until >= self.round || u.curled {
                    continue;
                }
                let other = 1 - self.units[i].side % 2;
                if self.units[i].shaken == self.round {
                    // the swarm's chirr shakes it: no blow this round — at the chirr's third level (Сводит с ума) it
                    // strikes its own instead
                    if self.side_level_any(other, Trait::Chirr) < 3 || self.units[i].t.has(Trait::Undead) {
                        continue;
                    }
                    self.units[i].muddled = self.round;
                }
                if self.units[i].muddled >= self.round {
                    // Помутнение: it strikes one of its own beside it — or, none beside, stands lost; at the muddle's third
                    // level (Смута) the one it strikes is muddled too
                    let own = self.live.iter().copied().find(|&k| k != i && self.units[k].side == self.units[i].side && self.units[k].present() && !self.is_wall(k) && self.dist(i, k) <= 1);
                    self.ev(Event::Muddled { t: i });
                    if let (Some(k), true) = (own.filter(|&k| self.clear_headed(k)), self.side_level_any(other, Trait::Muddle) >= 3) {
                        if !self.steady(k) {
                            self.befuddle(k);
                        }
                    }
                    if let Some(k) = own {
                        let (die, bonus, dmg) = (self.units[i].t.die, self.units[i].t.bonus, self.units[i].t.dmg);
                        let raw = self.rng.damage(die, bonus);
                        hits.push(Hit { attacker: i, target: k, raw, dmg, melee: true, ..Default::default() });
                    }
                    continue;
                }
                if self.on_enemy(i, &self.web) {
                    // stuck in the enemy's web: two actions go on tearing free
                    if !self.units[i].struggling {
                        self.units[i].struggling = true;
                        continue;
                    }
                    self.units[i].struggling = false;
                    let side = self.units[i].side as i8;
                    let cells: Vec<usize> = self.cells_of(i).collect();
                    for c in cells {
                        if self.web[c] != side {
                            self.web[c] = -1;
                        }
                    }
                    continue;
                }
                self.act(i, &mut hits);
                // Мясорубка: and again
                if self.units[i].frenzy == round && self.units[i].present() {
                    self.normal_attack(i, &mut hits);
                }
            }
            // Напор (the defense's waves): a wave's body that fells one of the defense close steps into its place — the
            // front gives way to the waves (the swarm's clutches hatched as fast as a wave felled, at the nest nearest it:
            // the front stood for hundreds of rounds, the waves piling up behind it, none of them reaching the base)
            let mut press: Vec<(usize, usize)> = vec![];
            if self.endless {
                for h in &hits {
                    if h.melee && self.units[h.attacker].side == 1 && self.units[h.target].side != 1 && !press.iter().any(|p| p.0 == h.attacker) {
                        press.push((h.attacker, h.target));
                    }
                }
            }
            for h in hits {
                self.apply(h);
            }
            for (a, t) in press {
                self.press_on(a, t);
            }
            k += group.len();
        }
    }

    /// Напор: `a`, a wave's body, has felled `t` close — it steps into its place, if it may move and fits there.
    fn press_on(&mut self, a: usize, t: usize) {
        let round = self.round;
        let u = &self.units[a];
        let v = &self.units[t];
        if v.alive || !u.present() || u.fleeing || u.stuck_until >= round || u.glued_until >= round || u.t.has(Trait::Anchor) || u.t.has(Trait::Building) || u.t.speed == 0 {
            return;
        }
        let (side, size, ax, ay, tx, ty) = (u.side, u.t.size, u.x, u.y, v.x, v.y);
        self.grid.sub(size, ax, ay);
        if self.grid.can_place(side, size, tx, ty) {
            self.move_to(a, tx, ty);
        } else {
            self.grid.add(side, size, ax, ay);
        }
    }

    /// Плечевая турель: the shoulder guns are weapons of their own, quick ones — they fire before anyone strikes in the
    /// round, all at once, besides the golems' own blows; at close ones too. A golem that cannot act this round (stunned,
    /// blinded, shorted, curled, gone mad, running) has its turret silent too.
    fn turrets(&mut self) {
        let round = self.round;
        let mut hits = vec![];
        let guns: Vec<usize> = self.live.iter().copied().filter(|&i| self.units[i].present() && !self.units[i].fleeing).collect();
        for i in guns {
            let Some((die, range)) = self.units[i].t.abilities.iter().find_map(|a| if let Ability::Turret { die, range } = a { Some((*die, *range)) } else { None }) else {
                continue;
            };
            let u = &self.units[i];
            if u.stunned || u.blind_until >= round || u.silenced_until >= round || u.curled || u.muddled >= round || (u.born == round && round > 0) {
                continue;
            }
            // the nearest, whatever the golem's own sight prefers
            let Some(j) = self
                .enemies_of(i)
                .filter(|&j| !self.is_wall(j) && self.dist(i, j) <= range as i32 && !self.covered(i, j))
                .filter(|&j| self.weather != Weather::Night || self.dist(i, j) <= NIGHT_SIGHT || self.lit(j) || self.units[i].t.has(Trait::Flare))
                .min_by_key(|&j| (self.dist(i, j), self.units[j].hp, j))
            else {
                continue;
            };
            if self.enemies_of(i).any(|k| self.units[k].t.has(Trait::Cloud) && self.dist(i, k) <= 1) {
                continue; // a midge cloud on it: the turret sees nothing
            }
            self.ev(Event::Cast { u: i, kind: Cast::Turret, t: j });
            let raw = self.rng.damage(die, 0);
            hits.push(Hit { attacker: i, target: j, raw, dmg: Dmg::Pierce, ..Default::default() });
        }
        for h in hits {
            self.apply(h);
        }
    }

    /// An adjacent ally with Питание: fire and lightning modules recharge a round sooner.
    fn powered(&self, i: usize) -> bool {
        let side = self.units[i].side;
        self.live.iter().copied().any(|k| {
            k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Pitanie) && self.dist(i, k) <= 1
        })
    }

    fn act(&mut self, i: usize, hits: &mut Vec<Hit>) {
        let round = self.round;
        if self.units[i].silenced_until >= round {
            return; // Замыкание: the windings are shorted
        }
        // a spinner spins every fourth round: to catch an enemy beside it not in the web yet, or when it has nothing to
        // strike at anyway (a shooter with a target in range shoots, one beside webbed enemies strikes them)
        if self.units[i].t.has(Trait::Spinner) && round % 4 == 1 {
            let adj = self.adjacent_enemies(i);
            let fresh = adj.iter().any(|&j| !self.on_enemy(j, &self.web));
            let idle = adj.is_empty() && (self.units[i].t.range <= 1 || self.ranged_target(i, self.units[i].t.range).is_none());
            if fresh || idle {
                self.spin(i);
                return;
            }
        }
        // Эпидемия: every fourth round the Plague spits spores at the nearest enemy not sick yet, wherever it is
        if self.units[i].t.has(Trait::Contagion) && round.is_multiple_of(4) {
            let near = self
                .enemies_of(i)
                .filter(|&j| self.units[j].t.is_army() && self.units[j].infected.is_none())
                .min_by_key(|&j| (self.dist(i, j), j));
            if let Some(j) = near {
                if self.infect(j, self.units[i].side) {
                    self.ev(Event::Cast { u: i, kind: Cast::Contagion, t: j });
                }
            }
        }
        let powered = self.powered(i);
        // Гаснет: the firebox out — the fire modules silent
        let doused = self.units[i].doused_until >= round;
        let every_of = |every: u32, dmg: Dmg| if powered && matches!(dmg, Dmg::Fire | Dmg::Shock) { (every - 1).max(1) } else { every };
        // the Foundry's limb mounts work besides the blow, whatever else the golem does this round: an ability that takes
        // the blow's place (a throw, a quake) must not take theirs too
        for ab in self.units[i].t.abilities.clone() {
            match ab {
                Ability::Claw { every } => {
                    // every few rounds it grabs the one beside it that strikes hardest, if it is smaller, and holds it
                    // till the next grab: while it is in the claw (beside it, alive) it strikes no blow and walks nowhere
                    let me = self.units[i].t.size;
                    let held = self.units[i].grip.filter(|&j| self.units[j].present() && self.dist(i, j) <= 1);
                    let grab = if round.is_multiple_of(every) {
                        self.adjacent_enemies(i)
                            .into_iter()
                            .filter(|&j| self.units[j].t.size < me && !self.units[j].t.has(Trait::Unstoppable) && !self.is_wall(j) && !self.units[j].t.has(Trait::Building))
                            .max_by_key(|&j| (self.units[j].t.die as i32 + 2 * self.units[j].t.bonus, Reverse(j)))
                    } else {
                        None
                    };
                    if let Some(j) = grab.filter(|&j| held != Some(j)) {
                        self.ev(Event::Cast { u: i, kind: Cast::Claw, t: j });
                    }
                    self.units[i].grip = grab.or(held);
                    if let Some(j) = self.units[i].grip {
                        self.stun(j);
                        self.units[j].stuck_until = self.units[j].stuck_until.max(round + 1);
                        // and it squeezes: 1–6 crushing a round
                        hits.push(Hit { attacker: i, target: j, raw: self.rng.damage(6, 0), dmg: Dmg::Blunt, ..Default::default() });
                    }
                }
                Ability::Rockets { every, die, bonus, range } if round.is_multiple_of(every_of(every, Dmg::Fire)) && !doused => {
                    // into the thickest of them: the enemy with the most of its own round it
                    let crowd = |b: &Battle, c: usize| b.enemies_of(i).filter(|&k| b.dist(k, c) <= 1).count();
                    let aim = self
                        .enemies_of(i)
                        .filter(|&c| !self.is_wall(c) && (2..=range as i32).contains(&self.dist(i, c)))
                        .max_by_key(|&c| (crowd(self, c), Reverse(self.dist(i, c)), Reverse(c)));
                    if let Some(tj) = aim {
                        self.ev(Event::Cast { u: i, kind: Cast::Rockets, t: tj });
                        let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(v, tj) <= 1).collect();
                        for v in victims {
                            let raw = self.rng.damage(die, bonus);
                            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
                        }
                    }
                }
                Ability::Harpoon { every, range } if round.is_multiple_of(every) => self.harpoon(i, range, hits),
                Ability::Magnet { every, repel } => {
                    if repel {
                        self.repel(i);
                    }
                    if round.is_multiple_of(every) {
                        self.magnet(i);
                    }
                }
                Ability::Blades { every } if round.is_multiple_of(every_of(every, Dmg::Fire)) => {
                    let side = self.units[i].side;
                    let ally = self.live.iter().copied()
                        .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
                        .filter(|&k| !self.units[k].t.has(Trait::NoAttack) && self.dist(i, k) <= 1)
                        .max_by_key(|&k| (self.units[k].t.die as i32 + 2 * self.units[k].t.bonus, Reverse(k)));
                    if let Some(k) = ally {
                        self.units[k].blazing = round;
                        self.ev(Event::Cast { u: i, kind: Cast::Blades, t: k });
                    }
                }
                Ability::Whistle { every, die, radius } if round.is_multiple_of(every) => {
                    let near: Vec<usize> = self.enemies_of(i).filter(|&j| !self.is_wall(j) && self.dist(i, j) <= radius as i32).collect();
                    if !near.is_empty() {
                        self.ev(Event::Cast { u: i, kind: Cast::Whistle, t: i });
                        for j in near {
                            self.fear_check(j, die);
                        }
                    }
                }
                Ability::Grease { every } if round.is_multiple_of(every) => {
                    let side = self.units[i].side;
                    let ally = self.live.iter().copied()
                        .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
                        .filter(|&k| !self.units[k].t.has(Trait::NoAttack) && self.dist(i, k) <= 1)
                        .max_by_key(|&k| (self.units[k].t.die as i32 + 2 * self.units[k].t.bonus, Reverse(k)));
                    if let Some(k) = ally {
                        self.units[k].greased = round + 1;
                        self.ev(Event::Cast { u: i, kind: Cast::Grease, t: k });
                    }
                }
                Ability::OilTank { every } if round.is_multiple_of(every) => {
                    let near = self
                        .enemies_of(i)
                        .filter(|&j| !self.units[j].soaked && !self.is_wall(j) && !self.units[j].t.has(Trait::Building) && self.dist(i, j) <= 4)
                        .min_by_key(|&j| (self.dist(i, j), j));
                    if let Some(j) = near {
                        self.units[j].soaked = true;
                        self.ev(Event::Cast { u: i, kind: Cast::Oil, t: j });
                        let cells: Vec<usize> = self.cells_of(j).filter(|&c| self.ground[c] != CRUST && self.flames[c] == 0).collect();
                        for c in cells {
                            self.ground[c] = OIL;
                        }
                    }
                }
                _ => {}
            }
        }
        // Жадная топка: fed three burning ones, the firebox spits a fireball, besides its blow
        if self.units[i].t.has(Trait::Greedy) && self.units[i].furnace >= 3 && !doused {
            if let Some(tj) = self.ranged_target(i, 5) {
                self.units[i].furnace -= 3;
                self.ev(Event::Cast { u: i, kind: Cast::Fireball, t: tj });
                let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(v, tj) <= 1).collect();
                for v in victims {
                    let raw = self.rng.damage(6, 2);
                    hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
                }
            }
        }
        // a deployed golem works as its build does, besides its blow
        if self.units[i].deployed {
            if let Some(b) = self.units[i].t.build() {
                self.built(i, b, hits);
            }
        }
        let abilities = self.units[i].t.abilities.clone();
        for ab in abilities {
            match ab {
                Ability::Discharge { every, radius } if round.is_multiple_of(every_of(every, Dmg::Shock)) => {
                    // through the ground: those in the air feel nothing
                    let near: Vec<usize> =
                        self.enemies_of(i).filter(|&j| !self.is_wall(j) && !self.units[j].t.has(Trait::Flyer) && self.dist(i, j) <= radius as i32).collect();
                    if !near.is_empty() {
                        self.ev(Event::Cast { u: i, kind: Cast::Discharge, t: i });
                        for j in near {
                            let raw = self.rng.damage(4, 0);
                            hits.push(Hit { attacker: i, target: j, raw, dmg: Dmg::Shock, stun: true, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Firewall { cells } if self.units[i].once & ONCE_FIREWALL == 0 => {
                    if let Some(tj) = self.ranged_target(i, self.units[i].t.range) {
                        self.units[i].once |= ONCE_FIREWALL;
                        self.ev(Event::Cast { u: i, kind: Cast::Firewall, t: tj });
                        self.fire_wall(i, tj, cells);
                        return;
                    }
                }
                Ability::Breath { every, die } if round.is_multiple_of(every_of(every, Dmg::Fire)) && !doused => {
                    if let Some((tj, _)) = self.nearest_enemy(i).filter(|&(_, d)| d <= 2) {
                        // ahead: toward the nearest one, two cells out
                        let c = |b: &Battle, k: usize| (2 * b.units[k].x + b.units[k].fp(), 2 * b.units[k].y + b.units[k].fp());
                        let ((ix, iy), (tx, ty)) = (c(self, i), c(self, tj));
                        let victims: Vec<usize> = self
                            .enemies_of(i)
                            .filter(|&v| !self.is_wall(v) && self.dist(i, v) <= 2)
                            .filter(|&v| {
                                let (vx, vy) = c(self, v);
                                (vx - ix) * (tx - ix) + (vy - iy) * (ty - iy) > 0
                            })
                            .collect();
                        self.ev(Event::Cast { u: i, kind: Cast::Breath, t: tj });
                        for v in victims {
                            let raw = self.rng.damage(die, 0);
                            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Bomb { every, die, bonus } if round.is_multiple_of(every_of(every, Dmg::Fire)) && !doused => {
                    if let Some(tj) = self.ranged_target(i, self.units[i].t.range) {
                        let (x, y, side) = (self.units[tj].x, self.units[tj].y, self.units[i].side);
                        self.ev(Event::Cast { u: i, kind: Cast::Bomb, t: tj });
                        self.bombs.push(Bomb { x, y, at: round + FUSE, by: i, side, die, bonus });
                        return;
                    }
                }
                Ability::Weld { every, amount } if round.is_multiple_of(every) => {
                    if self.weld(i, amount, hits) {
                        return;
                    }
                }
                Ability::Overload { every } if round.is_multiple_of(every) => {
                    let side = self.units[i].side;
                    let ally = self.live.iter().copied()
                        .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
                        .filter(|&k| !self.units[k].t.has(Trait::NoAttack) && self.dist(i, k) <= 1)
                        .max_by_key(|&k| (self.units[k].t.die as i32 + 2 * self.units[k].t.bonus, Reverse(k)));
                    if let Some(k) = ally {
                        self.units[k].overloaded = round;
                        self.ev(Event::Cast { u: i, kind: Cast::Overload, t: k });
                        return;
                    }
                }
                Ability::Fireball { every, die, bonus, range } if round.is_multiple_of(every_of(every, Dmg::Fire)) && !doused => {
                    if let Some(tj) = self.ranged_target(i, range) {
                        self.ev(Event::Cast { u: i, kind: Cast::Fireball, t: tj });
                        let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(v, tj) <= 1).collect();
                        for v in victims {
                            let raw = self.rng.damage(die, bonus);
                            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Repair { every, amount } if round.is_multiple_of(every) => {
                    if self.repair(i, amount) {
                        return;
                    }
                }
                // Ярость машины: below half his health, every 2 rounds and a cell wider; Второе сердце: owed at once
                Ability::Quake { every, die, bonus, radius }
                    if round.is_multiple_of(if self.furious(i) { every.min(2) } else { every }) || self.units[i].heart_quake =>
                {
                    let radius = radius + u32::from(self.furious(i));
                    // the ground shakes: those in the air feel nothing
                    let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(i, v) <= radius as i32 && !self.units[v].t.has(Trait::Flyer)).collect();
                    if !victims.is_empty() {
                        // the second heart's blow: spent when it shakes someone
                        self.units[i].heart_quake = false;
                        self.ev(Event::Cast { u: i, kind: Cast::Quake, t: i });
                        for v in victims {
                            let raw = self.rng.damage(die, bonus);
                            let stun = self.units[v].t.size <= 2;
                            let knock = self.units[i].t.has(Trait::Shockwave);
                            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Blunt, melee: true, stun, knock, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Tinker { every } if round.is_multiple_of(every) => {
                    let side = self.units[i].side;
                    let near: Vec<usize> =
                        self.live.iter().copied().filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem && self.dist(i, k) <= 2).collect();
                    if !near.is_empty() {
                        let k = near[self.rng.die(near.len() as u32) as usize - 1];
                        self.ev(Event::Cast { u: i, kind: Cast::Tinker, t: k });
                        match self.rng.die(4) {
                            1 => self.units[k].t.abilities.push(Ability::Flail),
                            2 => self.units[k].t.abilities.push(Ability::Bolt { every: 2, die: 6, bonus: 2, dmg: Dmg::Blunt, range: 3 }),
                            3 => self.units[k].plates += 2,
                            _ => self.units[k].t.abilities.push(Ability::Repair { every: 2, amount: 3 }),
                        }
                    }
                }
                Ability::Volley { every, die, bonus, dmg } if round.is_multiple_of(every_of(every, dmg)) && !(doused && dmg == Dmg::Fire) => {
                    if let Some(tj) = self.ranged_target(i, self.units[i].t.range) {
                        self.ev(Event::Cast { u: i, kind: Cast::Volley, t: tj });
                        let victims: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(v, tj) <= 1).collect();
                        for v in victims {
                            let raw = self.rng.damage(die, bonus);
                            hits.push(Hit { attacker: i, target: v, raw, dmg, ..Default::default() });
                        }
                        return;
                    }
                }
                Ability::Flash { every } if round.is_multiple_of(every) => {
                    let adj = self.adjacent_enemies(i);
                    if !adj.is_empty() {
                        self.ev(Event::Cast { u: i, kind: Cast::Flash, t: i });
                        // eyes dazzled once see again for a while: no one stays blind all battle under a cloud of
                        // fireflies
                        for j in adj {
                            if self.units[j].blind_until + 2 < round {
                                self.units[j].blind_until = round + 1;
                                self.ev(Event::Blind { t: j });
                            }
                        }
                        return;
                    }
                }
                Ability::Spit { every, die } if round.is_multiple_of(every) => {
                    if let Some(tj) = self.ranged_target(i, self.units[i].t.range) {
                        self.ev(Event::Cast { u: i, kind: Cast::Spit, t: tj });
                        self.units[tj].glued_until = round + 1;
                        if !self.units[tj].t.has(Trait::PoisonImmune) {
                            self.units[tj].poison += self.rng.die(die) as i32;
                        }
                        self.ev(Event::Glue { t: tj });
                        return;
                    }
                }
                Ability::Brood { every, n } if round.is_multiple_of(every) => {
                    // Засада: out of the ground beside the nearest enemy
                    let near = self.units[i].t.has(Trait::Ambush).then(|| self.nearest_enemy(i)).flatten();
                    let (side, x, y) = match near {
                        Some((j, _)) => (self.units[i].side, self.units[j].x, self.units[j].y),
                        None => (self.units[i].side, self.units[i].x, self.units[i].y),
                    };
                    for _ in 0..n {
                        if !self.room(side) {
                            break;
                        }
                        let larva = self.larva(side);
                        self.spawn(side, larva, x, y);
                    }
                }
                Ability::Mark { every } if round.is_multiple_of(every) => {
                    let side = self.units[i].side as usize;
                    let target = self.enemies_of(i).max_by_key(|&j| {
                        let t = &self.units[j].t;
                        (t.die as i32 + 2 * t.bonus, Reverse(j))
                    });
                    self.mark[side] = target;
                    if let Some(t) = target {
                        self.ev(Event::Mark { t });
                    }
                }
                Ability::Bolt { every, die, bonus, dmg, range } if round.is_multiple_of(every_of(every, dmg)) => {
                    // Немота (the psi bolt's graft): the thought goes at the one within reach that strikes hardest
                    let hush = range > 1 && self.units[i].t.has(Trait::Hush) && self.units[i].t.level(Trait::PsiBolt) > 0;
                    let normal = if range <= 1 { self.melee_target(i) } else { self.ranged_target(i, range) };
                    let target = if hush && normal.is_some() {
                        let night = self.weather == Weather::Night && !self.units[i].t.has(Trait::Flare);
                        self.enemies_of(i)
                            .filter(|&j| !self.is_wall(j) && !self.units[j].t.has(Trait::Ghost) && !self.covered(i, j))
                            .map(|j| (j, self.dist(i, j)))
                            .filter(|&(j, d)| d <= range as i32 && (!night || d <= NIGHT_SIGHT || self.lit(j)))
                            .max_by_key(|&(j, d)| (self.units[j].t.die as i32 + 2 * self.units[j].t.bonus, Reverse(d), Reverse(j)))
                            .map(|(j, _)| j)
                            .or(normal)
                    } else {
                        normal
                    };
                    if let Some(tj) = target {
                        if range > 1 && self.smoke_miss(i, tj) {
                            return;
                        }
                        self.ev(Event::Cast { u: i, kind: Cast::Bolt, t: tj });
                        let raw = self.rng.damage(die, bonus);
                        // Пси-стрела: at its second level (Эхо) the thought leaps on to one beside the target, at its
                        // third (Оглушение) it stuns
                        let psi = self.units[i].t.level(Trait::PsiBolt);
                        hits.push(Hit { attacker: i, target: tj, raw, dmg, stun: psi >= 3, ..Default::default() });
                        // Немота (the bolt's graft): the one struck loses its next action
                        if psi > 0 && self.units[i].t.has(Trait::Hush) && !self.units[tj].t.has(Trait::Unstoppable) {
                            self.units[tj].silenced_until = self.units[tj].silenced_until.max(round + 1);
                            self.ev(Event::Stun { t: tj });
                        }
                        if psi >= 2 {
                            for v in self.beside(i, tj, 1) {
                                hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, stun: psi >= 3, ..Default::default() });
                            }
                        }
                        return;
                    }
                }
                Ability::Hurl { every, range } if round.is_multiple_of(every) => {
                    if self.hurl(i, range, hits) {
                        return;
                    }
                }
                Ability::Capture { every } if round.is_multiple_of(every) => {
                    if self.capture(i) {
                        return;
                    }
                }
                Ability::Swallow { every } if round.is_multiple_of(every) => {
                    if self.swallow(i) {
                        return;
                    }
                }
                Ability::Lay { every } if round.is_multiple_of(every) => {
                    if self.lay(i) {
                        return;
                    }
                }
                Ability::Raise { every, n } if round.is_multiple_of(every) => {
                    // the defense: the Necromancer's call reaches the whole field
                    if self.raise(i, n, if self.endless { W } else { 4 }) > 0 {
                        return;
                    }
                }
                Ability::Call { every, n } if round.is_multiple_of(every) => {
                    self.call(i, n);
                }
                // in the dark minds are easier to turn: a round sooner at night
                Ability::Swap { every } if round.is_multiple_of(if self.weather == Weather::Night { (every - 1).max(1) } else { every }) => {
                    self.swap(i);
                }
                Ability::Piledriver { every } if round.is_multiple_of(every) => {
                    if let Some(j) = self.melee_target(i).filter(|&j| !self.is_wall(j)) {
                        self.ev(Event::Cast { u: i, kind: Cast::Piledriver, t: j });
                        let (die, bonus, dmg) = (self.units[i].t.die, self.units[i].t.bonus, self.units[i].t.dmg);
                        // three times as hard; what the fallen one did not need goes on into the enemy behind it, three
                        // at most (the soak reckoned by health and armor, before the blows of the round land)
                        let mut raw = self.roll(i, die, bonus) * 3;
                        let mut struck = vec![j];
                        loop {
                            let t = *struck.last().unwrap();
                            hits.push(Hit { attacker: i, target: t, raw, dmg, melee: true, stun: true, knock: true, ..Default::default() });
                            // the soak in the blow's own terms: armor that holds the blow takes twice its share, armor it
                            // breaks half
                            let at = self.units[t].t.armor_type;
                            let soak = self.units[t].hp + self.units[t].armor.max(0);
                            let soak = if at.resists(dmg) { soak * 2 } else if at.weak_to(dmg) { (soak + 1) / 2 } else { soak };
                            let left = raw - soak;
                            if left <= 0 || struck.len() >= 3 {
                                break;
                            }
                            let dt = self.dist(i, t);
                            let next = self
                                .enemies_of(i)
                                .filter(|&v| !struck.contains(&v) && !self.is_wall(v) && self.dist(v, t) <= 1 && self.dist(i, v) >= dt)
                                .max_by_key(|&v| (self.dist(i, v), Reverse(v)));
                            let Some(v) = next else { break };
                            raw = left;
                            struck.push(v);
                        }
                        return;
                    }
                }
                _ => {}
            }
        }
        // Долгая стройка: a construction golem strikes nothing till it has deployed
        if self.units[i].t.has(Trait::NoAttack) || (self.units[i].t.build().is_some() && !self.units[i].deployed) {
            return;
        }
        self.normal_attack(i, hits);
    }

    /// Подъём мёртвых: up to `n` of the fallen within `reach` cells of the Necromancer — of either side, not leaders,
    /// not eaten, not raised already — rise as his skeletons (no army: they fall when he falls). How many rose.
    /// The Lord of the Thicket's roots (the defense): they break up under `t` — `raw`, a blunt blow by `by` — and hold
    /// the enemies of `by` beside it for a round.
    pub fn roots_under(&mut self, by: usize, t: usize, raw: i32) {
        self.ev(Event::Cast { u: by, kind: Cast::Roots, t });
        self.hurt_by(by, t, raw, Dmg::Blunt);
        let held: Vec<usize> = self.enemies_of(by).filter(|&j| j != t && self.dist(j, t) <= 1 && !self.units[j].t.has(Trait::Building)).collect();
        for j in held {
            self.units[j].glued_until = self.units[j].glued_until.max(self.round + 1);
        }
    }

    /// Тлен (the defense): corpse `k` rises where it lies as `body`, of `side`'s; None if there is no room near it.
    pub fn rise(&mut self, k: usize, side: u8, body: Template) -> Option<usize> {
        let (x, y) = (self.units[k].x, self.units[k].y);
        self.units[k].spent = true;
        let b = self.spawn(side, body, x, y)?;
        self.ev(Event::Cast { u: b, kind: Cast::Raise, t: b });
        Some(b)
    }

    /// Whether `k` lies on the field as a corpse that can still rise or be taken: fallen, not used up, not swallowed,
    /// of an army, not a leader, not one that has risen already.
    pub fn corpse(&self, k: usize) -> bool {
        let u = &self.units[k];
        !u.alive && !u.spent && u.on_field && u.inside.is_none() && u.t.is_army() && !u.t.has(Trait::Leader) && !u.t.has(Trait::Husk)
    }

    fn raise(&mut self, i: usize, n: u32, reach: i32) -> u32 {
        let (side, ix, iy, f) = (self.units[i].side, self.units[i].x, self.units[i].y, self.units[i].fp());
        let mut dead: Vec<usize> = (0..self.units.len())
            .filter(|&k| self.corpse(k))
            .filter(|&k| rect_dist(ix, iy, f, self.units[k].x, self.units[k].y, self.units[k].fp()) <= reach)
            .collect();
        dead.sort_by_key(|&k| (rect_dist(ix, iy, f, self.units[k].x, self.units[k].y, self.units[k].fp()), k));
        let mut up = 0;
        for k in dead.into_iter().take(n as usize) {
            let mut bones = crate::data::unit("skelet");
            bones.traits.retain(|x| *x != Trait::Reassemble);
            bones.traits.push(Trait::Raised);
            let (x, y) = (self.units[k].x, self.units[k].y);
            self.units[k].spent = true;
            if let Some(b) = self.spawn(side, bones, x, y) {
                self.ev(Event::Cast { u: i, kind: Cast::Raise, t: b });
                up += 1;
            }
        }
        up
    }

    /// Зов чащи: `n` wolves come out of the woods behind the enemy — beside its rearmost body.
    fn call(&mut self, i: usize, n: u32) {
        let side = self.units[i].side;
        let rear = self.enemies_of(i).filter(|&j| !self.is_wall(j)).max_by_key(|&j| if side == 0 { self.units[j].x } else { -self.units[j].x });
        let Some(j) = rear else { return };
        let (x, y) = (self.units[j].x, self.units[j].y);
        for _ in 0..n {
            if let Some(w) = self.spawn(side, crate::data::unit("volk"), x, y) {
                self.ev(Event::Cast { u: i, kind: Cast::Call, t: w });
            }
        }
    }

    /// Бросок титана: grab the biggest enemy beside (up to size 5, not the unstoppable, not a wall) and hurl it into the
    /// thickest of its own within `range`. False if there is no one to grab or nowhere to throw it.
    fn hurl(&mut self, i: usize, range: u32, hits: &mut Vec<Hit>) -> bool {
        let Some(t) = self
            .adjacent_enemies(i)
            .into_iter()
            .filter(|&j| self.units[j].t.size <= 5 && !self.rooted(j) && !self.is_wall(j))
            .max_by_key(|&j| (self.units[j].t.size, self.units[j].hp, Reverse(j)))
        else {
            return false;
        };
        let side = self.units[t].side;
        // where its own stand thickest: the one of them with the most of its side round it, within range
        // (the living only, gathered once: round every aim, every body ever made was a slow throw late in a defense)
        let theirs: Vec<usize> = self.live.iter().copied().filter(|&k| k != t && self.units[k].side == side && self.units[k].present()).collect();
        let crowd = |b: &Battle, c: usize| theirs.iter().filter(|&&k| b.dist(k, c) <= 1).count();
        let Some(aim) = self
            .enemies_of(i)
            .filter(|&c| c != t && !self.is_wall(c) && self.dist(i, c) <= range as i32 && self.dist(i, c) >= 2)
            .max_by_key(|&c| (crowd(self, c), self.dist(i, c), Reverse(c)))
        else {
            return false;
        };
        let (size, ox, oy) = (self.units[t].t.size, self.units[t].x, self.units[t].y);
        let (ax, ay) = (self.units[aim].x, self.units[aim].y);
        self.grid.sub(size, ox, oy);
        let Some((lx, ly)) = self.free_spot_near(side, size, ax, ay, 2) else {
            self.grid.add(side, size, ox, oy);
            return false;
        };
        self.units[t].x = lx;
        self.units[t].y = ly;
        self.grid.add(side, size, lx, ly);
        self.ev(Event::Thrown { u: i, t, fx: ox, fy: oy, x: lx, y: ly });
        // it comes down on spilt oil with the mace's sparks still on it: the oil catches
        if self.on_ground(t, OIL) {
            self.ignite(t);
        }
        self.ev(Event::Cast { u: i, kind: Cast::Hurl, t });
        hits.push(Hit { attacker: i, target: t, raw: self.rng.damage(10, 2), dmg: Dmg::Blunt, ..Default::default() });
        let under: Vec<usize> = theirs.into_iter().filter(|&k| self.units[k].present() && !self.units[k].t.has(Trait::Flyer) && self.dist(k, t) <= 1).collect();
        for k in under {
            let stun = self.units[k].t.size <= 2;
            // knocked away from where it came down — and they bowl over the ones behind them
            hits.push(Hit { attacker: i, target: k, raw: self.rng.damage(6, 0), dmg: Dmg::Blunt, stun, knock: true, from: Some(t), ..Default::default() });
        }
        true
    }

    /// Гарпун: the enemy within `range` (two cells off at least, not bigger than the golem) that strikes hardest,
    /// harpooned and dragged to a cell beside it — onto the golem, off the frail ones — dazed, and struck there by its
    /// blow, besides the golem's own blow that round. Nothing if none fits or there is no room beside it.
    fn harpoon(&mut self, i: usize, range: u32, hits: &mut Vec<Hit>) {
        let me = self.units[i].t.size;
        let Some(t) = self
            .enemies_of(i)
            .filter(|&j| (2..=range as i32).contains(&self.dist(i, j)))
            .filter(|&j| {
                let u = &self.units[j];
                !self.is_wall(j) && u.t.size <= me && !self.rooted(j) && !u.t.has(Trait::Building) && !u.t.has(Trait::Boss) && !u.t.has(Trait::Ghost)
            })
            .max_by_key(|&j| (self.units[j].t.die as i32 + 2 * self.units[j].t.bonus, Reverse(self.dist(i, j)), Reverse(j)))
        else {
            return;
        };
        let (side, size, ox, oy) = (self.units[t].side, self.units[t].t.size, self.units[t].x, self.units[t].y);
        let (gx, gy, gf) = (self.units[i].x, self.units[i].y, self.units[i].fp());
        let f = footprint(size);
        self.grid.sub(size, ox, oy);
        // a cell beside the golem, the nearest to where it stood
        let mut best: Option<(i32, i32, i32)> = None;
        for y in gy - f..=gy + gf {
            for x in gx - f..=gx + gf {
                if rect_dist(gx, gy, gf, x, y, f) == 1 && self.grid.can_place(side, size, x, y) {
                    let d = (x - ox).pow(2) + (y - oy).pow(2);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, x, y));
                    }
                }
            }
        }
        let Some((_, lx, ly)) = best else {
            self.grid.add(side, size, ox, oy);
            return;
        };
        self.units[t].x = lx;
        self.units[t].y = ly;
        self.grid.add(side, size, lx, ly);
        self.ev(Event::Thrown { u: i, t, fx: ox, fy: oy, x: lx, y: ly });
        self.ev(Event::Cast { u: i, kind: Cast::Harpoon, t });
        self.stun(t);
        // and the golem strikes it at once, as it hangs on the line
        self.melee_blow(i, t, hits);
    }

    /// Глотает целиком: swallow the biggest enemy beside smaller than itself (its growth makes it bigger) — whole, off
    /// the field into the belly. False if the belly is full or no one fits.
    /// Ярость машины: the Colossus with it, below half his health.
    fn furious(&self, i: usize) -> bool {
        self.units[i].t.has(Trait::Fury) && self.units[i].hp * 2 < self.units[i].t.hp
    }

    /// Захват: `i` takes the strongest enemy within `CAPTURE_REACH` cells — not a boss, not a leader, not the dead,
    /// not a building, not one that cannot be moved. It leaves its side as if it fell, with no corpse (its wave counts
    /// it gone, it pays as one eaten whole), and the same body stands where it stood, its wounds on it, for `i`'s side
    /// till the battle is over (`melt_ghosts`).
    fn capture(&mut self, i: usize) -> bool {
        let side = self.units[i].side;
        let Some(j) = self
            .enemies_of(i)
            .filter(|&j| {
                let t = &self.units[j].t;
                self.dist(i, j) <= CAPTURE_REACH
                    && t.is_army()
                    && !t.has(Trait::Boss)
                    && !t.has(Trait::Leader)
                    && !t.has(Trait::Undead)
                    && !t.has(Trait::Unstoppable)
                    && !t.has(Trait::Thrall)
                    && self.units[j].inside.is_none()
            })
            .max_by_key(|&j| (self.units[j].t.die as i32 + 2 * self.units[j].t.bonus, self.units[j].hp, Reverse(j)))
        else {
            return false;
        };
        let mut thrall = self.units[j].t.clone();
        thrall.traits.push(Trait::Thrall);
        let (x, y, hp) = (self.units[j].x, self.units[j].y, self.units[j].hp);
        self.lift(j);
        self.units[j].on_field = false;
        self.units[j].alive = false;
        self.ev(Event::Left { t: j });
        let id = self.place(side, thrall, x, y);
        self.units[id].hp = hp;
        self.ev(Event::Summon { u: id });
        self.ev(Event::Cast { u: i, kind: Cast::Capture, t: id });
        true
    }

    /// The leaders' paths at a death of `t` (of `side`, at `x`, `y`): the Maniac's kill (Мясорубка), the Mother's carrion
    /// brood (Кладка в падали), the Plague's pestilence (Мор).
    fn leaders_paths_on_a_death(&mut self, t: usize, side: u8, x: i32, y: i32) {
        if let Some(k) = self.units[t].slain_by.filter(|&k| self.units[k].side != side && self.units[k].t.has(Trait::Frenzy)) {
            self.units[k].frenzy = self.round + 1;
        }
        let mother = self
            .live
            .iter()
            .copied()
            .find(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::CarrionBrood) && self.dist(k, t) <= 2);
        if let Some(m) = mother {
            let ms = self.units[m].side;
            if self.room(ms) {
                let larva = self.larva(ms);
                self.spawn(ms, larva, x, y);
            }
        }
        if let Some(by) = self.units[t].infected {
            let plague = self.live.iter().copied().any(|k| self.units[k].side == by && self.units[k].present() && self.units[k].t.has(Trait::Pestilence));
            if plague {
                let near: Vec<usize> = self
                    .live
                    .iter()
                    .copied()
                    .filter(|&v| v != t && self.units[v].side == side && self.units[v].present() && self.units[v].t.is_army() && self.units[v].infected.is_none())
                    .filter(|&v| rect_dist(x, y, self.units[t].fp(), self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                    .collect();
                for v in near {
                    if self.infect(v, by) {
                        self.ev(Event::Cast { u: t, kind: Cast::Contagion, t: v });
                    }
                }
            }
        }
    }

    fn swallow(&mut self, i: usize) -> bool {
        if self.units[i].belly.is_some() {
            return false;
        }
        let me = self.units[i].t.size + self.units[i].growth;
        // Бездна: anyone, however big, but a boss
        let abyss = self.units[i].t.has(Trait::Abyss);
        let Some(t) = self
            .adjacent_enemies(i)
            .into_iter()
            .filter(|&j| {
                let u = &self.units[j];
                (u.t.size < me || abyss) && u.t.is_army() && !u.t.has(Trait::Unstoppable) && !u.t.has(Trait::Boss)
            })
            .max_by_key(|&j| (self.units[j].t.size, Reverse(self.units[j].hp), Reverse(j)))
        else {
            return false;
        };
        let (size, x, y) = (self.units[t].t.size, self.units[t].x, self.units[t].y);
        self.grid.sub(size, x, y);
        self.units[t].on_field = false;
        self.units[t].inside = Some(i);
        self.units[i].belly = Some(t);
        self.units[i].last_meal = self.round;
        self.ev(Event::Swallow { u: i, t });
        true
    }

    /// The belly at the end of a round: the swallowed is digested, past its armor, and strikes from within, past the
    /// Devourer's; digested, it is a meal.
    fn digest(&mut self, i: usize) {
        let Some(t) = self.units[i].belly else { return };
        if !self.units[i].present() || !self.units[t].alive {
            self.units[i].belly = None;
            return;
        }
        self.units[i].last_meal = self.round;
        let raw = self.rng.damage(6, 2 * self.units[i].growth as i32);
        self.units[t].hp -= raw;
        self.ev(Event::Hit { a: i, t, dmg: raw });
        if self.units[t].hp <= 0 {
            self.units[i].belly = None;
            // what comes out of it (larvae of an infected one) comes out of the Devourer
            self.units[t].x = self.units[i].x;
            self.units[t].y = self.units[i].y;
            self.kill(t);
            self.credit(i);
            self.ev(Event::Cast { u: i, kind: Cast::Devour, t });
            self.eaten[self.units[i].side as usize % 2].push(t);
            self.eat(i);
            // Выводок из брюха: two larvae of his swarm come back up
            if self.units[i].t.has(Trait::BellyBrood) {
                let (side, x, y) = (self.units[i].side, self.units[i].x, self.units[i].y);
                for _ in 0..2 {
                    if self.room(side) {
                        let larva = self.larva(side);
                        self.spawn(side, larva, x, y);
                    }
                }
            }
            // Отрыжка: what is left of it comes back up as acid over the enemies round him
            if self.units[i].t.has(Trait::Belch) {
                self.ev(Event::Cast { u: i, kind: Cast::Spit, t: i });
                let near: Vec<usize> = self.enemies_of(i).filter(|&v| self.dist(i, v) <= 2).collect();
                for v in near {
                    let raw = self.rng.damage(6, 0);
                    let dd = self.calc(v, raw, Dmg::Acid, false);
                    self.corrode(v);
                    self.units[v].hp -= dd;
                    self.ev(Event::Hit { a: i, t: v, dmg: dd });
                    if self.units[v].hp <= 0 {
                        self.kill(v);
                    }
                }
            }
            return;
        }
        let u = &self.units[t];
        if u.t.has(Trait::NoAttack) || u.stunned {
            return;
        }
        let back = self.rng.damage(u.t.die, u.t.bonus);
        self.units[i].hp -= back;
        self.ev(Event::Hit { a: t, t: i, dmg: back });
        if self.units[i].hp <= 0 {
            self.kill(i);
        }
    }

    /// Кладка стены: a wall on a free cell beside the mason, the enemy's side first — under the enemy's nose too. False
    /// if no enemy is near enough to build against, it has laid its share, or there is no room.
    fn lay(&mut self, i: usize) -> bool {
        if self.units[i].laid >= LAY_MAX || (self.endless && self.laid_walls(self.units[i].side) >= WALLS_STANDING) {
            return false;
        }
        let Some((e, d)) = self.nearest_enemy(i) else { return false };
        if d > 8 {
            return false;
        }
        let (side, x, y, f) = (self.units[i].side, self.units[i].x, self.units[i].y, self.units[i].fp());
        let (ex, ey, ef) = (self.units[e].x, self.units[e].y, self.units[e].fp());
        let ahead = if side == 0 { 1 } else { -1 };
        let wall = self.side_wall(side);
        let mut spots = vec![];
        for dy in -1..=f {
            for dx in -1..=f {
                let (nx, ny) = (x + dx, y + dy);
                // only between it and the nearest enemy — a wall behind or beside it walled in its own (the mason and
                // the Mechanic boxed in, shot to pieces by the mourners from four cells)
                let toward = center_d2(nx, ny, 1, ex, ey, ef) < center_d2(x, y, f, ex, ey, ef);
                if toward && rect_dist(nx, ny, 1, x, y, f) == 1 && self.grid.can_place(side, wall.size, nx, ny) {
                    // the enemy's side first, then straight in front of it
                    spots.push((-(dx * ahead), (2 * (ny - y) - f + 1).abs(), nx, ny));
                }
            }
        }
        let Some(&(_, _, nx, ny)) = spots.iter().min() else { return false };
        let w = self.place(side, wall, nx, ny);
        self.units[i].laid += 1;
        self.ev(Event::Summon { u: w });
        self.ev(Event::Cast { u: i, kind: Cast::Lay, t: w });
        true
    }

    /// A side's laid and risen walls standing (not the buildings).
    fn laid_walls(&self, side: u8) -> usize {
        self.live.iter().filter(|&&k| {
            let u = &self.units[k];
            u.side == side && u.present() && u.t.has(Trait::Wall) && !u.t.has(Trait::Building)
        }).count()
    }

    /// Чертёж: `n` wall segments rise in front of the army — a column two cells before its front, two walls and a gap of
    /// two, from the middle of the army out. The defense: as each wave comes, those of the `n` fallen rise again.
    fn blueprint(&mut self, i: usize, n: u32) {
        let side = self.units[i].side;
        let n = if self.endless { n.min(WALLS_STANDING.saturating_sub(self.laid_walls(side)) as u32) } else { n };
        let mine: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].side == side && self.units[k].present()).collect();
        if mine.is_empty() {
            return;
        }
        let x = if side == 0 {
            mine.iter().map(|&k| self.units[k].x + self.units[k].fp()).max().unwrap() + 1
        } else {
            mine.iter().map(|&k| self.units[k].x).min().unwrap() - 2
        };
        // the defense: his walls go up in his own zone, however far his army has gone (not across the field, where
        // the waves come in)
        let x = if !self.endless {
            x
        } else if side == 0 {
            x.min(ZONE)
        } else {
            x.max(W - ZONE - 1)
        };
        let (top, bottom) = (mine.iter().map(|&k| self.units[k].y).min().unwrap(), mine.iter().map(|&k| self.units[k].y + self.units[k].fp()).max().unwrap());
        let mid = (top + bottom) / 2;
        let wall = self.side_wall(side);
        // rows by distance from the middle; in a pattern of four a row: walls on 0 and 1, a gap on 2 and 3
        let mut rows: Vec<i32> = (0..H).filter(|y| (y - mid).rem_euclid(4) < 2).collect();
        rows.sort_by_key(|y| ((y - mid).abs(), *y));
        let mut built = 0;
        for y in rows {
            if built >= n {
                break;
            }
            if self.grid.can_place(side, wall.size, x, y) {
                let w = self.place(side, wall.clone(), x, y);
                self.ev(Event::Summon { u: w });
                self.ev(Event::Cast { u: i, kind: Cast::Lay, t: w });
                built += 1;
            }
        }
    }

    /// Подмена: the enemy's shooter or leader safest behind its line and a body of the swarm's in the thick of the fight
    /// swap places; the shooter is dazed.
    fn swap(&mut self, i: usize) {
        let side = self.units[i].side;
        let mine = |b: &Battle, k: usize| {
            let u = &b.units[k];
            u.side == side && u.present() && !u.t.has(Trait::Leader) && u.t.is_army() && !u.t.has(Trait::Flyer)
        };
        // the swarm's bodies, once: the reckonings below go over them, not over everyone ever on the field
        let ours: Vec<usize> = self.live.iter().copied().filter(|&k| mine(self, k)).collect();
        // how far an enemy is from the nearest of the swarm
        let safety = |b: &Battle, j: usize| ours.iter().map(|&k| b.dist(j, k)).min().unwrap_or(0);
        let Some(e) = self
            .enemies_of(i)
            .filter(|&j| {
                let t = &self.units[j].t;
                (t.range > 1 || t.has(Trait::Caster) || t.has(Trait::Leader)) && !t.has(Trait::Unstoppable) && !t.has(Trait::Anchor) && !t.has(Trait::Wall) && t.is_army()
            })
            .max_by_key(|&j| (safety(self, j), Reverse(j)))
        else {
            return;
        };
        if safety(self, e) < 3 {
            return; // it stands among the swarm already
        }
        // the body of the swarm with the most of its own round it, close to the enemy
        let crowd = |b: &Battle, k: usize| ours.iter().filter(|&&o| o != k && b.dist(o, k) <= 2).count();
        let Some(p) = ours.iter().copied().max_by_key(|&k| (crowd(self, k), Reverse(self.nearest_enemy(k).map(|n| n.1).unwrap_or(99)), Reverse(k))) else {
            return;
        };
        let (es, ex, ey) = (self.units[e].t.size, self.units[e].x, self.units[e].y);
        let (ps, px, py) = (self.units[p].t.size, self.units[p].x, self.units[p].y);
        let eside = self.units[e].side;
        self.grid.sub(es, ex, ey);
        self.grid.sub(ps, px, py);
        let to_e = self.free_spot_near(eside, es, px, py, 3);
        if let Some((nx, ny)) = to_e {
            self.grid.add(eside, es, nx, ny);
            if let Some((qx, qy)) = self.free_spot_near(side, ps, ex, ey, 3) {
                self.grid.add(side, ps, qx, qy);
                self.units[e].x = nx;
                self.units[e].y = ny;
                self.units[p].x = qx;
                self.units[p].y = qy;
                self.units[e].stunned = true;
                self.ev(Event::Swap { a: p, b: e, ax: px, ay: py, bx: ex, by: ey });
                self.ev(Event::Stun { t: e });
                return;
            }
            self.grid.sub(es, nx, ny);
        }
        self.grid.add(eside, es, ex, ey);
        self.grid.add(side, ps, px, py);
    }

    /// Трофеи: an enemy fell near the Maniac — a part of it on the golem of his nearest to it (within 3 of him).
    fn trophy(&mut self, fallen: usize) {
        let fside = self.units[fallen].side;
        let Some(m) = self.live.iter().copied().find(|&k| {
            let u = &self.units[k];
            u.side != fside && u.present() && u.t.has(Trait::Trophies) && self.dist(k, fallen) <= 3
        }) else {
            return;
        };
        let side = self.units[m].side;
        let Some(g) = self.live.iter().copied()
            .filter(|&k| {
                let u = &self.units[k];
                u.side == side && u.present() && u.t.golem && !u.t.has(Trait::Puppet) && u.trophies < 2
            })
            .filter(|&k| self.dist(k, m) <= 3)
            .min_by_key(|&k| (self.dist(k, fallen), k))
        else {
            return;
        };
        self.bolt_on(g, fallen, m);
    }

    /// Трофеи: a part torn off the fallen `fallen` bolted on `g` (by `m`, the Maniac or his scrap heap) — its wings, its
    /// venom, its blades, a golem's module, something sharp.
    pub fn bolt_on(&mut self, g: usize, fallen: usize, m: usize) {
        let f = self.units[fallen].t.clone();
        let mut got = true;
        {
            let t = &mut self.units[g].t;
            let has = |t: &Template, x: Trait| t.traits.contains(&x);
            if f.has(Trait::Leader) && t.fear().is_none() {
                t.traits.push(Trait::Fear { die: 6, radius: 2 }); // its head on a pike
            } else if f.has(Trait::Flyer) && !has(t, Trait::Flyer) && !has(t, Trait::Building) {
                t.traits.push(Trait::Flyer); // a wasp's wings: the golem flies (a building stays where it stands)
            } else if let Some(die) = f.traits.iter().find_map(|x| if let Trait::Venom { die } = x { Some(*die) } else { None }).filter(|_| !t.traits.iter().any(|x| matches!(x, Trait::Venom { .. }))) {
                t.traits.push(Trait::Venom { die });
            } else if f.has(Trait::TwinBlades) && !has(t, Trait::TwinBlades) && t.range <= 1 {
                t.traits.push(Trait::TwinBlades);
            } else if f.has(Trait::Charge) && !has(t, Trait::Charge) {
                t.traits.push(Trait::Charge);
            } else if let Some(die) = f.traits.iter().find_map(|x| if let Trait::Thorns { die } = x { Some(*die) } else { None }).filter(|_| !t.traits.iter().any(|x| matches!(x, Trait::Thorns { .. }))) {
                t.traits.push(Trait::Thorns { die });
            } else if let Some(die) = f.traits.iter().find_map(|x| if let Trait::BurstAcid { die } = x { Some(*die) } else { None }).filter(|_| !t.traits.iter().any(|x| matches!(x, Trait::BurstAcid { .. }))) {
                t.traits.push(Trait::BurstAcid { die });
            } else if f.has(Trait::Glow) && !t.has_ability(|a| matches!(a, Ability::Flash { .. })) {
                t.abilities.push(Ability::Flash { every: 3 });
            } else if f.has(Trait::Spitter) && !t.has_ability(|a| matches!(a, Ability::Spit { .. })) {
                t.abilities.push(Ability::Spit { every: 3, die: 4 });
            } else if f.has(Trait::TowerShield) && !has(t, Trait::TowerShield) {
                t.traits.push(Trait::TowerShield); // a shieldman's shield: those behind it are hidden from the shooters
            } else if f.has(Trait::Reach) && !has(t, Trait::Reach) && t.range <= 1 {
                t.traits.push(Trait::Reach); // a pike: the blow goes on into the one behind
            } else if f.has(Trait::Hunt) && !has(t, Trait::Leap) && t.speed > 0 {
                got = false; // a wolf's legs: it leaps at once (below)
            } else if let Some(a) = f.abilities.first().copied().filter(|_| f.golem && t.abilities.len() < 4) {
                t.abilities.push(a);
            } else if f.has(Trait::Leap) {
                got = false; // the legs: it leaps at once (below)
            } else {
                t.bonus += 1; // jaws, a spike, a blade: something sharp
            }
        }
        self.units[g].trophies += 1;
        if f.has(Trait::Charge) {
            self.units[g].charged = false;
        }
        self.ev(Event::Cast { u: m, kind: Cast::Trophy, t: g });
        if !got && self.units[g].t.speed > 0 {
            self.leap(g);
        }
    }

    /// Мимикрия: a machine broken below half its health or fallen — its enemy's mimics take up its weapon, in place of
    /// the one they had.
    fn take_apart(&mut self, t: usize) {
        let u = &self.units[t];
        if !(u.t.golem || matches!(u.t.name.as_ref(), "Изобретатель" | "Маньяк" | "Зодчий" | "Отец колосса")) || u.t.has(Trait::Puppet) {
            return;
        }
        let took = match crate::data::unit_key(&u.t.name) {
            Some("mudrets" | "izobretatel") => MIMIC_SHOCK,
            Some("gorn") => MIMIC_FIRE,
            Some("strazh" | "kamenshchik" | "zodchiy") => MIMIC_SHELL,
            Some("orudie" | "otets_kolossa") => MIMIC_BLUNT,
            Some("mekhanik") => MIMIC_MEND,
            Some("manyak") => MIMIC_EDGE,
            _ => 0,
        };
        // one weapon at a time: the last machine broken (a mimic copies, it does not hoard)
        if took != 0 {
            self.mimicry[1 - u.side as usize % 2] = took;
        }
    }

    /// Стрекот: every second round an enemy with four or more chirring bodies beside it shakes with their chirr (metal
    /// rings with it) and loses its blow.
    fn resonates(&self, i: usize) -> bool {
        if !self.round.is_multiple_of(2) || self.units[i].t.has(Trait::Wall) {
            return false;
        }
        let side = self.units[i].side;
        self.live.iter().copied().filter(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Chirr) && self.dist(i, k) <= 1).count() >= 4
    }

    /// Паутина: a web on the unit's cells and every cell round them, the enemy's too (who stands there is stuck); at the
    /// mutation's third level (Ловчая нить) a thread flies on to the nearest enemy shooter within 4 cells and holds it.
    fn spin(&mut self, i: usize) {
        let (x, y, f, side) = (self.units[i].x, self.units[i].y, self.units[i].fp(), self.units[i].side as i8);
        for yy in (y - 1).max(0)..(y + f + 1).min(H) {
            for xx in (x - 1).max(0)..(x + f + 1).min(W) {
                self.web[Grid::idx(xx, yy)] = side;
            }
        }
        if self.units[i].t.level(Trait::Spinner) >= 3 {
            let shooter = self
                .enemies_of(i)
                .filter(|&j| self.units[j].t.range > 1 && self.dist(i, j) <= 4 && !self.on_enemy(j, &self.web))
                .min_by_key(|&j| (self.dist(i, j), j));
            if let Some(j) = shooter {
                let cells: Vec<usize> = self.cells_of(j).collect();
                for c in cells {
                    self.web[c] = side;
                }
                self.ev(Event::Glue { t: j });
            }
        }
    }

    /// Fire on a unit standing in a web: the web flares up and the fire runs along it, two cells at most, setting
    /// alight everyone on the burning threads, the spinners too.
    fn web_fire(&mut self, t: usize) {
        let seeds: Vec<usize> = self.cells_of(t).filter(|&c| self.web[c] != -1).collect();
        if seeds.is_empty() {
            return;
        }
        let mut burnt = vec![false; self.web.len()];
        let mut queue: VecDeque<(usize, u32)> = VecDeque::new();
        for c in seeds {
            burnt[c] = true;
            self.web[c] = -1;
            queue.push_back((c, 0));
        }
        while let Some((c, depth)) = queue.pop_front() {
            if depth >= 2 {
                continue;
            }
            let (cx, cy) = ((c as i32) % W, (c as i32) / W);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= W || ny >= H {
                    continue;
                }
                let k = Grid::idx(nx, ny);
                if self.web[k] != -1 && !burnt[k] {
                    burnt[k] = true;
                    self.web[k] = -1;
                    queue.push_back((k, depth + 1));
                }
            }
        }
        for k in self.live.clone() {
            if self.units[k].present() && !self.units[k].t.armor_type.immune(Dmg::Fire) && self.cells_of(k).any(|c| burnt[c]) {
                self.units[k].burn = self.units[k].burn.max(3);
            }
        }
    }

    fn adjacent_enemies(&self, i: usize) -> Vec<usize> {
        let mut v: Vec<usize> = self.enemies_of(i).filter(|&j| self.dist(i, j) <= 1).collect();
        v.sort_by_key(|&j| (self.units[j].hp, j));
        v
    }

    fn melee_target(&self, i: usize) -> Option<usize> {
        let all = self.adjacent_enemies(i);
        if self.besieges(i) {
            if let Some(&j) = all.iter().find(|&&j| self.stone(j)) {
                return Some(j);
            }
        }
        // Сержант, Вожак: those of his beside him strike whom he strikes
        if let Some(f) = self.squad_head(i).and_then(|h| self.units[h].focus) {
            if all.contains(&f) && self.units[f].present() {
                return Some(f);
            }
        }
        let adj: Vec<usize> = all.iter().copied().filter(|&j| !self.is_wall(j)).collect();
        if adj.is_empty() {
            return all.first().copied(); // nothing but a wall beside: break it
        }
        let mark = self.mark[self.units[i].side as usize];
        let flyer = self.units[i].t.has(Trait::Flyer);
        let known = &self.memory[self.units[i].side as usize % 2];
        // Загон (the tribute's second level): the swarm strikes first at the enemies within two cells of its Devourer —
        // there they are his meal
        let side = self.units[i].side;
        let maw = if self.units[i].t.level(Trait::Tribute) >= 2 {
            self.live.iter().copied().find(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader))
        } else {
            None
        };
        adj.iter()
            .copied()
            .find(|&j| self.units[j].t.has(Trait::Zaslon) || (self.units[j].t.has(Trait::Bulwark) && self.units[j].curled))
            .or_else(|| adj.iter().copied().find(|&j| self.units[j].kind.is_some_and(|k| known.contains(&k))))
            .or_else(|| adj.iter().copied().find(|&j| Some(j) == mark))
            .or_else(|| maw.and_then(|d| adj.iter().copied().find(|&j| self.dist(d, j) <= 2)))
            .or_else(|| if flyer { adj.iter().copied().find(|&j| self.units[j].t.range > 1 || self.units[j].t.has(Trait::Leader)) } else { None })
            .or(adj.first().copied())
    }

    fn ranged_target(&self, i: usize, range: u32) -> Option<usize> {
        // a midge cloud on the shooter: it sees nothing to aim at
        if self.enemies_of(i).any(|j| self.units[j].t.has(Trait::Cloud) && self.dist(i, j) <= 1) {
            return None;
        }
        let far = self.units[i].t.has(Trait::Navodka);
        let night = self.weather == Weather::Night && !self.units[i].t.has(Trait::Flare);
        // Приманка (the mirage's second level): the ghosts draw the shots first
        let decoy = self.side_level_any(1 - self.units[i].side % 2, Trait::Mirage) >= 2;
        // Подзорная труба: the enemy's shooters and casters first
        let spy = self.units[i].t.has(Trait::Spyglass);
        // the defense: the waves' shooters aim at the towers first — the buildings that shoot back
        let towers = self.endless && self.units[i].side == 1;
        let tower = |j: usize| self.units[j].t.has(Trait::Building) && self.units[j].t.range > 1 && !self.units[j].t.has(Trait::NoAttack);
        self.enemies_of(i)
            .filter(|&j| !self.is_wall(j))
            .map(|j| (j, self.dist(i, j)))
            .filter(|&(j, d)| d <= range as i32 && (!night || d <= NIGHT_SIGHT || self.lit(j)) && !self.covered(i, j))
            // at night what burns or glows draws every eye
            .min_by_key(|&(j, d)| (!(decoy && self.units[j].t.has(Trait::Ghost)), !(spy && self.shooter(j)), !(towers && tower(j)), !self.units[j].t.has(Trait::Glow), night && !self.lit(j), if far { -d } else { d }, self.units[j].hp, j))
            .map(|(j, _)| j)
    }

    fn normal_attack(&mut self, i: usize, hits: &mut Vec<Hit>) {
        let (die, bonus, dmg, range) = {
            let t = &self.units[i].t;
            (t.die, t.bonus, t.dmg, t.range + u32::from(t.range > 1 && self.units[i].aura & AURA_REACH != 0))
        };
        let dmg = self.mimic_dmg(i, dmg);
        // Гаснет: with the firebox out a fire blow is only a blow
        let dmg = if dmg == Dmg::Fire && self.units[i].doused_until >= self.round { Dmg::Blunt } else { dmg };
        let probivnoy = self.units[i].t.has(Trait::Probivnoy);
        if self.units[i].t.has(Trait::Caster) {
            // a spell: no secondary weapon; in melee it goes off one time in four; full power at any range
            if !self.adjacent_enemies(i).is_empty() && self.rng.die(4) != 1 {
                return;
            }
            let Some(j) = self.ranged_target(i, range) else { return };
            let raw = self.roll(i, die, bonus);
            hits.push(Hit { attacker: i, target: j, raw, dmg, ..Default::default() });
            // lightning leaps on to two more enemies beside the target, at half its power (CONCEPT.md, «Молния»);
            // Цепная молния: on as a chain — from the one struck to the nearest within 2 cells of it, and on
            if dmg == Dmg::Shock {
                let chain = self.units[i].t.abilities.iter().find_map(|a| if let Ability::Lightning { n } = *a { Some(n) } else { None });
                if let Some(n) = chain {
                    let mut struck = vec![j];
                    for _ in 0..n {
                        let last = *struck.last().unwrap();
                        let next = self
                            .enemies_of(i)
                            .filter(|&v| !struck.contains(&v) && !self.is_wall(v) && self.dist(v, last) <= 2)
                            .min_by_key(|&v| (self.dist(v, last), v));
                        let Some(v) = next else { break };
                        self.ev(Event::Arc { a: last, b: v });
                        hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, ..Default::default() });
                        struck.push(v);
                    }
                } else {
                    for v in self.beside(i, j, 2) {
                        hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, ..Default::default() });
                    }
                }
            }
            return;
        }
        if range > 1 {
            let adj = self.adjacent_enemies(i);
            if !adj.is_empty() {
                if self.units[i].t.has_ability(|a| *a == Ability::PointBlank) {
                    self.ev(Event::Cast { u: i, kind: Cast::PointBlank, t: adj[0] });
                    for &j in adj.iter().take(3) {
                        let raw = self.rng.damage(die, bonus);
                        hits.push(Hit { attacker: i, target: j, raw, dmg, probivnoy, melee: true, ..Default::default() });
                    }
                } else {
                    // secondary weapon: half power, blunt
                    let raw = (self.rng.damage(die, bonus) + 1) / 2;
                    hits.push(Hit { attacker: i, target: adj[0], raw, dmg: Dmg::Blunt, probivnoy, melee: true, ..Default::default() });
                }
                return;
            }
            if self.units[i].t.has(Trait::Spitter) {
                return; // between its spits the spider does not shoot
            }
            if self.units[i].t.has(Trait::Reload) && self.round.is_multiple_of(2) {
                return; // Перезарядка: it winds its crossbow
            }
            let Some(j) = self.ranged_target(i, range) else { return };
            // Дымовая труба: a shot into the smoke or out of it is lost one time in two
            if self.smoke_miss(i, j) || self.dome_block(i, j) {
                return;
            }
            let mut raw = self.roll(i, die, bonus + self.units[i].zeal);
            let far_half = self.dist(i, j) > (range as i32 + 1) / 2;
            // Подзорная труба: a shot at the enemy's shooters counts; awoken, the far half no longer halves it
            if self.units[i].t.has(Trait::Spyglass) && self.shooter(j) {
                self.note(self.units[i].side, Artifact::Truba, 1);
            }
            if far_half && !self.units[i].t.has(Trait::Navodka) && !self.units[i].t.has(Trait::Awake { a: Artifact::Truba }) {
                raw = (raw + 1) / 2;
            }
            let (venom, infect) = self.blow_effects(i);
            let ignite = self.units[i].t.has(Trait::Flare) || self.fire_core(i) || self.units[i].t.has(Trait::Bounce);
            let stun = self.volt_stun(i, j);
            // Многоствольник: the barrels spin up round after round of fire — one, two, three shots; every round without
            // fire they run down a barrel
            let barrels = if self.units[i].t.has(Trait::Gatling) {
                let round = self.round;
                let u = &mut self.units[i];
                let idle = round.saturating_sub(u.spun + 1).min(3) as u8;
                u.spin = (u.spin.saturating_sub(idle) + 1).clamp(1, 3);
                u.spun = round;
                u.spin
            } else {
                1
            };
            let breaker = self.units[i].t.has(Trait::Breaker);
            hits.push(Hit { attacker: i, target: j, raw, dmg, probivnoy, venom, infect, ignite, breaker, stun, ..Default::default() });
            self.carry_on(i, j, raw, dmg, false, hits);
            for _ in 1..barrels {
                let mut r = self.roll(i, die, bonus + self.units[i].zeal);
                if far_half && !self.units[i].t.has(Trait::Navodka) && !self.units[i].t.has(Trait::Awake { a: Artifact::Truba }) {
                    r = (r + 1) / 2;
                }
                hits.push(Hit { attacker: i, target: j, raw: r, dmg, probivnoy, venom, infect, ignite, ..Default::default() });
            }
            // Длинный ствол: the shot goes on into the enemy right behind the target
            if self.units[i].t.has(Trait::Pierce) {
                let dj = self.dist(i, j);
                if let Some(v) =
                    self.enemies_of(i).filter(|&v| v != j && self.dist(v, j) <= 1 && self.dist(i, v) > dj).min_by_key(|&v| (self.dist(i, v), v))
                {
                    hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, probivnoy, ignite, ..Default::default() });
                }
            }
            // Калёное ядро: the ball rolls on past the one it hit, a burning trail behind it
            if self.units[i].t.has(Trait::Hotshot) {
                self.hot_roll(i, j, raw, hits);
            }
            // Скачущее ядро: the ball bounces on from enemy to enemy
            if self.units[i].t.has(Trait::Bounce) {
                self.bounce(i, j, raw, hits);
            }
            // Грозовое ядро: the shot's lightning leaps to two beside the target
            self.volt_leap(i, j, raw, hits);
            // Дальний плевок: the acid splashes the target's neighbours
            if self.units[i].t.has(Trait::Splash) {
                for v in self.beside(i, j, 8) {
                    hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg, ..Default::default() });
                }
            }
            // Кирпичи навесом: the throw lands on the whole cell, the small ones there stunned one time in two
            if self.units[i].t.has(Trait::Lob) {
                let (cx, cy) = (self.units[j].x, self.units[j].y);
                let cell: Vec<usize> =
                    self.enemies_of(i).filter(|&v| v != j && self.units[v].fp() == 1 && (self.units[v].x, self.units[v].y) == (cx, cy)).collect();
                for v in cell {
                    let stun = self.units[v].t.size <= 2 && self.rng.die(2) == 1;
                    hits.push(Hit { attacker: i, target: v, raw, dmg, stun, ..Default::default() });
                }
            }
            // a heavy shot (blunt, from one bigger by 2+) lands on the whole cell of small ones, as a trampling does
            if dmg == Dmg::Blunt && self.units[i].t.size >= self.units[j].t.size + 2 && self.units[j].fp() == 1 {
                let (cx, cy) = (self.units[j].x, self.units[j].y);
                let more: Vec<usize> = self
                    .enemies_of(i)
                    .filter(|&v| v != j && self.units[v].fp() == 1 && self.units[v].x == cx && self.units[v].y == cy && !self.units[v].t.has(Trait::Flyer))
                    .collect();
                for v in more {
                    hits.push(Hit { attacker: i, target: v, raw, dmg, probivnoy, ..Default::default() });
                }
            }
            return;
        }
        let Some(j) = self.melee_target(i) else { return };
        if self.units[i].t.has(Trait::Sergeant) || self.units[i].t.has(Trait::Alpha) {
            self.units[i].focus = Some(j);
        }
        // Свора: the Devourer's prey is his whole swarm's
        if self.units[i].t.has(Trait::Grows) && self.units[i].t.has(Trait::Leader) && self.side_level(self.units[i].side, Trait::Pack) > 0 {
            self.mark[self.units[i].side as usize] = Some(j);
        }
        // Цепная пила: it bites from the first blow, at the same one again deeper; a new one, and it starts again
        if self.units[i].t.has(Trait::Saw) {
            let u = &mut self.units[i];
            if u.bite_on == Some(j) {
                u.bite = (u.bite + SAW_BITE).min(SAW_DEEP);
            } else {
                u.bite_on = Some(j);
                u.bite = SAW_BITE;
            }
        }
        self.melee_blow(i, j, hits);
        // Коса-маятник: the swing goes on in an arc — through the enemies beside it nearest its target, two at most, each
        // a point weaker (round the whole body it cut a ring of wolves at a blow on the Colossus's size)
        if self.units[i].t.has(Trait::Sweep) {
            let mut rest: Vec<usize> = self.adjacent_enemies(i).into_iter().filter(|&w| w != j && !self.is_wall(w)).collect();
            rest.sort_by_key(|&w| (self.dist(w, j), w));
            rest.truncate(SWEEP_ARC);
            for (k, w) in rest.into_iter().enumerate() {
                self.melee_blow_less(i, w, hits, k as i32 + 1);
            }
        }
        // Пила-вихрь: the saw goes round — every enemy beside him
        if self.units[i].t.has(Trait::Whirl) {
            for w in self.adjacent_enemies(i).into_iter().filter(|&w| w != j) {
                self.melee_blow(i, w, hits);
            }
        }
        if self.units[i].t.has(Trait::TwinBlades) {
            let j2 = self.adjacent_enemies(i).into_iter().find(|&x| x != j).unwrap_or(j);
            self.melee_blow(i, j2, hits);
        }
        if self.units[i].t.has_ability(|a| *a == Ability::Flail) {
            if let Some(&j2) = self.adjacent_enemies(i).iter().find(|&&x| x != j) {
                self.melee_blow(i, j2, hits);
            }
        }
    }

    /// Up to `n` enemies of `i` standing right beside `j` (not `j`): where a leaping bolt goes on to.
    /// Матёрый (a wave's body a rank up, once for each rank): what its blow did not need to fell the one struck goes on
    /// into the enemies beside that one — one at the first rank, three at the second, seven at the third and on: as many
    /// bodies as it stands for, each soaking its share. A rank halves a wave's bodies and doubles each: without it a
    /// ranked wave's might was lost on a swarm's small bodies (a rank-6 bite of 250 felled one body of 6 health). The
    /// soak is reckoned by health and armor before the round's blows land, as the Piledriver's.
    fn carry_on(&self, i: usize, first: usize, raw: i32, dmg: Dmg, melee: bool, hits: &mut Vec<Hit>) {
        let lv = self.units[i].t.level(Trait::Seasoned).min(SEASONED_MOST);
        let n = (1usize << lv) - 1;
        if n == 0 || self.units[first].side == self.units[i].side {
            return;
        }
        let soak = |t: usize| {
            let at = self.units[t].t.armor_type;
            let soak = self.units[t].hp.max(0) + self.units[t].armor.max(0);
            if at.resists(dmg) {
                soak * 2
            } else if at.weak_to(dmg) {
                (soak + 1) / 2
            } else {
                soak
            }
        };
        let mut left = raw - soak(first);
        if left <= 0 {
            return;
        }
        for v in self.beside(i, first, n) {
            if self.is_wall(v) || self.stone(v) {
                continue;
            }
            hits.push(Hit { attacker: i, target: v, raw: left, dmg, melee, ..Default::default() });
            left -= soak(v);
            if left <= 0 {
                break;
            }
        }
    }

    fn beside(&self, i: usize, j: usize, n: usize) -> Vec<usize> {
        let (jx, jy, jf) = (self.units[j].x, self.units[j].y, self.units[j].fp());
        self.enemies_of(i)
            .filter(|&v| v != j && rect_dist(jx, jy, jf, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
            .take(n)
            .collect()
    }

    /// A melee blow; trampling (size bigger by 2+) hits everyone in the target's cell.
    fn melee_blow(&mut self, i: usize, j: usize, hits: &mut Vec<Hit>) {
        self.melee_blow_less(i, j, hits, 0);
    }

    /// The same, `less` weaker (a sweep's later ones).
    fn melee_blow_less(&mut self, i: usize, j: usize, hits: &mut Vec<Hit>, less: i32) {
        let (die, bonus, dmg, size) = {
            let t = &self.units[i].t;
            (t.die, t.bonus, t.dmg, t.size)
        };
        let dmg = self.mimic_dmg(i, dmg);
        let mimic = if self.units[i].t.has(Trait::Mimic) { self.mimicry[self.units[i].side as usize % 2] } else { 0 };
        // Метка under the Hive Mind: the swarm strikes the marked one where its armor parts — the armor holds nothing
        let gaps = Some(j) == self.mark[self.units[i].side as usize] && self.hive(self.units[i].side);
        let probivnoy = self.units[i].t.has(Trait::Probivnoy);
        let tj = &self.units[j];
        // the Devourer at its third stage, the Colossus's size: the blow tramples every enemy of size 5 or less beside it
        let colossal = (self.units[i].t.has(Trait::ThirdStage) || (self.units[i].t.has(Trait::Grows) && self.side_level(self.units[i].side, Trait::ThirdStage) > 0)) && self.units[i].growth >= 3;
        // a flyer is not trampled: it is over the blow, not under the foot
        let victims: Vec<usize> = if colossal {
            let mut v = vec![j];
            v.extend(self.adjacent_enemies(i).into_iter().filter(|&k| k != j && self.units[k].t.size <= 5));
            if v.len() > 1 {
                self.ev(Event::Cast { u: i, kind: Cast::Trample, t: i });
            }
            v
        } else if size >= tj.t.size + 2 && tj.fp() == 1 {
            let (cx, cy) = (tj.x, tj.y);
            self.enemies_of(i)
                .filter(|&v| v == j || (self.units[v].fp() == 1 && self.units[v].x == cx && self.units[v].y == cy && !self.units[v].t.has(Trait::Flyer)))
                .collect()
        } else {
            vec![j]
        };
        let mut extra = -less;
        // Цепная пила: as deep as it has bitten into this one
        if self.units[i].t.has(Trait::Saw) && self.units[i].bite_on == Some(j) {
            extra += self.units[i].bite;
        }
        if self.units[i].t.has(Trait::Stroy) && self.allies_adjacent(i) >= 3 {
            extra += 1;
        }
        // Свора: the Devourer's prey, +1 (the Hive Mind's mark parts the armor instead — above)
        if Some(j) == self.mark[self.units[i].side as usize] && !gaps {
            extra += 1;
        }
        extra += 2 * self.units[i].growth as i32;
        // Охота стаей: every other wolf beside the prey, +1
        if self.units[i].t.has(Trait::Hunt) {
            let side = self.units[i].side;
            let pack = self.live.iter().copied()
                .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Hunt) && self.dist(k, j) <= 1)
                .count();
            extra += pack.min(3) as i32;
        }
        let (me, prey) = (&self.units[i], &self.units[j]);
        // Против великанов: the pike at a big one +2; Рыцарский вызов: the Master at a leader or a boss +2;
        // Жажда крови: the ghoul at one below half its health +2; Ярость: a beast below half its own health +2
        if me.t.has(Trait::GiantBane) && prey.t.size >= 5 {
            extra += 2;
        }
        if me.t.has(Trait::Duel) && (prey.t.has(Trait::Leader) || prey.t.has(Trait::Boss)) {
            extra += 2;
        }
        if me.t.has(Trait::Bloodlust) && prey.hp * 2 < prey.t.hp {
            extra += 2;
        }
        if me.t.has(Trait::Rage) && me.hp * 2 < me.t.hp {
            extra += 2;
        }
        extra += me.zeal;
        // the Maniac's edge +2; a Forge's fire: it sets alight and +1
        if mimic & MIMIC_EDGE != 0 {
            extra += 2;
        }
        if mimic & MIMIC_FIRE != 0 {
            extra += 1;
        }
        let charge = self.units[i].t.has(Trait::Charge) && !self.units[i].charged;
        self.units[i].charged = true;
        let me = self.units[i].side;
        if charge {
            self.note(me, Artifact::Sapogi, victims.len() as u32);
        }
        // Загонная охота (the boots and the trap): a blow from the run-up holds the struck one where it stands a round
        let drive = charge && self.bond(me, Pair::Okhota);
        let (venom, infect) = self.blow_effects(i);
        for v in victims {
            let mut raw = self.roll(i, die, bonus + extra);
            if charge {
                raw = raw * 3 / 2;
            }
            if drive && !self.units[v].t.has(Trait::Unstoppable) {
                self.units[v].stuck_until = self.units[v].stuck_until.max(self.round + 1);
            }
            // a blow at one caught in its web: half as hard again
            if self.on_enemy(v, &self.web) && self.units[v].side != self.units[i].side {
                raw = raw * 3 / 2;
            }
            let torch = self.units[i].t.has(Trait::Torch) && self.units[i].doused_until < self.round;
            let ignite = mimic & MIMIC_FIRE != 0 || self.units[i].t.has(Trait::Blazing) || torch || self.fire_core(i);
            let knock = charge || self.has_set(self.units[i].side, Element::Impact);
            let stun = self.volt_stun(i, v);
            hits.push(Hit { attacker: i, target: v, raw, dmg, probivnoy, gaps: gaps && v == j, melee: true, knock, venom, infect, ignite, stun, ..Default::default() });
            self.carry_on(i, v, raw, dmg, true, hits);
            self.volt_leap(i, v, raw, hits);
            // Длинные лапы: the sting goes on into the one right behind
            if self.units[i].t.has(Trait::Reach) {
                let dv = self.dist(i, v);
                if let Some(w) =
                    self.enemies_of(i).filter(|&w| w != v && self.dist(w, v) <= 1 && self.dist(i, w) > dv).min_by_key(|&w| (self.dist(i, w), w))
                {
                    hits.push(Hit { attacker: i, target: w, raw, dmg, venom, melee: true, ..Default::default() });
                }
            }
            // Брызги (Кислотные жвалы, the second level; a spitter's far spit in the shot above): the bite splashes one
            // enemy beside the target, half
            if self.units[i].t.has(Trait::Splash) {
                for w in self.beside(i, v, 1) {
                    hits.push(Hit { attacker: i, target: w, raw: (raw + 1) / 2, dmg, melee: true, ..Default::default() });
                }
            }
            // Цепной шокер: the blow leaps to two beside the target
            if self.units[i].t.has(Trait::Chain) {
                for w in self.beside(i, v, 2) {
                    hits.push(Hit { attacker: i, target: w, raw: (raw + 1) / 2, dmg: Dmg::Shock, ..Default::default() });
                }
            }
        }
        // Искрящий молот: a spark off the blow — an enemy beside the target catches fire
        if self.units[i].t.has(Trait::Sparks) {
            if let Some(w) = self.beside(i, j, 1).first().copied() {
                if !self.units[w].t.armor_type.immune(Dmg::Fire) {
                    self.units[w].burn = self.units[w].burn.max(2);
                    self.ev(Event::Cast { u: i, kind: Cast::Kindle, t: w });
                    if self.on_ground(w, OIL) {
                        self.ignite(w);
                    }
                }
            }
        }
        // Кочерга: the blow throws the enemy into the fire
        if self.units[i].t.has(Trait::Poker) && self.units[j].present() {
            self.poke(i, j);
        }
    }

    fn blow_effects(&self, i: usize) -> (u32, bool) {
        let t = &self.units[i].t;
        let venom = t.traits.iter().find_map(|x| if let Trait::Venom { die } = x { Some(*die) } else { None }).unwrap_or(0);
        // Заразный укус (the carriers' second level): their bite infects too; Чумной костяк (the risen's graft): a body
        // risen again
        (venom, t.has(Trait::Infects) || t.level(Trait::Carriers) >= 2 || (t.has(Trait::Husk) && t.has(Trait::PlagueMarrow)))
    }

    fn repair(&mut self, i: usize, amount: i32) -> bool {
        let side = self.units[i].side;
        let best = self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
            .filter(|&k| self.dist(i, k) <= 1 && self.units[k].hp < self.units[k].t.hp && self.mendable(k))
            .max_by_key(|&k| (self.units[k].t.hp - self.units[k].hp, Reverse(k)));
        let Some(k) = best else { return false };
        let heal = amount.min(self.units[k].t.hp - self.units[k].hp);
        self.units[k].hp += heal;
        self.ev(Event::Heal { u: i, t: k, amount: heal });
        true
    }

    /// Damage after vulnerability, stun, armor, resistance and elemental resistance.
    pub fn calc(&self, target: usize, raw: i32, dmg: Dmg, probivnoy: bool) -> i32 {
        self.calc_bare(target, raw, dmg, probivnoy, false)
    }

    /// The same; `bare` — struck where its armor parts (the Hive Mind's mark): the armor holds nothing.
    fn calc_bare(&self, target: usize, raw: i32, dmg: Dmg, probivnoy: bool, bare: bool) -> i32 {
        if bare {
            return crate::model::mitigate(raw, dmg, &self.units[target].t, 0, self.units[target].stunned, false);
        }
        let t = &self.units[target];
        // a mimic that broke a Guard: its shell two points harder
        let shell = 2 * (t.t.has(Trait::Mimic) && self.mimicry[t.side as usize % 2] & MIMIC_SHELL != 0) as i32;
        // Стена щитов: +1 for every shieldman of its own beside it, up to +2
        let wall = if t.t.has(Trait::ShieldWall) {
            self.live.iter().copied()
                .filter(|&k| k != target && self.units[k].side == t.side && self.units[k].present() && self.units[k].t.has(Trait::ShieldWall) && self.dist(k, target) <= 1)
                .count()
                .min(2) as i32
        } else {
            0
        };
        crate::model::mitigate(raw, dmg, &t.t, t.armor + shell + wall, t.stunned, probivnoy)
    }

    fn apply(&mut self, h: Hit) {
        let mut h = h;
        let mut t = h.target;
        if !self.units[t].present() {
            return; // already dead: the blow is wasted
        }
        // the defense's buildings: the forge's heat sets the blow's target burning; steam or cover halves a shot
        // Раскалённые клинки: this round every blow of the golem sets alight
        if self.units[h.attacker].aura & AURA_FIRE != 0 || self.units[h.attacker].blazing == self.round {
            h.ignite = true;
        }
        if !h.melee && (self.units[t].aura & AURA_COVER != 0 || self.behind_wall(t) || self.loophole(t)) {
            h.raw = (h.raw + 1) / 2;
        }
        if self.units[t].t.has(Trait::Ghost) {
            // a ghost of the mirage: the blow goes through it, and it melts away — Лопающийся мираж (the mirage's graft):
            // it bursts in the face of the one that struck it beside it, stunned
            self.ev(Event::Hit { a: h.attacker, t, dmg: 0 });
            let a = h.attacker;
            if self.units[t].t.has(Trait::Pop) && a < self.units.len() && self.units[a].side != self.units[t].side && self.dist(a, t) <= 1 && !self.is_wall(a) {
                self.stun(a);
            }
            self.kill(t);
            return;
        }
        if self.units[t].t.golem {
            let side = self.units[t].side;
            let guard = self.live.iter().copied().find(|&k| {
                k != t
                    && self.units[k].side == side
                    && self.units[k].present()
                    && !self.units[k].intercept_used
                    && self.units[k].t.has_ability(|a| *a == Ability::Intercept)
                    && self.dist(k, t) <= 1
            });
            if let Some(k) = guard {
                self.units[k].intercept_used = true;
                t = k;
            }
        }
        // Живой щит: a body of the Mother's beside her takes the blow meant for her
        let guarded = self.units[t].t.has(Trait::Grows) && self.units[t].t.has(Trait::Leader) && self.side_level(self.units[t].side, Trait::Bodyguard) > 0;
        if self.units[t].t.has(Trait::Escort) || guarded {
            let side = self.units[t].side;
            if let Some(k) = self.live.iter().copied()
                .filter(|&k| {
                    k != t
                        && self.units[k].side == side
                        && self.units[k].present()
                        && self.units[k].t.is_army()
                        && !self.units[k].t.has(Trait::Leader)
                })
                .filter(|&k| self.dist(k, t) <= 1)
                .min_by_key(|&k| (self.units[k].t.size, k))
            {
                t = k;
            }
        }
        // Костяной щит: a dead one of the Necromancer's beside him takes the blow meant for him (raised ones too)
        if self.units[t].t.has(Trait::BoneShield) {
            let side = self.units[t].side;
            if let Some(k) = self.live.iter().copied()
                .filter(|&k| k != t && self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Undead) && !self.units[k].t.has(Trait::Leader))
                .filter(|&k| self.dist(k, t) <= 1)
                .min_by_key(|&k| (self.units[k].t.size, k))
            {
                t = k;
            }
        }
        // Отражатель: an enemy's first blow at it in the battle comes back at the one who struck, of the same kind
        let a0 = h.attacker;
        if self.units[t].t.has(Trait::Reflector)
            && !self.units[t].reflected
            && h.raw > 0
            && a0 != t
            && self.units[a0].present()
            && self.units[a0].side != self.units[t].side
            && !self.is_wall(a0)
        {
            self.units[t].reflected = true;
            self.ev(Event::Cast { u: t, kind: Cast::Reflect, t: a0 });
            self.apply(Hit { attacker: t, target: a0, raw: h.raw, dmg: h.dmg, melee: h.melee, ..Default::default() });
            return;
        }
        let mut raw = if self.units[h.attacker].overloaded == self.round { h.raw * 2 } else { h.raw };
        // Отбойник: the blow knocks the struck one back — with no room behind it (a wall, the field's edge, a body) it is
        // crushed against it instead, the blow double
        if h.breaker && self.units[t].side != self.units[a0].side && !self.rooted(t) && !self.is_wall(t) && !self.units[t].t.has(Trait::Building) {
            if self.pinned(t, a0) {
                raw *= 2;
                self.ev(Event::Cast { u: a0, kind: Cast::Breaker, t });
            } else {
                h.knock = true;
            }
        }
        if h.melee && self.besieges(h.attacker) && self.stone(t) {
            raw *= 2;
        }
        // what a blow of steel, a point or a stone does to the dead: Бесплотная — half; Пустые рёбра — a shot half;
        // Павеза — a shot at a crossbowman winding its crossbow half
        let physical = matches!(h.dmg, Dmg::Slash | Dmg::Pierce | Dmg::Blunt);
        let tt = &self.units[t].t;
        if physical && (tt.has(Trait::Incorporeal) || (!h.melee && tt.has(Trait::Hollow))) {
            raw -= raw / 2;
        }
        if !h.melee && tt.has(Trait::Pavise) && tt.has(Trait::Reload) && self.round.is_multiple_of(2) {
            raw -= raw / 2;
        }
        // Гранёные кости: the die's highest face strikes double, and stuns (awoken, the face below it too); Шальная
        // искра: its highest face counts — awoken, it sets the struck one alight
        let mut stun = h.stun;
        let mut ignite = h.ignite;
        let a_side = self.units[h.attacker].side;
        let foe0 = self.units[t].side != a_side;
        let (loaded, spark, top, dice_top) = {
            let att = &self.units[h.attacker].t;
            let top = att.die as i32 + att.bonus;
            (att.has(Trait::LoadedDice), att.has(Trait::Spark), top, top - i32::from(att.die > 1 && att.has(Trait::Awake { a: Artifact::Grani })))
        };
        if loaded && h.raw >= dice_top && h.raw > 0 {
            raw *= 2;
            stun = true;
            if foe0 {
                self.note(a_side, Artifact::Grani, 1);
            }
        }
        if spark && foe0 && h.raw >= top && h.raw > 0 {
            self.note(a_side, Artifact::Iskra, 1);
            if self.units[h.attacker].t.has(Trait::Awake { a: Artifact::Iskra }) {
                ignite = true;
            }
        }
        // Зеркало одиночества: one with none of its own beside it strikes double
        if foe0 && self.units[h.attacker].t.has(Trait::Lone) && self.units[h.attacker].present() && self.allies_adjacent(h.attacker) == 0 {
            raw *= 2;
            self.note(a_side, Artifact::Zerkalo, 1);
        }
        // Цепь каторжника, awoken: a blow at a chained one is half as hard again
        if foe0 && self.units[t].shackled >= self.round && self.units[h.attacker].t.has(Trait::Awake { a: Artifact::Tsep }) {
            raw = raw * 3 / 2;
        }
        // Кадило: the smoke over the army — the enemy's shots and spells at it half as hard (the first rounds; awoken,
        // the whole battle)
        let t_side = self.units[t].side;
        if foe0 && !h.melee && self.carries(t_side, Artifact::Kadilo) && (self.round <= self.began + SMOKE || self.awake(t_side, Artifact::Kadilo)) {
            raw -= raw / 2;
            self.note(t_side, Artifact::Kadilo, 1);
        }
        // standing in the enemy's honey: the blow sticks and lands weaker
        if self.on_enemy(h.attacker, &self.honey) {
            raw -= raw / 2;
        }
        // Дрожь (the chirr's second level): one the chirr shakes this round takes blows half as hard again
        let foe = self.units[t].side != self.units[h.attacker].side;
        if foe && self.units[t].shaken == self.round && self.side_level_any(self.units[h.attacker].side, Trait::Chirr) >= 2 {
            raw = raw * 3 / 2;
        }
        // Хрупкость (the rust's second level): an infected enemy whose armor has rusted away takes blows half as hard again
        if foe && self.units[t].armor == 0 && self.units[t].infected == Some(self.units[h.attacker].side) && self.side_level_any(self.units[h.attacker].side, Trait::Rust) >= 2 {
            raw = raw * 3 / 2;
        }
        // a midge cloud stings past any armor and anything it is made of
        let mut d = if self.units[h.attacker].t.has(Trait::Cloud) && !self.units[t].t.armor_type.immune(h.dmg) {
            raw
        } else {
            self.calc_bare(t, raw, h.dmg, h.probivnoy, h.gaps && t == h.target)
        };
        if d > 0 && self.units[t].plates > 0 {
            self.units[t].plates -= 1;
            d = 0;
            self.ev(Event::Absorbed { t });
        }
        // Сцепка (the shell set): a body standing with its own in one cell shares the blow with them
        if d > 1 && self.has_set(self.units[t].side, Element::Shell) && self.units[t].fp() == 1 {
            let (side, x, y) = (self.units[t].side, self.units[t].x, self.units[t].y);
            let pack: Vec<usize> = self.live.iter().copied()
                .filter(|&k| {
                    k != t
                        && self.units[k].side == side
                        && self.units[k].present()
                        && self.units[k].fp() == 1
                        && (self.units[k].x, self.units[k].y) == (x, y)
                })
                .collect();
            if !pack.is_empty() {
                // the others each take an even share; the one struck, what is left of it
                let share = d / (pack.len() as i32 + 1);
                if share > 0 {
                    for &k in &pack {
                        self.units[k].hp -= share;
                        self.ev(Event::Hit { a: h.attacker, t: k, dmg: share });
                        if self.units[k].hp <= 0 {
                            self.kill(k);
                        }
                    }
                    d -= share * pack.len() as i32;
                }
            }
        }
        if h.dmg == Dmg::Acid {
            self.corrode(t);
            self.short_circuit(t);
        }
        if h.dmg == Dmg::Cold {
            self.douse(t);
        }
        if ignite && !self.units[t].t.armor_type.immune(Dmg::Fire) {
            self.units[t].burn = 3;
            if h.ignite && foe0 && !h.melee && self.units[h.attacker].t.has(Trait::Flare) {
                self.note(a_side, Artifact::Fonar, 1);
            }
        }
        if h.dmg == Dmg::Fire || ignite {
            self.web_fire(t);
        }
        self.units[t].hp -= d;
        self.units[t].last_dmg = Some(h.dmg);
        self.ev(Event::Hit { a: h.attacker, t, dmg: d });
        if let Some(x) = self.dealt.get_mut(h.attacker) {
            *x += d.max(0);
        }
        // Зеркало одиночества, awoken: a blow at a lone one strikes its striker back with half of it
        let back = d / 2;
        if back > 0 && foe0 && h.melee && self.units[t].t.has(Trait::Awake { a: Artifact::Zerkalo }) && self.allies_adjacent(t) == 0 && self.units[h.attacker].present() {
            let a = h.attacker;
            self.units[a].hp -= back;
            self.ev(Event::Hit { a: t, t: a, dmg: back });
            if self.units[a].hp <= 0 {
                self.kill(a);
            }
        }
        // the field's reactions (CONCEPT.md, «Поле живёт»): fire on oil — a blaze; on slime — it dries to a crust; on
        // honey — caramel that holds fast. Lightning into slime runs through all of it. Acid into oil — a foam that eats
        // the armor of all who stand in it; into slime — a poisonous reek over it
        if h.dmg == Dmg::Fire || ignite {
            if self.on_ground(t, OIL) {
                self.ignite(t);
            }
            let wet: Vec<usize> = self.cells_of(t).filter(|&c| self.ground[c] == GOO).collect();
            for c in wet {
                self.ground[c] = CRUST;
            }
            if self.cells_of(t).any(|c| self.honey[c] != -1) && !self.units[t].t.has(Trait::Unstoppable) {
                self.units[t].glued_until = self.units[t].glued_until.max(self.round + 1);
            }
        }
        if h.dmg == Dmg::Shock && d > 0 {
            self.surge(t, raw, h.attacker);
        }
        if h.dmg == Dmg::Acid {
            if self.on_ground(t, OIL) {
                for v in self.spread(t, OIL, 2) {
                    self.corrode(v);
                }
            }
            // the reek over slime chokes the striker's enemies: the slime is the swarm's dead, its bodies live in it
            // (the Devourer's acid jaws poisoned his own swarm standing round the bitten one — a fifth of its dead)
            if self.on_ground(t, GOO) {
                let by = self.units[h.attacker].side;
                for v in self.spread(t, GOO, 2) {
                    if self.units[v].side != by && !self.units[v].t.has(Trait::PoisonImmune) {
                        self.units[v].poison += self.rng.die(4) as i32;
                    }
                }
            }
        }
        let foe_hit = d > 0 && self.units[t].side != self.units[h.attacker].side;
        // Вытягивание жизни: the wight mends a quarter of what its blow took
        if foe_hit && self.units[h.attacker].t.has(Trait::Drain) && self.mendable(h.attacker) {
            let a = h.attacker;
            let amount = (d / 4).min(self.units[a].t.hp - self.units[a].hp);
            if amount > 0 && self.units[a].hp > 0 {
                self.units[a].hp += amount;
                self.ev(Event::Heal { u: a, t: a, amount });
            }
        }
        // Подрезать жилы: the bitten one cannot walk next round
        if foe_hit && self.units[h.attacker].t.has(Trait::Hamstring) && !self.units[t].t.has(Trait::Unstoppable) && !self.units[t].t.has(Trait::Flyer) {
            self.units[t].glued_until = self.units[t].glued_until.max(self.round + 1);
        }
        // Выклевать глаза: one time in three the pecked one sees nothing next round
        if foe_hit && self.units[h.attacker].t.has(Trait::Peck) && self.rng.die(3) == 1 {
            self.units[t].blind_until = self.units[t].blind_until.max(self.round + 1);
        }
        // Паралич: the ghoul's bite numbs a small one, one time in two
        if d > 0 && self.units[h.attacker].t.has(Trait::Paralyze) && self.units[t].t.size <= 2 && self.rng.die(2) == 1 {
            stun = true;
        }
        if stun && d > 0 && self.units[t].hp > 0 && !self.units[t].t.has(Trait::Unstoppable) {
            self.units[t].stunned = true;
            self.ev(Event::Stun { t });
        }
        let a = h.attacker;
        // Мор: the venom set's poison eats into machines too, and through armor that held the blow
        let rot = self.has_set(self.units[a].side, Element::Venom);
        if (d > 0 || rot) && h.venom > 0 && (!self.units[t].t.has(Trait::PoisonImmune) || rot) {
            self.units[t].poison += self.rng.die(h.venom) as i32;
        }
        // Плющит броню (наковальня, рвущие челюсти)
        if d > 0 && self.units[a].t.has(Trait::Crush) {
            let before = self.units[t].armor;
            self.corrode(t);
            if self.units[t].armor < before && self.units[t].side != self.units[a].side {
                self.note(self.units[a].side, Artifact::Nakovalnya, (before - self.units[t].armor) as u32);
            }
        }
        // Пиявки: a bite that got through feeds the Devourer a point; at the second level (Присоска) the bitten one is
        // held fast next round; at the third (Досуха) one bitten down to a quarter of its health is drained dead
        let leech = self.units[a].t.level(Trait::Leech);
        if d > 0 && leech > 0 && self.units[t].side != self.units[a].side {
            let side = self.units[a].side;
            if let Some(dv) = self.live.iter().copied().find(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader)) {
                let amount = 1.min(self.units[dv].t.hp - self.units[dv].hp);
                if amount > 0 {
                    self.units[dv].hp += amount;
                    self.ev(Event::Heal { u: a, t: dv, amount });
                } else if self.units[a].t.has(Trait::Gluttony) {
                    // Ненасытность (the leeches' graft): past his full health what they bring goes toward a meal
                    self.units[dv].gorged += 1;
                    if self.units[dv].gorged >= GORGE {
                        self.units[dv].gorged = 0;
                        self.eat(dv);
                    }
                }
            }
            if leech >= 2 && !self.units[t].t.has(Trait::Unstoppable) {
                self.units[t].glued_until = self.units[t].glued_until.max(self.round + 1);
            }
            let tt = &self.units[t];
            if leech >= 3 && tt.hp > 0 && tt.hp * 4 <= tt.t.hp && !tt.t.has(Trait::Boss) && !tt.t.has(Trait::Leader) {
                self.units[t].hp = 0;
            }
        }
        // Медовые жвалы (the honey's third level): its bite smears honey on the enemy — it sticks, it strikes weaker
        if d > 0 && self.units[a].t.level(Trait::Honey) >= 3 && self.units[t].side != self.units[a].side {
            let side = self.units[a].side as i8;
            let cells: Vec<usize> = self.cells_of(t).collect();
            for c in cells {
                self.honey[c] = side;
            }
        }
        // Тупые клинки (the rust's third level): an infected enemy's blade dulls with every blow it strikes, to −3
        if let Some(by) = self.units[a].infected {
            if self.units[a].dulled < 3 && self.side_level_any(by, Trait::Rust) >= 3 {
                self.units[a].dulled += 1;
                self.units[a].t.bonus -= 1;
            }
        }
        // Бугристые надкрылья: a blow the shell stopped whole glances off into another enemy beside it
        if h.melee && d == 0 && raw > 0 && self.units[t].t.has(Trait::Ricochet) {
            let side = self.units[a].side;
            if let Some(w) = self.live.iter().copied().find(|&w| w != a && self.units[w].side == side && self.units[w].present() && self.dist(w, t) <= 1)
            {
                let dd = self.calc(w, raw, h.dmg, false);
                self.units[w].hp -= dd;
                self.ev(Event::Hit { a: t, t: w, dmg: dd });
                if self.units[w].hp <= 0 {
                    self.kill(w);
                }
            }
        }
        if h.melee && self.units[a].present() && !self.units[a].t.has(Trait::Unstoppable) {
            // Пси-отпор: whoever strikes the Mind close loses its thought
            if self.units[t].t.has(Trait::MindWard) {
                self.units[a].stunned = true;
                self.ev(Event::Stun { t: a });
            }
        }
        // Пси-щит: one time in three who strikes it close loses its next blow; at the second level (Зеркало) it takes its
        // own blow back; at the third (Дальний щит) a shot at it does the same to the shooter
        let lv = self.units[t].t.level(Trait::PsiWard);
        let foe = self.units[a].side != self.units[t].side;
        if lv > 0 && foe && (h.melee || lv >= 3) && self.units[a].present() && !self.units[a].t.has(Trait::Unstoppable) && !self.units[a].stunned && self.rng.die(3) == 1 {
            self.units[a].stunned = true;
            self.ev(Event::Stun { t: a });
            if lv >= 2 {
                let back = self.calc(a, raw, h.dmg, false);
                self.units[a].hp -= back;
                self.ev(Event::Hit { a: t, t: a, dmg: back });
                if self.units[a].hp <= 0 {
                    self.kill(a);
                }
            }
        }
        // Помутнение: a blow that got through muddles, one time in three; at the second level (Паника) the muddled one
        // also checks its nerve
        let lv = self.units[a].t.level(Trait::Muddle);
        if d > 0 && lv > 0 && self.units[t].hp > 0 && self.units[t].side != self.units[a].side && self.clear_headed(t) && self.rng.die(3) == 1 && !self.steady(t) {
            self.befuddle(t);
            if lv >= 2 {
                self.fear_check(t, 8);
            }
        }
        // Кислотная кровь: whoever strikes it close is splashed
        if h.melee && self.units[t].t.has(Trait::AcidBlood) && self.units[a].present() {
            let raw = self.rng.damage(4, 0);
            let dd = self.calc(a, raw, Dmg::Acid, false);
            self.corrode(a);
            self.units[a].hp -= dd;
            self.ev(Event::Hit { a: t, t: a, dmg: dd });
            if self.units[a].hp <= 0 {
                self.kill(a);
            }
        }
        // Раскалённая броня: the first to strike it close in a round catches fire — one a round (every striker set
        // alight was worth +55 % on a Guard, +90 % on the Colossus: the beasts run, the dead burn double)
        let round = self.round;
        if h.melee && self.units[t].t.has(Trait::HotArmor) && self.units[t].hot_at != round && self.units[t].doused_until < round && self.units[a].present() && !self.units[a].t.armor_type.immune(Dmg::Fire) {
            self.units[t].hot_at = round;
            self.units[a].burn = self.units[a].burn.max(3);
        }
        // Пал: the fire set's fire leaves burning oil where it lands
        if (h.dmg == Dmg::Fire || ignite) && self.has_set(self.units[a].side, Element::Fire) {
            self.blaze(t);
        }
        // a parasite takes in a machine too: it nests in the works
        if d > 0 && h.infect && self.units[t].infected.is_none() && !self.is_wall(t) {
            self.infect(t, self.units[a].side);
        }
        // a puppeteer's blow hooks it: falling, it rises for the puppeteers
        if d > 0 && self.units[a].t.has(Trait::Puppeteer) {
            self.units[t].hooked = Some(self.units[a].side);
        }
        if h.melee && self.units[a].present() {
            if let Some(die) = self.units[t].t.traits.iter().find_map(|x| if let Trait::Thorns { die } = x { Some(*die) } else { None }) {
                let raw = self.rng.damage(die, 0);
                let back = self.calc(a, raw, Dmg::Pierce, false);
                self.units[a].hp -= back;
                self.ev(Event::Hit { a: t, t: a, dmg: back });
                if self.units[a].hp <= 0 {
                    self.kill(a);
                }
            }
        }
        let crushing = d * 2 > self.units[t].t.hp;
        // Живучие: the first blow that should kill it leaves it on 1
        if self.units[t].hp <= 0 && self.units[t].t.has(Trait::Stubborn) && !self.units[t].defied {
            self.units[t].defied = true;
            self.units[t].hp = 1;
            self.ev(Event::Defy { t });
        }
        // Кокон: the Plague pupates instead of dying — half her health back, two rounds still
        if self.units[t].hp <= 0 && self.units[t].t.has(Trait::Cocoon) && !self.units[t].defied {
            self.units[t].defied = true;
            self.units[t].hp = self.units[t].t.hp / 2;
            self.units[t].stunned = true;
            self.units[t].stuck_until = self.round + 2;
            self.ev(Event::Cocoon { t });
            // Перерождение: three larvae out of the cocoon
            if self.units[t].t.has(Trait::Rebirth) {
                let (side, x, y) = (self.units[t].side, self.units[t].x, self.units[t].y);
                for _ in 0..3 {
                    if self.room(side) {
                        let larva = self.larva(side);
                        self.spawn(side, larva, x, y);
                    }
                }
            }
        }
        // Второе сердце: the Colossus's second heart beats — half his health, and his quake at once
        if self.units[t].hp <= 0 && self.units[t].t.has(Trait::SecondHeart) && !self.units[t].hearted {
            self.units[t].hearted = true;
            self.units[t].hp = self.units[t].t.hp / 2;
            self.units[t].heart_quake = true;
            self.ev(Event::Defy { t });
        }
        // Песочные часы: its time turns back to the round's start
        if self.units[t].hp <= 0 && self.units[t].t.has(Trait::Hourglass) && !self.units[t].rewound && self.units[t].hp_round > 0 {
            self.units[t].rewound = true;
            self.units[t].hp = self.units[t].hp_round;
            self.ev(Event::Rewind { t });
            self.note(t_side, Artifact::Chasy, 1);
            // awoken: time stands still for the one who struck
            let a = h.attacker;
            if self.units[t].t.has(Trait::Awake { a: Artifact::Chasy }) && foe0 && self.units[a].present() && !self.units[a].t.has(Trait::Unstoppable) {
                self.units[a].stunned = true;
                self.ev(Event::Stun { t: a });
            }
        }
        // Предсмертный крик: whoever kills it takes its cry into its mind, a point through any armor; at the second
        // level (Оглушающий крик) it is stunned too; at the third (Крик в толпу) every enemy beside it takes the cry
        let cry = self.units[t].t.level(Trait::DeathCry);
        if self.units[t].hp <= 0 && cry > 0 && self.units[a].present() && self.units[a].side != self.units[t].side {
            let mut heard = vec![a];
            if cry >= 3 {
                heard.extend(self.enemies_of(t).filter(|&v| v != a && self.dist(v, t) <= 1));
            }
            for v in heard {
                self.units[v].hp -= 1;
                self.ev(Event::Hit { a: t, t: v, dmg: 1 });
                if self.units[v].hp <= 0 {
                    self.kill(v);
                } else if v == a && cry >= 2 && !self.units[v].t.has(Trait::Unstoppable) {
                    self.units[v].stunned = true;
                    self.ev(Event::Stun { t: v });
                }
            }
        }
        // Чумная кровь: whoever kills a body of the Plague's close is infected
        if self.units[t].hp <= 0 && h.melee && self.units[a].present() && self.units[a].infected.is_none() {
            let side = self.units[t].side;
            if self.live.iter().map(|&k| &self.units[k]).any(|u| u.side == side && u.present() && u.t.has(Trait::PlagueBlood)) && self.infect(a, side) {
                self.ev(Event::Cast { u: t, kind: Cast::Contagion, t: a });
            }
        }
        // Сброс плит: with every quarter of the Colossus's health lost a plate falls on those beside him
        while self.units[t].t.has(Trait::ShedPlates)
            && self.units[t].shed < 3
            && self.units[t].hp > 0
            && self.units[t].hp * 4 < self.units[t].t.hp * (3 - self.units[t].shed as i32)
        {
            self.units[t].shed += 1;
            self.ev(Event::Cast { u: t, kind: Cast::Quake, t });
            let under: Vec<usize> = self.enemies_of(t).filter(|&v| self.dist(t, v) <= 1 && !self.units[v].t.has(Trait::Flyer)).collect();
            for v in under {
                let raw = self.rng.damage(8, 0);
                let dd = self.calc(v, raw, Dmg::Blunt, false);
                self.units[v].hp -= dd;
                self.ev(Event::Hit { a: t, t: v, dmg: dd });
                if self.units[v].hp <= 0 {
                    self.kill(v);
                } else if self.units[v].t.size <= 2 {
                    self.units[v].stunned = true;
                }
            }
        }
        if self.units[t].hp * 2 < self.units[t].t.hp {
            self.take_apart(t);
        }
        // Кран: a golem falling beside a Mechanic with a crane is caught and set on its feet
        if self.units[t].hp <= 0 && self.hoisted(t) {
            return;
        }
        if self.units[t].hp <= 0 {
            // killed by its first wound: at the mutation's second level (Почка из смерти) it still lets a small bud
            // away, with a quarter of the health
            if self.units[t].t.level(Trait::Buds) >= 2 && !self.units[t].budded {
                self.bud(t, self.units[t].t.hp / 4);
            }
            let (tx, ty, prey) = (self.units[t].x, self.units[t].y, self.units[t].t.is_army() && self.units[t].side != self.units[a].side);
            self.units[t].slain_by = Some(a);
            self.kill(t);
            self.on_kill(a);
            self.shackle(t, a);
            // Яйца в добыче (the viviparous third level): what it kills lets out a larva of its side
            if prey && self.units[a].t.level(Trait::Viviparous) >= 3 && self.room(self.units[a].side) {
                let side = self.units[a].side;
                let larva = self.larva(side);
                self.spawn(side, larva, tx, ty);
            }
        } else {
            let side = self.units[t].side;
            let pushable = self.units[t].t.size <= self.units[a].t.size
                && !self.units[t].t.has(Trait::Unstoppable)
                && !self.has_set(side, Element::Iron)
                && !self.has_set(side, Element::Shell);
            if (crushing || h.knock) && pushable {
                self.knockback(t, h.from.unwrap_or(a));
            }
            let u = &self.units[t];
            if u.t.has(Trait::CurlUp) && !u.curled && u.hp * 2 < u.t.hp {
                self.units[t].curled = true;
                self.units[t].armor += 3;
            }
            if d > 0 {
                self.wounded(t);
            }
        }
        if crushing {
            let side = self.units[t].side;
            let neighbours: Vec<usize> = self.live.iter().copied()
                .filter(|&k| k != t && self.units[k].side == side && self.units[k].present() && self.dist(k, t) <= 1)
                .collect();
            for k in neighbours {
                self.fear_check(k, 7);
            }
        }
    }

    /// What a wound does to a body that lives through it: a budding one splits.
    fn wounded(&mut self, t: usize) {
        let u = &self.units[t];
        if !u.present() {
            return;
        }
        if u.t.has(Trait::Buds) && !u.budded && u.hp >= 2 {
            let half = self.units[t].hp / 2;
            if self.bud(t, half) {
                self.units[t].hp -= half;
            }
        }
    }

    /// Почкование: a bud with `hp` steps out beside the body; neither buds again. False if there is no room.
    fn bud(&mut self, t: usize, hp: i32) -> bool {
        self.units[t].budded = true;
        if hp < 1 {
            return false;
        }
        let mut bud = self.units[t].t.clone();
        bud.traits.retain(|x| *x != Trait::Buds);
        let (side, x, y) = (self.units[t].side, self.units[t].x, self.units[t].y);
        match self.spawn(side, bud, x, y) {
            Some(b) => {
                self.units[b].hp = hp;
                self.units[b].budded = true;
                self.units[b].bud = 1;
                true
            }
            None => false,
        }
    }

    /// Acid eats at the armor: a point a round at most, however many hit — a crowd of barrels wears a golem down,
    /// it does not strip it bare at once.
    fn corrode(&mut self, t: usize) {
        if self.units[t].corroded != self.round {
            self.units[t].corroded = self.round;
            let strip = self.units[t].t.armor_type.acid_strip();
            self.units[t].armor = (self.units[t].armor - strip).max(0);
        }
    }

    /// Замыкание: acid on the windings silences the unit for 2 rounds.
    fn short_circuit(&mut self, t: usize) {
        if self.units[t].t.has(Trait::Zamykanie) {
            self.units[t].silenced_until = self.round + 2;
        }
    }

    /// Гаснет: cold puts a Forge's firebox out for `DOUSE` rounds.
    fn douse(&mut self, t: usize) {
        if self.units[t].t.has(Trait::Gasnet) && self.units[t].present() {
            if self.units[t].doused_until < self.round {
                self.ev(Event::Cast { u: t, kind: Cast::Douse, t });
            }
            self.units[t].doused_until = self.round + DOUSE;
        }
    }

    /// Дымовая труба: a shot of `i` at `j` with an enemy smokestack beside either of them (or `j` it) is lost one time
    /// in two; its own side sees through its smoke.
    fn smoke_miss(&mut self, i: usize, j: usize) -> bool {
        let side = self.units[i].side;
        let stack = self.live.iter().copied().find(|&k| {
            self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Smokestack) && (self.dist(k, i) <= 1 || self.dist(k, j) <= 1)
        });
        let Some(k) = stack else { return false };
        if self.rng.die(2) != 1 {
            return false;
        }
        self.ev(Event::Cast { u: k, kind: Cast::Smoke, t: j });
        true
    }

    /// Огненная стена: `cells` of burning oil across the way from `i` to `j`, under `j`'s feet — never under `i`'s own.
    fn fire_wall(&mut self, i: usize, j: usize, cells: u32) {
        let (ui, uj) = (&self.units[i], &self.units[j]);
        let dx = (2 * uj.x + uj.fp()) - (2 * ui.x + ui.fp());
        let dy = (2 * uj.y + uj.fp()) - (2 * ui.y + ui.fp());
        let (jx, jy, jf, side) = (uj.x, uj.y, uj.fp(), ui.side);
        let half = cells as i32 / 2;
        let line: Vec<(i32, i32)> = if dx.abs() >= dy.abs() {
            let x = if dx > 0 { jx } else { jx + jf - 1 };
            (-half..=half).map(|k| (x, jy + jf / 2 + k)).collect()
        } else {
            let y = if dy > 0 { jy } else { jy + jf - 1 };
            (-half..=half).map(|k| (jx + jf / 2 + k, y)).collect()
        };
        let own: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].side == side && self.units[k].present()).flat_map(|k| self.cells_of(k)).collect();
        for (x, y) in line {
            if !(0..W).contains(&x) || !(0..H).contains(&y) {
                continue;
            }
            let c = Grid::idx(x, y);
            if self.ground[c] != CRUST && !own.contains(&c) {
                self.ground[c] = OIL;
                self.flames[c] = self.flames[c].max(OIL_BURNS);
            }
        }
    }

    /// Калёное ядро: past `j` the ball rolls on 2 cells straight away from `i` (a wall stops it); the cells burn — not
    /// under its own — and the enemies in them are struck half of `raw` and set alight.
    fn hot_roll(&mut self, i: usize, j: usize, raw: i32, hits: &mut Vec<Hit>) {
        let (ui, uj) = (&self.units[i], &self.units[j]);
        let dx = (2 * uj.x + uj.fp()) - (2 * ui.x + ui.fp());
        let dy = (2 * uj.y + uj.fp()) - (2 * ui.y + ui.fp());
        // straight on: along the line of the shot, a slant only when it is nearly as steep as it is long
        let sx = if dy.abs() < 2 * dx.abs() { dx.signum() } else { 0 };
        let sy = if dx.abs() < 2 * dy.abs() { dy.signum() } else { 0 };
        if sx == 0 && sy == 0 {
            return;
        }
        let (jx, jy, jf, side) = (uj.x, uj.y, uj.fp(), ui.side);
        // from the far edge of the one it hit
        let ex = if sx > 0 { jx + jf - 1 } else if sx < 0 { jx } else { jx + jf / 2 };
        let ey = if sy > 0 { jy + jf - 1 } else if sy < 0 { jy } else { jy + jf / 2 };
        self.ev(Event::Cast { u: i, kind: Cast::Hotshot, t: j });
        let mut struck = vec![j];
        for k in 1..=2 {
            let (x, y) = (ex + sx * k, ey + sy * k);
            if !(0..W).contains(&x) || !(0..H).contains(&y) {
                break;
            }
            let c = Grid::idx(x, y);
            let on = |b: &Battle, v: usize| b.units[v].present() && b.cells_of(v).any(|cv| cv == c);
            if self.live.iter().any(|&w| self.is_wall(w) && on(self, w)) {
                break;
            }
            let here: Vec<usize> = self.live.iter().copied().filter(|&v| on(self, v)).collect();
            if self.ground[c] != CRUST && !here.iter().any(|&v| self.units[v].side == side) {
                self.ground[c] = OIL;
                self.flames[c] = self.flames[c].max(OIL_BURNS);
            }
            for v in here {
                if self.units[v].side != side && !struck.contains(&v) && !self.units[v].t.has(Trait::Flyer) {
                    struck.push(v);
                    hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg: Dmg::Blunt, ignite: true, ..Default::default() });
                }
            }
        }
    }

    /// Сварка: the most damaged golem beside `i` welded up by `amount`; the sparks burn the enemies beside it, 1–4
    /// fire. Whether there was one to weld.
    fn weld(&mut self, i: usize, amount: i32, hits: &mut Vec<Hit>) -> bool {
        let side = self.units[i].side;
        let best = self.live.iter().copied()
            .filter(|&k| k != i && self.units[k].side == side && self.units[k].present() && self.units[k].t.golem)
            .filter(|&k| self.dist(i, k) <= 1 && self.units[k].hp < self.units[k].t.hp && self.mendable(k))
            .max_by_key(|&k| (self.units[k].t.hp - self.units[k].hp, Reverse(k)));
        let Some(k) = best else { return false };
        self.ev(Event::Cast { u: i, kind: Cast::Weld, t: k });
        let heal = amount.min(self.units[k].t.hp - self.units[k].hp);
        self.units[k].hp += heal;
        self.ev(Event::Heal { u: i, t: k, amount: heal });
        let near: Vec<usize> = self.enemies_of(i).filter(|&v| !self.is_wall(v) && self.dist(v, k) <= 1).collect();
        for v in near {
            let raw = self.rng.damage(4, 0);
            hits.push(Hit { attacker: i, target: v, raw, dmg: Dmg::Fire, ..Default::default() });
        }
        true
    }

    /// Кран: `t`, a golem falling beside a Mechanic of its side with a crane (a catch of his left this battle), is
    /// caught and set on its feet with a quarter of its health. Whether it was.
    fn hoisted(&mut self, t: usize) -> bool {
        let u = &self.units[t];
        if !u.alive || !u.on_field || !u.t.golem || u.t.has(Trait::Building) || self.is_wall(t) {
            return false;
        }
        let side = u.side;
        let catches = |b: &Battle, k: usize| b.units[k].t.abilities.iter().find_map(|a| if let Ability::Hoist { n } = *a { Some(n) } else { None });
        let crane = self.live.iter().copied().find(|&k| {
            k != t
                && self.units[k].side == side
                && self.units[k].present()
                && catches(self, k).is_some_and(|n| u32::from(self.units[k].hoists) < n)
                && self.dist(k, t) <= 1
        });
        let Some(k) = crane else { return false };
        self.units[k].hoists += 1;
        self.units[t].hp = (self.units[t].t.hp / 4).max(1);
        self.units[t].burn = 0;
        self.ev(Event::Cast { u: k, kind: Cast::Hoist, t });
        true
    }

    /// Бомба с фитилём: the bombs' fuses hiss; those burnt down burst — fire on whoever of the enemy stands on the cell
    /// and beside it, set alight, and the cell burns.
    fn bombs_round(&mut self) {
        if self.bombs.is_empty() {
            return;
        }
        let round = self.round;
        let (ripe, lying): (Vec<Bomb>, Vec<Bomb>) = std::mem::take(&mut self.bombs).into_iter().partition(|b| b.at <= round);
        for b in &lying {
            self.ev(Event::Bomb { x: b.x, y: b.y, left: b.at - round });
        }
        self.bombs = lying;
        for b in ripe {
            self.ev(Event::Bomb { x: b.x, y: b.y, left: 0 });
            let victims: Vec<usize> = self
                .live
                .iter()
                .copied()
                .filter(|&v| self.units[v].side != b.side && self.units[v].present() && !self.is_wall(v))
                .filter(|&v| rect_dist(b.x, b.y, 1, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                .collect();
            for v in victims {
                let raw = self.rng.damage(b.die, b.bonus);
                self.apply(Hit { attacker: b.by, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
            }
            let c = Grid::idx(b.x, b.y);
            if self.ground[c] != CRUST {
                self.ground[c] = OIL;
                self.flames[c] = self.flames[c].max(OIL_BURNS);
            }
        }
    }

    /// Огненное ядро: its blows set alight (not while doused).
    fn fire_core(&self, i: usize) -> bool {
        self.units[i].t.has(Trait::FireCore) && self.units[i].doused_until < self.round
    }

    /// Грозовое ядро: the one it strikes, in metal or a machine, stunned one time in three.
    fn volt_stun(&mut self, i: usize, v: usize) -> bool {
        self.units[i].t.has(Trait::VoltCore) && (self.units[v].t.armor_type.metal() || machine(&self.units[v].t)) && self.rng.die(3) == 1
    }

    /// Грозовое ядро: the blow's lightning leaps from `v` to two enemies beside it, half.
    fn volt_leap(&mut self, i: usize, v: usize, raw: i32, hits: &mut Vec<Hit>) {
        if !self.units[i].t.has(Trait::VoltCore) {
            return;
        }
        for w in self.beside(i, v, 2) {
            if self.is_wall(w) {
                continue;
            }
            self.ev(Event::Arc { a: v, b: w });
            hits.push(Hit { attacker: i, target: w, raw: (raw + 1) / 2, dmg: Dmg::Shock, ..Default::default() });
        }
    }

    /// Скачущее ядро: from `j` the ball bounces on to the nearest enemy within 2 cells not struck yet, `BOUNCES` times;
    /// each takes half, blunt, and catches fire.
    fn bounce(&mut self, i: usize, j: usize, raw: i32, hits: &mut Vec<Hit>) {
        let mut struck = vec![j];
        let mut from = j;
        for _ in 0..BOUNCES {
            let next = self.enemies_of(i).filter(|&v| !struck.contains(&v) && !self.is_wall(v) && self.dist(from, v) <= 2).min_by_key(|&v| (self.dist(from, v), v));
            let Some(v) = next else { break };
            self.ev(Event::Cast { u: from, kind: Cast::Bounce, t: v });
            hits.push(Hit { attacker: i, target: v, raw: (raw + 1) / 2, dmg: Dmg::Blunt, ignite: true, ..Default::default() });
            struck.push(v);
            from = v;
        }
    }

    /// Щит-купол: `i`'s shot at `j` breaks on a dome of `j`'s side within a cell of `j` — unless `i` shoots from under it.
    fn dome_block(&mut self, i: usize, j: usize) -> bool {
        let side = self.units[i].side;
        let dome = self.live.iter().copied().find(|&k| {
            let u = &self.units[k];
            u.side != side && u.present() && u.t.has(Trait::Dome) && self.dist(k, j) <= 1 && self.dist(k, i) > 1
        });
        let Some(k) = dome else { return false };
        self.ev(Event::Cast { u: k, kind: Cast::Dome, t: i });
        true
    }

    /// Кочерга: `j` thrown into the nearest burning cell within 2 of it where there is room, and set alight; nothing
    /// burning near, the poker rakes the coals — `j`'s own cells catch.
    fn poke(&mut self, i: usize, j: usize) {
        let u = &self.units[j];
        if u.t.has(Trait::Flyer) || u.t.has(Trait::Building) || self.rooted(j) || self.is_wall(j) {
            return;
        }
        let (side, size, x, y, f) = (u.side, u.t.size, u.x, u.y, u.fp());
        let catches = !u.t.armor_type.immune(Dmg::Fire);
        self.grid.sub(size, x, y);
        let mut best: Option<(i32, i32, i32, i32)> = None;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (nx, ny) = (x + dx, y + dy);
                if (dx, dy) == (0, 0) || nx < 0 || ny < 0 || nx + f > W || ny + f > H || !self.grid.can_place(side, size, nx, ny) {
                    continue;
                }
                let burning = (ny..ny + f).any(|yy| (nx..nx + f).any(|xx| self.flames[Grid::idx(xx, yy)] > 0));
                let key = (dx.abs().max(dy.abs()), dx.abs() + dy.abs(), nx, ny);
                if burning && best.is_none_or(|b| key < b) {
                    best = Some(key);
                }
            }
        }
        self.ev(Event::Cast { u: i, kind: Cast::Poker, t: j });
        if let Some((_, _, nx, ny)) = best {
            self.move_to(j, nx, ny);
            if catches {
                self.units[j].burn = self.units[j].burn.max(2);
            }
            return;
        }
        self.grid.add(side, size, x, y);
        let cells: Vec<usize> = self.cells_of(j).collect();
        for c in cells {
            if self.ground[c] != CRUST {
                self.flames[c] = self.flames[c].max(OIL_BURNS);
            }
        }
    }

    /// Сопла: at its goal 3 cells off or more, a dash straight at it up to `DASH` cells (to beside it at most, while
    /// there is room); the cells it leaves behind burn, its blows this round set alight, and it stands the next round.
    /// False if there is no such enemy or no room to go.
    fn dash(&mut self, i: usize) -> bool {
        if self.rooted(i) {
            return false;
        }
        let Some((j, d)) = self.goal(i) else { return false };
        if d < 3 {
            return false;
        }
        let (ui, uj) = (&self.units[i], &self.units[j]);
        let dx = (2 * uj.x + uj.fp()) - (2 * ui.x + ui.fp());
        let dy = (2 * uj.y + uj.fp()) - (2 * ui.y + ui.fp());
        let (sx, sy) = if dx.abs() >= dy.abs() { (dx.signum(), 0) } else { (0, dy.signum()) };
        let (side, size, f, x0, y0) = (ui.side, ui.t.size, ui.fp(), ui.x, ui.y);
        let (jx, jy, jf) = (uj.x, uj.y, uj.fp());
        self.grid.sub(size, x0, y0);
        let (mut x, mut y) = (x0, y0);
        for _ in 0..DASH {
            let (nx, ny) = (x + sx, y + sy);
            if nx < 0 || ny < 0 || nx + f > W || ny + f > H || !self.grid.can_place(side, size, nx, ny) {
                break;
            }
            (x, y) = (nx, ny);
            if rect_dist(x, y, f, jx, jy, jf) <= 1 {
                break;
            }
        }
        if (x, y) == (x0, y0) {
            self.grid.add(side, size, x0, y0);
            return false;
        }
        self.ev(Event::Cast { u: i, kind: Cast::Nozzles, t: j });
        self.move_to(i, x, y);
        // the cells it left behind burn
        let now: Vec<usize> = self.cells_of(i).collect();
        for yy in y0.min(y)..y0.max(y) + f {
            for xx in x0.min(x)..x0.max(x) + f {
                let c = Grid::idx(xx, yy);
                if !now.contains(&c) && self.ground[c] != CRUST {
                    self.flames[c] = self.flames[c].max(OIL_BURNS);
                }
            }
        }
        let round = self.round;
        let u = &mut self.units[i];
        u.once |= ONCE_NOZZLES;
        u.blazing = round;
        u.stuck_until = u.stuck_until.max(round + 1);
        true
    }

    /// Колёса-жернова: a step of its roll — straight on its way (set at its goal when it has none; not begun while
    /// the goal is in reach), over small enemies there (`crush_cell`). The edge, a wall, its own or a big enemy stops
    /// it, and the way is set again; a way just set and blocked at once is walked round as anything walks. False if it
    /// does not roll this step (it steps as anything does).
    fn roll_on(&mut self, i: usize) -> bool {
        let fresh = self.units[i].roll == (0, 0);
        if fresh {
            let Some((tj, d)) = self.goal(i) else { return false };
            if d <= self.units[i].t.range.max(1) as i32 {
                return true;
            }
            let (ui, uj) = (&self.units[i], &self.units[tj]);
            let dx = (2 * uj.x + uj.fp()) - (2 * ui.x + ui.fp());
            let dy = (2 * uj.y + uj.fp()) - (2 * ui.y + ui.fp());
            self.units[i].roll = if dx.abs() >= dy.abs() { (dx.signum(), 0) } else { (0, dy.signum()) };
        }
        let (side, size, x, y, f) = (self.units[i].side, self.units[i].t.size, self.units[i].x, self.units[i].y, self.units[i].fp());
        let (sx, sy) = self.units[i].roll;
        let (nx, ny) = (x + sx, y + sy);
        if nx < 0 || ny < 0 || nx + f > W || ny + f > H {
            self.units[i].roll = (0, 0);
            return !fresh;
        }
        self.grid.sub(size, x, y);
        if self.grid.can_place(side, size, nx, ny) {
            self.move_to(i, nx, ny);
            return true;
        }
        if self.crush_cell(i, nx, ny) {
            return true;
        }
        self.grid.add(side, size, x, y);
        self.units[i].roll = (0, 0);
        !fresh
    }

    /// Огненный смерч: once a battle, with `STORM_FIRES` fires or more within `STORM_REACH` cells of one with the fan — burning
    /// cells and burning bodies, its own too — the fires merge into a firestorm where they are (the cells go out, the
    /// bodies burn on); each goes 2 cells a round at the nearest enemy and burns every enemy beside it — 1–6 +2 fire, set
    /// alight — and the cell under it, for `STORM_ROUNDS` rounds.
    fn storms_round(&mut self) {
        let round = self.round;
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if !u.present() || !u.t.has(Trait::Firestorm) || u.once & ONCE_STORM != 0 || u.doused_until >= round {
                continue;
            }
            let (x, y, f, side) = (u.x, u.y, u.fp(), u.side);
            let fires: Vec<usize> = (0..self.flames.len()).filter(|&c| self.flames[c] > 0 && rect_dist(x, y, f, c as i32 % W, c as i32 / W, 1) <= STORM_REACH).collect();
            let bodies: Vec<(i32, i32)> = self
                .live
                .iter()
                .copied()
                .filter(|&k| self.units[k].present() && self.units[k].burn > 0 && rect_dist(x, y, f, self.units[k].x, self.units[k].y, self.units[k].fp()) <= STORM_REACH)
                .map(|k| (self.units[k].x + self.units[k].fp() / 2, self.units[k].y + self.units[k].fp() / 2))
                .collect();
            if fires.len() + bodies.len() < STORM_FIRES {
                continue;
            }
            let at: Vec<(i32, i32)> = fires.iter().map(|&c| (c as i32 % W, c as i32 / W)).chain(bodies).collect();
            let n = at.len() as i32;
            let cx = at.iter().map(|p| p.0).sum::<i32>() / n;
            let cy = at.iter().map(|p| p.1).sum::<i32>() / n;
            for &c in &fires {
                self.flames[c] = 0;
                if self.ground[c] == OIL {
                    self.ground[c] = 0;
                }
            }
            self.units[i].once |= ONCE_STORM;
            self.ev(Event::Cast { u: i, kind: Cast::Storm, t: i });
            self.storms.push(Storm { x: cx, y: cy, left: STORM_ROUNDS, by: i, side });
        }
        if self.storms.is_empty() {
            return;
        }
        let mut storms = std::mem::take(&mut self.storms);
        for s in &mut storms {
            for _ in 0..2 {
                let near = self
                    .live
                    .iter()
                    .copied()
                    .filter(|&v| self.units[v].side != s.side && self.units[v].present() && !self.is_wall(v))
                    .map(|v| (rect_dist(s.x, s.y, 1, self.units[v].x, self.units[v].y, self.units[v].fp()), v))
                    .min();
                let Some((d, v)) = near else { break };
                if d == 0 {
                    break;
                }
                let (vx, vy, vf) = (self.units[v].x, self.units[v].y, self.units[v].fp());
                s.x += ((2 * vx + vf) - (2 * s.x + 1)).signum();
                s.y += ((2 * vy + vf) - (2 * s.y + 1)).signum();
            }
            s.left -= 1;
            self.ev(Event::Storm { x: s.x, y: s.y, left: s.left });
            let victims: Vec<usize> = self
                .live
                .iter()
                .copied()
                .filter(|&v| self.units[v].side != s.side && self.units[v].present() && !self.is_wall(v))
                .filter(|&v| rect_dist(s.x, s.y, 1, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                .collect();
            for v in victims {
                let raw = self.rng.damage(6, 2);
                self.apply(Hit { attacker: s.by, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
            }
            let c = Grid::idx(s.x, s.y);
            if self.ground[c] != CRUST {
                self.flames[c] = self.flames[c].max(1);
            }
        }
        storms.retain(|s| s.left > 0);
        self.storms = storms;
    }

    /// Котёл-бомба: `t` of `side` broken — its boiler blows up: every enemy beside it takes 1–8 +2 fire, set alight,
    /// and is thrown a cell back.
    fn core_blast(&mut self, t: usize, side: u8) {
        let (x, y, f) = (self.units[t].x, self.units[t].y, self.units[t].fp());
        self.ev(Event::Cast { u: t, kind: Cast::CoreBlast, t });
        let victims: Vec<usize> = self
            .live
            .iter()
            .copied()
            .filter(|&v| v != t && self.units[v].side != side && self.units[v].present() && !self.is_wall(v))
            .filter(|&v| rect_dist(x, y, f, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
            .collect();
        for v in victims {
            let raw = self.rng.damage(8, 2);
            self.apply(Hit { attacker: t, target: v, raw, dmg: Dmg::Fire, ignite: true, ..Default::default() });
            if self.units[v].present() && !self.rooted(v) && !self.units[v].t.has(Trait::Building) {
                self.knockback(v, t);
            }
        }
    }

    /// Бойницы: a deployed tower — shots at it do half.
    fn loophole(&self, t: usize) -> bool {
        self.units[t].deployed && self.units[t].t.build() == Some(Build::Loopholes)
    }

    /// Отбойник: no room right behind `t` as `a` strikes it — a wall, the field's edge, a body.
    fn pinned(&mut self, t: usize, a: usize) -> bool {
        let (ut, ua) = (&self.units[t], &self.units[a]);
        let sx = ((2 * ut.x + ut.fp()) - (2 * ua.x + ua.fp())).signum();
        let sy = ((2 * ut.y + ut.fp()) - (2 * ua.y + ua.fp())).signum();
        if sx == 0 && sy == 0 {
            return false;
        }
        let (side, size, x, y) = (ut.side, ut.t.size, ut.x, ut.y);
        self.grid.sub(size, x, y);
        let room = self.grid.can_place(side, size, x + sx, y + sy);
        self.grid.add(side, size, x, y);
        !room
    }

    fn knockback(&mut self, t: usize, a: usize) {
        self.bowl(t, a, 0);
    }

    /// Knocked back a cell away from `a`. Кегли: one of its own standing straight behind it is crashed into — both take
    /// 1–3 — and bowled over in turn (up to `BOWL` in a row); then it takes the room there is. On spilt oil it slides a
    /// cell farther and falls.
    fn bowl(&mut self, t: usize, a: usize, depth: u32) {
        let (ut, ua) = (&self.units[t], &self.units[a]);
        let sx = ((2 * ut.x + ut.fp()) - (2 * ua.x + ua.fp())).signum();
        let sy = ((2 * ut.y + ut.fp()) - (2 * ua.y + ua.fp())).signum();
        if sx == 0 && sy == 0 || !ut.present() {
            return;
        }
        let (size, x, y, f) = (ut.t.size, ut.x, ut.y, ut.fp());
        let slick = self.on_ground(t, OIL);
        // Кегли: the one standing straight behind it is bowled over (up to `BOWL` in a row)
        let (bx, by) = (x + sx, y + sy);
        let limit = if self.has_set(1 - self.units[t].side % 2, Element::Impact) { BOWL + 2 } else { BOWL };
        let behind = (depth < limit)
            .then(|| {
                self.live.iter().copied().find(|&v| {
                    let u = &self.units[v];
                    v != t
                        && v != a
                        && u.present()
                        && u.side == self.units[t].side
                        && !u.t.has(Trait::Unstoppable)
                        && !u.t.has(Trait::Anchor)
                        && !u.deployed
                        && !u.t.has(Trait::Wall)
                        && !u.t.has(Trait::Flyer)
                        && !self.has_set(u.side, Element::Iron)
                        && !self.has_set(u.side, Element::Shell)
                        && u.t.size <= size + 1
                        && rect_dist(bx, by, f, u.x, u.y, u.fp()) == 0
                })
            })
            .flatten();
        if let Some(v) = behind {
            self.ev(Event::Bump { a: t, b: v });
            for (k, other) in [(t, v), (v, t)] {
                let raw = self.rng.damage(3, 0);
                let d = self.calc(k, raw, Dmg::Blunt, false);
                self.units[k].hp -= d;
                self.ev(Event::Hit { a: other, t: k, dmg: d });
            }
            for k in [t, v] {
                if self.units[k].alive && self.units[k].hp <= 0 {
                    self.kill(k);
                }
            }
            if self.units[v].present() {
                self.bowl(v, t, depth + 1);
            }
        }
        if self.units[t].present() && self.push(t, sx, sy) && slick && self.units[t].present() {
            // on spilt oil it slides on and falls
            self.push(t, sx, sy);
            if !self.units[t].t.has(Trait::Unstoppable) {
                self.units[t].stunned = true;
                self.ev(Event::Stun { t });
            }
        }
    }

    /// A step `(sx, sy)` for `t` if there is room (straight on, else the nearer of the two sides of it).
    fn push(&mut self, t: usize, sx: i32, sy: i32) -> bool {
        if self.rooted(t) {
            return false; // the anchored, the deployed, the unstoppable: nothing moves them
        }
        let (side, size, x, y) = (self.units[t].side, self.units[t].t.size, self.units[t].x, self.units[t].y);
        self.grid.sub(size, x, y);
        for (cx, cy) in [(x + sx, y + sy), (x + sx, y), (x, y + sy)] {
            if (cx, cy) != (x, y) && self.grid.can_place(side, size, cx, cy) {
                self.move_to(t, cx, cy);
                self.ev(Event::Knockback { t });
                return true;
            }
        }
        self.grid.add(side, size, x, y);
        false
    }

    /// Whether side `side` has the set of element `e`.
    pub fn has_set(&self, side: u8, e: Element) -> bool {
        self.sets[side as usize % 2] & e.bit() != 0
    }

    pub fn on_ground(&self, i: usize, kind: u8) -> bool {
        self.cells_of(i).any(|c| self.ground[c] == kind)
    }

    /// Ростовой щит: `j` stands right behind a tower shield of its own, the shield between it and the shooter `i`.
    fn covered(&self, i: usize, j: usize) -> bool {
        let cx = |k: usize| 2 * self.units[k].x + self.units[k].fp();
        let side = self.units[j].side;
        self.live.iter().copied().any(|k| {
            let u = &self.units[k];
            k != j
                && u.side == side
                && u.present()
                && u.t.has(Trait::TowerShield)
                && self.dist(j, k) <= 1
                && (cx(k) - cx(i)).abs() < (cx(j) - cx(i)).abs()
        })
    }

    /// Ночь: what a shooter sees from afar — a body that burns, one that glows, one standing in burning oil.
    fn lit(&self, j: usize) -> bool {
        let u = &self.units[j];
        u.burn > 0 || u.t.has(Trait::Glow) || self.cells_of(j).any(|c| self.flames[c] > 0)
    }

    /// Пал: burning oil poured under `t` (not on a crust).
    fn blaze(&mut self, t: usize) {
        let cells: Vec<usize> = self.cells_of(t).filter(|&c| self.ground[c] != CRUST).collect();
        for c in cells {
            self.ground[c] = OIL;
            self.flames[c] = self.flames[c].max(OIL_BURNS);
        }
    }

    /// The oil under `t` catches fire.
    fn ignite(&mut self, t: usize) {
        let cells: Vec<usize> = self.cells_of(t).filter(|&c| self.ground[c] == OIL && self.flames[c] == 0).collect();
        for c in cells {
            self.flames[c] = OIL_BURNS;
        }
    }

    /// A jolt of `raw` into `t` standing in slime runs through the slime round it (`SURGE_REACH` cells): everyone else
    /// standing in it — its own and the enemy's, not those in the air — takes half, as lightning.
    fn surge(&mut self, t: usize, raw: i32, a: usize) {
        let start: Vec<usize> = self.cells_of(t).filter(|&c| self.ground[c] == GOO).collect();
        if start.is_empty() {
            return;
        }
        let mut seen = vec![false; self.ground.len()];
        let walled = self.walled();
        let mut queue: VecDeque<(usize, u32)> = VecDeque::new();
        for c in start {
            seen[c] = true;
            queue.push_back((c, 0));
        }
        // Громовая сеть: the volt set's jolts run two cells farther
        let reach = if a < self.units.len() && self.has_set(self.units[a].side, Element::Volt) { SURGE_REACH + 2 } else { SURGE_REACH };
        while let Some((c, depth)) = queue.pop_front() {
            if depth >= reach {
                continue;
            }
            let (cx, cy) = ((c as i32) % W, (c as i32) / W);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= W || ny >= H {
                    continue;
                }
                let k = Grid::idx(nx, ny);
                if self.ground[k] == GOO && !seen[k] && !walled[k] {
                    seen[k] = true;
                    queue.push_back((k, depth + 1));
                }
            }
        }
        // the Inventor grounds his own: while he stands, a jolt through slime spares his side; a lightning rod is spared
        // (reckoned once a side, not once a body in the slime)
        let grounded = [0u8, 1].map(|side| self.has_set(side, Element::Volt) || self.live.iter().any(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Tesla)));
        let victims: Vec<usize> = self.live.iter().copied()
            .filter(|&v| v != t && self.units[v].present() && self.cells_of(v).any(|c| seen[c]))
            .filter(|&v| !self.units[v].t.has(Trait::Flyer) && !self.is_wall(v))
            .filter(|&v| !self.units[v].t.has(Trait::Grounded) && !grounded[self.units[v].side as usize % 2])
            .collect();
        if victims.is_empty() {
            return;
        }
        self.ev(Event::Surge { t });
        let part = (raw + 1) / 2;
        for v in victims {
            let d = self.calc(v, part, Dmg::Shock, false);
            self.units[v].hp -= d;
            self.ev(Event::Hit { a, t: v, dmg: d });
            if self.units[v].hp <= 0 {
                self.kill(v);
            }
        }
    }

    /// The ground at the end of a round: a burning body on oil sets it alight; those standing in the fire catch it;
    /// the fire runs on along the oil, and burnt-out oil is gone.
    fn ground_round(&mut self) {
        for i in 0..self.units.len() {
            if self.units[i].present() && self.units[i].burn > 0 {
                if self.on_ground(i, OIL) {
                    self.ignite(i);
                }
                let wet: Vec<usize> = self.cells_of(i).filter(|&c| self.ground[c] == GOO).collect();
                for c in wet {
                    self.ground[c] = CRUST;
                }
            }
        }
        self.scavenge();
        if !self.flames.iter().any(|&f| f > 0) {
            return;
        }
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.present() && !u.t.has(Trait::Flyer) && !u.t.armor_type.immune(Dmg::Fire) && !self.has_set(u.side, Element::Fire) && self.cells_of(i).any(|c| self.flames[c] > 0) {
                self.units[i].burn = self.units[i].burn.max(2);
            }
        }
        let mut next = vec![];
        let walled = self.walled();
        for c in 0..self.flames.len() {
            if self.flames[c] == 0 {
                continue;
            }
            let (cx, cy) = ((c as i32) % W, (c as i32) / W);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if (0..W).contains(&nx) && (0..H).contains(&ny) {
                    let k = Grid::idx(nx, ny);
                    if self.ground[k] == OIL && self.flames[k] == 0 && !walled[k] {
                        next.push(k);
                    }
                }
            }
        }
        for c in 0..self.flames.len() {
            if self.flames[c] > 0 {
                self.flames[c] -= 1;
                if self.flames[c] == 0 {
                    self.ground[c] = 0;
                }
            }
        }
        for k in next {
            self.flames[k] = OIL_BURNS;
        }
    }

    /// The cells walls stand on: fire and a jolt stop at them.
    fn walled(&self) -> Vec<bool> {
        let mut w = vec![false; self.ground.len()];
        for i in 0..self.units.len() {
            if self.units[i].present() && self.is_wall(i) {
                for c in self.cells_of(i) {
                    w[c] = true;
                }
            }
        }
        w
    }

    /// Those standing in the patch of `kind` under `t` (within `reach` cells of it through that ground), `t` too.
    fn spread(&self, t: usize, kind: u8, reach: u32) -> Vec<usize> {
        let mut seen = vec![false; self.ground.len()];
        let mut queue: VecDeque<(usize, u32)> = VecDeque::new();
        for c in self.cells_of(t).filter(|&c| self.ground[c] == kind) {
            seen[c] = true;
            queue.push_back((c, 0));
        }
        while let Some((c, depth)) = queue.pop_front() {
            if depth >= reach {
                continue;
            }
            let (cx, cy) = ((c as i32) % W, (c as i32) / W);
            for (dx, dy) in DIRS {
                let (nx, ny) = (cx + dx, cy + dy);
                if (0..W).contains(&nx) && (0..H).contains(&ny) {
                    let k = Grid::idx(nx, ny);
                    if self.ground[k] == kind && !seen[k] {
                        seen[k] = true;
                        queue.push_back((k, depth + 1));
                    }
                }
            }
        }
        self.live.iter().copied().filter(|&v| self.units[v].present() && !self.units[v].t.has(Trait::Flyer) && self.cells_of(v).any(|c| seen[c])).collect()
    }

    /// What the oil gives two leaders: the Maniac standing in it pulls scrap out of it — a plate bolted on his golem
    /// nearest to him (up to `SCRAP_MAX` a battle); the Devourer standing in it drinks it — `OIL_DRINK` health a cell.
    /// The oil they took is gone.
    fn scavenge(&mut self) {
        for i in 0..self.units.len() {
            if !self.units[i].present() {
                continue;
            }
            let oil: Vec<usize> = self.cells_of(i).filter(|&c| self.ground[c] == OIL && self.flames[c] == 0).collect();
            if oil.is_empty() {
                continue;
            }
            if self.units[i].t.has(Trait::Trophies) && self.units[i].laid < SCRAP_MAX {
                let side = self.units[i].side;
                let golem = self.live.iter().copied()
                    .filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.golem && self.dist(i, k) <= 3)
                    .min_by_key(|&k| (self.dist(i, k), k));
                if let Some(g) = golem {
                    self.ground[oil[0]] = 0;
                    self.units[i].laid += 1;
                    self.units[g].plates += 1;
                    self.ev(Event::Cast { u: i, kind: Cast::Trophy, t: g });
                }
            }
            if self.units[i].t.has(Trait::Grows) && self.units[i].t.has(Trait::Leader) && self.units[i].hp < self.units[i].t.hp {
                for &c in &oil {
                    self.ground[c] = 0;
                }
                let heal = (OIL_DRINK * oil.len() as i32).min(self.units[i].t.hp - self.units[i].hp);
                self.units[i].hp += heal;
                self.units[i].last_meal = self.round;
                self.ev(Event::Heal { u: i, t: i, amount: heal });
            }
        }
    }

    /// The sky's and the earth's doing at the end of a round.
    fn weather_round(&mut self) {
        match self.weather {
            Weather::Storm => {
                for _ in 0..STRIKES {
                    self.strike();
                }
            }
            Weather::Quake if self.round.is_multiple_of(QUAKE_EVERY) && self.rifts < RIFTS => self.quake(),
            _ => {}
        }
    }

    /// Гроза: lightning from the sky on one of those on the field, the big and the iron ones far likelier: 1–8, as
    /// lightning (and through the slime round it). The defense: on the buildings too.
    fn strike(&mut self) {
        let cands: Vec<(usize, u32)> = self.live.iter().copied()
            .filter(|&i| self.units[i].present() && (self.units[i].t.is_army() || self.is_wall(i) || (self.endless && self.units[i].t.has(Trait::Building))))
            .map(|i| {
                let t = &self.units[i].t;
                let w = 1 + t.size + if t.armor_type.metal() { 6 } else { 0 };
                (i, if t.has(Trait::Grounded) { w * 3 } else { w })
            })
            .collect();
        let total: u32 = cands.iter().map(|c| c.1).sum();
        if total == 0 {
            return;
        }
        let mut roll = self.rng.die(total);
        let Some(&(t, _)) = cands.iter().find(|c| {
            if roll <= c.1 {
                true
            } else {
                roll -= c.1;
                false
            }
        }) else {
            return;
        };
        let raw = self.rng.damage(8, 0);
        let d = if self.units[t].t.has(Trait::Grounded) { 0 } else { self.calc(t, raw, Dmg::Shock, false) };
        self.ev(Event::Strike { t });
        self.units[t].hp -= d;
        self.ev(Event::Nature { t, dmg: d });
        self.surge(t, raw, t);
        if self.units[t].alive && self.units[t].hp <= 0 {
            self.kill(t);
        }
    }

    /// Землетрясение: the ground splits along a column across the middle of the field: those standing on it fall in —
    /// 1–6, stunned — and the crack stays: whoever steps into it climbs out only the next round.
    fn quake(&mut self) {
        let x = ZONE - 6 + self.rng.die((W - 2 * (ZONE - 6)) as u32) as i32 - 1;
        self.rifts += 1;
        for y in 0..H {
            self.rift[Grid::idx(x, y)] = true;
        }
        self.ev(Event::Rift { x });
        let fallen: Vec<usize> = (0..self.units.len())
            .filter(|&i| {
                let u = &self.units[i];
                u.present() && !u.t.has(Trait::Flyer) && u.x <= x && x < u.x + u.fp()
            })
            .collect();
        for v in fallen {
            let raw = self.rng.damage(6, 0);
            let d = self.calc(v, raw, Dmg::Blunt, false);
            self.units[v].hp -= d;
            self.ev(Event::Nature { t: v, dmg: d });
            if self.units[v].hp <= 0 {
                self.kill(v);
            } else if !self.units[v].t.has(Trait::Unstoppable) {
                self.units[v].stunned = true;
                self.units[v].stuck_until = self.round + 1;
                self.ev(Event::Stun { t: v });
            }
        }
    }

    /// The killer eats («Пожирание») and the Devourer grows.
    fn on_kill(&mut self, a: usize) {
        if !self.units[a].present() {
            return;
        }
        self.credit(a);
        // Кровавая чаша: a kill mends its own beside it
        if self.units[a].t.has(Trait::Chalice) {
            self.chalice(a, self.units[a].side);
        }
        // Сапоги скорохода, awoken: a kill gives a new run-up
        if self.units[a].t.has(Trait::Awake { a: Artifact::Sapogi }) {
            self.units[a].charged = false;
        }
        // the Devourer has already eaten it in `kill` (whatever falls beside it is its meal, its own kill too)
        if !(self.units[a].t.has(Trait::Grows) && self.units[a].t.has(Trait::Leader)) {
            self.eat(a);
        }
    }

    /// A meal: the killer eats («Пожирание» heals a quarter), the Devourer is fed and grows on every second one —
    /// twice, or thrice with its third stage.
    /// The stage the Devourer `a` grows to: the second, the third with Третья ступень (his own, or his swarm's).
    fn top_stage(&self, a: usize) -> u32 {
        let third = self.units[a].t.has(Trait::ThirdStage) || (self.units[a].t.has(Trait::Grows) && self.side_level(self.units[a].side, Trait::ThirdStage) > 0);
        if third { 3 } else { 2 }
    }

    /// Whether the Devourer `a` has grown as far as he grows (the defense's stomach: his meals go to his swarm then).
    pub fn grown_full(&self, a: usize) -> bool {
        self.units[a].t.has(Trait::Grows) && self.units[a].growth >= self.top_stage(a)
    }

    fn eat(&mut self, a: usize) {
        let round = self.round;
        let third = self.top_stage(a) == 3;
        let mend = self.mendable(a);
        let u = &mut self.units[a];
        u.last_meal = round;
        if u.t.has(Trait::Devour) && mend {
            u.hp = (u.hp + (u.t.hp / 4).max(1)).min(u.t.hp);
        }
        u.meals += 1;
        let (side, lead) = ((u.side % 2) as usize, u.t.has(Trait::Leader));
        // the third stage: grows on every meal, not every second, and one stage further (Сытый рой: not at all)
        let (stages, every) = if third { (3, 1) } else { (2, 2) };
        let stunted = self.stunted[side];
        if lead {
            self.tally[side].meals += 1;
        }
        let u = &mut self.units[a];
        if u.t.has(Trait::Grows) && u.t.has(Trait::Leader) && !stunted && u.meals.is_multiple_of(every) && u.growth < stages {
            u.growth += 1;
            let gain = u.t.hp / 2;
            u.t.hp += gain;
            u.hp += gain;
            self.swell(a);
        }
    }

    /// The Devourer grown to his second stage takes up more ground: 3×3 cells (`DEVOURER_BIG`) once there is room —
    /// spreading from where he stands (he tries again every round till there is).
    fn swell(&mut self, a: usize) {
        let u = &self.units[a];
        if !u.present() || u.growth < 2 || u.t.size >= DEVOURER_BIG || !u.t.has(Trait::Grows) || !u.t.has(Trait::Leader) {
            return;
        }
        let (side, size, x, y) = (u.side, u.t.size, u.x, u.y);
        let grow = footprint(DEVOURER_BIG) - footprint(size);
        self.grid.sub(size, x, y);
        let mut spots = vec![];
        for dy in -grow..=0 {
            for dx in -grow..=0 {
                spots.push((dx.abs() + dy.abs(), x + dx, y + dy));
            }
        }
        spots.sort();
        match spots.into_iter().find(|&(_, nx, ny)| self.grid.can_place(side, DEVOURER_BIG, nx, ny)) {
            Some((_, nx, ny)) => {
                self.units[a].t.size = DEVOURER_BIG;
                self.units[a].x = nx;
                self.units[a].y = ny;
                self.grid.add(side, DEVOURER_BIG, nx, ny);
                self.ev(Event::Move { u: a, x: nx, y: ny });
            }
            None => self.grid.add(side, size, x, y),
        }
    }

    fn kill(&mut self, t: usize) {
        let u = &self.units[t];
        if !u.alive {
            return;
        }
        let (size, x, y, side, on) = (u.t.size, u.x, u.y, u.side, u.on_field);
        if u.on_field {
            self.lift(t);
        }
        self.units[t].alive = false;
        self.ev(Event::Kill { t });
        // Котёл-бомба: a golem with the boiler-bomb for its core blows up as it breaks
        if on && self.units[t].t.has(Trait::BombCore) {
            self.core_blast(t, side);
        }
        if on && self.units[t].t.is_army() {
            self.leaders_paths_on_a_death(t, side, x, y);
        }
        // Жадная топка: an enemy falling burning (or burnt) within 2 cells of a greedy firebox feeds it
        if on && (self.units[t].burn > 0 || self.units[t].last_dmg == Some(Dmg::Fire)) {
            let round = self.round;
            let feed = self
                .live
                .iter()
                .copied()
                .filter(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Greedy) && self.units[k].doused_until < round)
                .filter(|&k| self.dist(k, t) <= 2)
                .min_by_key(|&k| (self.dist(k, t), k));
            if let Some(k) = feed {
                self.units[k].furnace = (self.units[k].furnace + 1).min(9);
                self.ev(Event::Cast { u: k, kind: Cast::Gulp, t });
            }
        }
        // Знамя: the army's fallen count toward its awakening; Кровавая чаша, awoken: one of its own falling mends
        // those beside it
        if on && self.units[t].t.is_army() {
            if self.bannered[side as usize % 2] {
                self.note(side, Artifact::Znamya, 1);
            }
            if self.units[t].t.has(Trait::Awake { a: Artifact::Chasha }) {
                self.chalice(t, side);
            }
        }
        if self.units[t].t.has(Trait::Martyr) && on {
            let flock: Vec<usize> = self.live.iter().copied().filter(|&k| k != t && self.units[k].side == side && self.units[k].present() && self.dist(t, k) <= 2).collect();
            if !flock.is_empty() {
                self.ev(Event::Cast { u: t, kind: Cast::Martyr, t });
            }
            for k in flock {
                self.units[k].zeal += 1;
                let amount = 3.min(self.units[k].t.hp - self.units[k].hp);
                if amount > 0 && self.mendable(k) {
                    self.units[k].hp += amount;
                    self.ev(Event::Heal { u: t, t: k, amount });
                }
            }
        }
        if self.units[t].t.is_army() {
            self.banner_check(side);
        }
        // what it leaves on the ground: a broken machine spills its oil, a fallen body of the swarm its slime
        if on && self.units[t].t.is_army() {
            let oil = machine(&self.units[t].t);
            let f = footprint(size);
            for yy in y.max(0)..(y + f).min(H) {
                for xx in x.max(0)..(x + f).min(W) {
                    let c = Grid::idx(xx, yy);
                    if oil {
                        self.ground[c] = OIL;
                    } else if self.ground[c] == 0 {
                        self.ground[c] = if self.units[t].t.has(Trait::DryChitin) { CRUST } else { GOO };
                    }
                }
            }
        }
        // the Devourer falls with a meal inside: it bursts out of him, dazed
        if let Some(v) = self.units[t].belly.take() {
            if self.units[v].alive {
                let (vs, vside) = (self.units[v].t.size, self.units[v].side);
                self.units[v].inside = None;
                match self.free_spot_near(vside, vs, x, y, 3) {
                    Some((nx, ny)) => {
                        self.units[v].x = nx;
                        self.units[v].y = ny;
                        self.units[v].on_field = true;
                        self.units[v].stunned = true;
                        self.grid.add(vside, vs, nx, ny);
                        self.ev(Event::Burst { t: v });
                    }
                    None => self.kill(v),
                }
            }
        }
        // a barrel bursts with acid on the enemies adjacent
        if let Some(die) = self.units[t].t.traits.iter().find_map(|x| if let Trait::BurstAcid { die } = x { Some(*die) } else { None }) {
            // on the enemies beside it only: a whole breed that bursts (a mutation) must not eat its own crowd
            let near: Vec<usize> = self.enemies_of(t).filter(|&k| self.dist(k, t) <= 1).collect();
            for k in near {
                let raw = self.rng.damage(die, 0);
                // a splash: it burns, but does not eat at the armor — that is the barrel's spit (a whole swarm that
                // bursts stripped every golem bare)
                let d = self.calc(k, raw, Dmg::Acid, false);
                self.short_circuit(k);
                self.units[k].hp -= d;
                self.ev(Event::Hit { a: t, t: k, dmg: d });
                if self.units[k].hp <= 0 {
                    self.kill(k);
                }
            }
        }
        // a honey body floods its cells and the cells round them
        if self.units[t].t.has(Trait::Honey) {
            let f = footprint(size);
            for yy in (y - 1).max(0)..(y + f + 1).min(H) {
                for xx in (x - 1).max(0)..(x + f + 1).min(W) {
                    self.honey[Grid::idx(xx, yy)] = side as i8;
                }
            }
        }
        // every third midge body that falls crumbles into a cloud, unless it burnt
        let lv = self.units[t].t.level(Trait::Midges);
        if lv > 0 && self.units[t].burn == 0 {
            let c = &mut self.clouds[side as usize % 2];
            *c += 1;
            if c.is_multiple_of(4u32.saturating_sub(lv).max(1)) {
                self.spawn(side, crate::data::unit("moshkara"), x, y);
            }
        }
        // an enemy that falls beside the Devourer is its meal: the swarm brings a machine down, the beast eats it (the
        // killer's own meal is counted in on_kill; the Devourer does not eat its own swarm)
        if self.units[t].t.is_army() && self.units[t].inside.is_none() {
            self.trophy(t);
            let eaters: Vec<usize> = self.live.iter().copied()
                .filter(|&k| self.units[k].side != side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader))
                // Подношение: what his swarm kills within two cells of him is brought to him
                .filter(|&k| self.dist(k, t) <= 1 + self.side_level(self.units[k].side, Trait::Tribute).min(1) as i32)
                .collect();
            for k in eaters {
                self.ev(Event::Cast { u: k, kind: Cast::Devour, t });
                self.eaten[self.units[k].side as usize % 2].push(t);
                self.units[t].spent = true;
                self.eat(k);
            }
        }
        // Каменный дождь: an Architect's wall falls on the enemies beside it
        if self.units[t].t.has(Trait::Wall) && self.live.iter().map(|&k| &self.units[k]).any(|u| u.side == side && u.present() && u.t.has(Trait::Rubble)) {
            self.ev(Event::Cast { u: t, kind: Cast::Quake, t });
            let near: Vec<usize> =
                self.enemies_of(t).filter(|&v| rect_dist(x, y, 1, self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1).collect();
            for v in near {
                let raw = self.rng.damage(6, 0);
                let dd = self.calc(v, raw, Dmg::Blunt, false);
                self.units[v].hp -= dd;
                self.ev(Event::Hit { a: t, t: v, dmg: dd });
                if self.units[v].hp <= 0 {
                    self.kill(v);
                } else if self.units[v].t.size <= 2 {
                    self.units[v].stunned = true;
                }
            }
        }
        // a cloud and a ghost leave nothing behind
        if self.units[t].t.has(Trait::Cloud) || self.units[t].t.has(Trait::Ghost) {
            self.units[t].on_field = false;
        }
        // a mimic swarm takes up the weapon of a machine it sees fall
        self.take_apart(t);
        // a viviparous body lets out one larva of its own side, every third that falls; at the mutation's second level
        // (Кровь от крови) the larva is born with the body's habits
        let lv = self.units[t].t.level(Trait::Viviparous);
        if lv > 0 {
            let b = &mut self.births[side as usize % 2];
            *b += 1;
            if b.is_multiple_of(3) && self.room(side) {
                let mut larva = self.larva(side);
                if lv >= 2 {
                    larva.traits = self.units[t].t.traits.clone();
                }
                // Месть выводка (the graft): it hatches beside the one who killed the body — among the shooters too
                let killer = self.units[t].slain_by.filter(|&k| self.units[t].t.has(Trait::Avenge) && self.units[k].present() && self.units[k].side != side);
                let (lx, ly) = killer.map_or((x, y), |k| (self.units[k].x, self.units[k].y));
                self.spawn(side, larva, lx, ly);
            }
        }
        // Коконы (the web's second level): an enemy that falls caught in the swarm's web is wrapped, a larva hatches
        if self.units[t].t.is_army() && on {
            let caught = self.cells_of(t).map(|c| self.web[c]).find(|&w| w != -1 && w != side as i8);
            if let Some(w) = caught {
                let ws = w as u8;
                if self.side_level_any(ws, Trait::Spinner) >= 2 && self.room(ws) {
                    let larva = self.larva(ws);
                    self.spawn(ws, larva, x, y);
                }
            }
        }
        // a hooked enemy rises for the puppeteers: larvae work its body, a quarter of its health left (it falls apart in
        // two rounds — not at the mutation's third level — and only then do the larvae come out)
        if let Some(by) = self.units[t].hooked.or(self.units[t].infected) {
            let lv = self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == by && u.present()).map(|u| u.t.level(Trait::Puppeteer)).max().unwrap_or(0);
            let t_ = &self.units[t].t;
            if lv > 0 && t_.is_army() && !t_.has(Trait::Puppet) && !t_.has(Trait::Leader) && !t_.has(Trait::Boss) && on && self.room(by) {
                let mut hull = self.units[t].t.clone();
                hull.traits.push(Trait::Puppet);
                // larvae work the body and its weapon; its tricks too only at the mutation's second level (Своё оружие)
                if lv < 2 {
                    hull.abilities.clear();
                }
                let quarter = (hull.hp / 4).max(1);
                if let Some(p) = self.spawn(by, hull, x, y) {
                    self.units[p].hp = quarter;
                    self.units[p].infected = Some(by);
                    return;
                }
            }
        }
        // larvae hatch from an infected body: two; at the parasitoid's second level they carry its venom, at the third
        // they come out adult — bodies of the swarm
        if let Some(by) = self.units[t].infected {
            let lv = self.side_level_any(by, Trait::Infects);
            let adult = if lv >= 3 {
                self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == by && u.alive && u.t.has(Trait::Infects) && !u.t.has(Trait::Leader)).map(|u| u.t.clone()).next()
            } else {
                None
            };
            // (Чумной двор: twice as many)
            for _ in 0..if self.yard[(by % 2) as usize] { 4 } else { 2 } {
                if !self.room(by) {
                    break;
                }
                let mut larva = adult.clone().unwrap_or_else(|| self.larva(by));
                if lv >= 2 && !larva.traits.iter().any(|x| matches!(x, Trait::Venom { .. })) {
                    larva.traits.push(Trait::Venom { die: 3 });
                }
                if self.spawn(by, larva, x, y).is_some() {
                    self.tally[(by % 2) as usize].plague_larvae += 1;
                }
            }
            // Вспышка (the carriers' third level): the sickness leaps from the fallen to all its own beside it
            if self.side_level_any(by, Trait::Carriers) >= 3 {
                let near: Vec<usize> = self.live.iter().copied()
                    .filter(|&v| self.units[v].side == side && self.units[v].present() && self.units[v].t.is_army() && self.units[v].infected.is_none())
                    .filter(|&v| rect_dist(x, y, footprint(size), self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                    .collect();
                for v in near {
                    if self.infect(v, by) {
                        self.ev(Event::Cast { u: t, kind: Cast::Contagion, t: v });
                    }
                }
            }
            // Трупный яд (the rot's third level): it rots where it falls — its own beside it are poisoned
            if self.side_level_any(by, Trait::Rot) >= 3 {
                let near: Vec<usize> = self.live.iter().copied()
                    .filter(|&v| self.units[v].side == side && self.units[v].present() && self.units[v].t.is_army() && !self.units[v].t.has(Trait::PoisonImmune))
                    .filter(|&v| rect_dist(x, y, footprint(size), self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1)
                    .collect();
                for v in near {
                    self.units[v].poison += self.rng.die(4) as i32;
                }
            }
        }
        // Желудок роя: a body of the Devourer's falls — he takes its life
        let lv = 2 * self.units[t].t.level(Trait::Stomach) as i32;
        if lv > 0 {
            if let Some(d) = self.live.iter().copied().find(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Grows) && self.units[k].t.has(Trait::Leader)) {
                let amount = lv.min(self.units[d].t.hp - self.units[d].hp);
                if amount > 0 {
                    self.units[d].hp += amount;
                    self.ev(Event::Heal { u: t, t: d, amount });
                }
            }
        }
        // Споры: falling, it bursts with spores — enemies beside it are infected; at the second level (Слепящая пыль)
        // the dust blinds them for a round; at the third (Ядовитые споры) it poisons them, 1–4
        let lv = self.units[t].t.level(Trait::Spores);
        if lv > 0 {
            // Споровый ветер (the graft): the spores carry to 2 cells
            let reach = 1 + i32::from(self.units[t].t.has(Trait::SporeWind));
            let near: Vec<usize> = self.live.iter().copied()
                .filter(|&v| self.units[v].side != side && self.units[v].present() && self.units[v].t.is_army())
                .filter(|&v| rect_dist(x, y, footprint(size), self.units[v].x, self.units[v].y, self.units[v].fp()) <= reach)
                .collect();
            let round = self.round;
            for v in near {
                if self.units[v].infected.is_none() && self.infect(v, side) {
                    self.ev(Event::Cast { u: t, kind: Cast::Contagion, t: v });
                }
                if lv >= 2 && self.units[v].blind_until < round + 1 {
                    self.units[v].blind_until = round + 1;
                    self.ev(Event::Blind { t: v });
                }
                if lv >= 3 && !self.units[v].t.has(Trait::PoisonImmune) {
                    self.units[v].poison += self.rng.die(4) as i32;
                }
            }
        }
        // Восставшие: every third body that falls rises once, with half its health; at the second level (Костяной
        // панцирь) in a shell of bone, past fear; at the third (Костяной взрыв) a risen one, falling again, bursts with
        // bone shards on the enemies beside it
        let lv = self.units[t].t.level(Trait::Undying);
        if lv > 0 && !self.units[t].t.has(Trait::Husk) && self.units[t].burn == 0 {
            let r = &mut self.risen[side as usize % 2];
            *r += 1;
            if r.is_multiple_of(3) {
                let mut husk = self.units[t].t.clone();
                husk.traits.push(Trait::Husk);
                if lv >= 2 {
                    husk.armor += 2;
                    husk.armor_type = crate::model::ArmorType::Bone;
                    husk.traits.push(Trait::Mindless);
                }
                let half = (husk.hp / 2).max(1);
                if let Some(h) = self.spawn(side, husk, x, y) {
                    self.units[h].hp = half;
                }
            }
        }
        if self.units[t].t.has(Trait::Husk) && self.units[t].t.level(Trait::Undying) >= 3 && on {
            let near: Vec<usize> = self.enemies_of(t).filter(|&v| rect_dist(x, y, footprint(size), self.units[v].x, self.units[v].y, self.units[v].fp()) <= 1).collect();
            for v in near {
                let raw = self.rng.damage(4, 0);
                let dd = self.calc(v, raw, Dmg::Pierce, false);
                self.units[v].hp -= dd;
                self.ev(Event::Hit { a: t, t: v, dmg: dd });
                if self.units[v].hp <= 0 {
                    self.kill(v);
                }
            }
        }
        // Собирается снова: a skeleton not burnt, not broken by a blunt blow, not eaten, gets up once with all its health,
        // dazed
        let u = &self.units[t];
        if u.t.has(Trait::Reassemble) && !u.t.has(Trait::Husk) && !u.spent && on && u.burn == 0 && !matches!(u.last_dmg, Some(Dmg::Fire | Dmg::Blunt)) {
            let mut bones = self.units[t].t.clone();
            bones.traits.push(Trait::Husk);
            if let Some(b) = self.spawn(side, bones, x, y) {
                self.units[b].stunned = true;
                self.units[t].spent = true;
            }
        }
        // the Necromancer falls: those he raised fall apart
        if self.units[t].t.has_ability(|a| matches!(a, Ability::Raise { .. })) {
            let raised: Vec<usize> = self.live.iter().copied().filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Raised)).collect();
            for k in raised {
                self.kill(k);
            }
        }
        // a swarm without its leader panics
        if self.units[t].t.has(Trait::Leader) {
            let panicking: Vec<usize> = self.live.iter().copied()
                .filter(|&k| self.units[k].side == side && self.units[k].present() && self.units[k].t.has(Trait::Staya))
                .collect();
            for k in panicking {
                self.fear_check(k, 9);
            }
        }
    }

    // ---------------------------------------------------------------- lasting effects
    fn persistent(&mut self) {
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
    fn banner_check(&mut self, side: u8) {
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
    fn side_level(&self, side: u8, x: Trait) -> u32 {
        self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side && u.present()).map(|u| u.t.level(x)).max().unwrap_or(0)
    }

    /// Вязкий мёд (the honey's second level): an enemy standing in the swarm's honey wades — a step a round at most.
    /// (It stood fast once: the defense's battle never ends, the honey of its fallen never dries, and a wave come into
    /// it stood where it came for hundreds of rounds, only its front fighting — the defense neither fell nor broke it.)
    fn mired(&self, i: usize) -> bool {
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
    fn steady(&mut self, t: usize) -> bool {
        let r = self.units[t].t.level(Trait::Seasoned);
        r > 0 && self.rng.die(r + 1) != 1
    }

    /// Whether `t` can be muddled: not the undead, and not one that has just come to itself — a mind muddled one round is
    /// clear the next (muddled every round, a late wave never struck the swarm: four hundred bites a round, one in three
    /// muddling, left no enemy a clear round).
    fn clear_headed(&self, t: usize) -> bool {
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
    fn befuddle(&mut self, t: usize) {
        if self.units[t].muddled <= self.round {
            self.tally[(1 - self.units[t].side % 2) as usize].muddled += 1;
        }
        self.units[t].muddled = self.units[t].muddled.max(self.round + 1);
    }

    /// A kill counted to `a` (and to its side's trials: its buildings'; the leader's the defense counts).
    fn credit(&mut self, a: usize) {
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

    /// `v` infected by side `by` (not the undead); whether it took.
    pub fn infect(&mut self, v: usize, by: u8) -> bool {
        if self.units[v].t.has(Trait::Undead) {
            return false;
        }
        if self.units[v].infected.is_none() {
            self.tally[(by % 2) as usize].infected += 1;
        }
        self.units[v].infected = Some(by);
        true
    }

    /// Whether a body can be mended: not one the Plague's rot has in it (Не заживает, the rot's second level).
    fn mendable(&self, i: usize) -> bool {
        match self.units[i].infected {
            Some(by) => self.side_level_any(by, Trait::Rot) < 2,
            None => true,
        }
    }

    /// A swarm mutation's level on `side`, its fallen counted too: what its web, its honey, its sickness do goes on
    /// after the bodies that brought it are gone.
    fn side_level_any(&self, side: u8, x: Trait) -> u32 {
        let gone = self.gone.get(side as usize).and_then(|g| g.iter().find(|(t, _)| *t == x)).map_or(0, |g| g.1);
        self.live.iter().map(|&k| &self.units[k]).filter(|u| u.side == side).map(|u| u.t.level(x)).max().unwrap_or(0).max(gone)
    }

    /// A larva of `side`: a plain one, or — Наследие — with the swarm's habits, its whole body, or adult at once.
    fn larva(&self, side: u8) -> Template {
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

    fn habits(&mut self) {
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
    fn phases(&mut self) {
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
    fn tesla(&mut self) {
        for side in 0..2u8 {
            let Some(inv) = self.live.iter().copied().find(|&k| {
                let u = &self.units[k];
                u.side == side && u.present() && u.t.has(Trait::Tesla) && u.silenced_until < self.round
            }) else {
                continue;
            };
            // Сеть на всю базу: his base's buildings are nodes too
            let grid = self.units[inv].t.has(Trait::Grid);
            let nodes: Vec<usize> = self.live.iter().copied()
                .filter(|&k| {
                    let u = &self.units[k];
                    // the golems and the net's own (the Inventor; the defense's tesla towers)
                    u.side == side && u.present() && ((u.t.golem && u.t.is_army()) || k == inv || u.t.has(Trait::Tesla) || (grid && u.t.has(Trait::Building)))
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

    /// Эпидемия: while the Plague stands, each infected enemy passes it on to one of its own beside it, one time in three.
    fn contagion(&mut self) {
        for side in 0..2u8 {
            // Носители: the infection runs without the Plague too, one time in three — in two, every round
            let lv = self.side_level(side, Trait::Carriers);
            if lv == 0 && !self.live.iter().map(|&k| &self.units[k]).any(|u| u.side == side && u.present() && u.t.has(Trait::Contagion)) {
                continue;
            }
            let chance = match lv {
                0 | 1 => 3,
                2 => 2,
                _ => 1,
            };
            let carriers: Vec<usize> = self.live.iter().copied().filter(|&j| self.units[j].side != side && self.units[j].present() && self.units[j].infected == Some(side)).collect();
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
    fn metamorph(&mut self) {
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
                let body = self.units[best].t.clone();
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

    fn lasting(&mut self) {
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
