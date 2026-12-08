//! The frame pools' modules (CONCEPT.md, «Пулы модулей по фреймам»): the Sage's spells, the Forge's firebox and
//! steam, the Gun's fire shots, the Mechanic's tools — each does what its words say.

use sim::battle::{Battle, Cast, Event};
use sim::data::*;
use sim::model::{Ability, Template, Trait};

fn still(mut t: Template) -> Template {
    t.speed = 0;
    t
}

fn with(mut t: Template, x: Trait) -> Template {
    t.traits.push(x);
    t
}

fn armed(mut t: Template, a: Ability) -> Template {
    t.abilities.push(a);
    t
}

fn log(bt: &Battle) -> &Vec<Event> {
    bt.log.as_ref().unwrap()
}

fn cast(bt: &Battle, u: usize, kind: Cast) -> Option<usize> {
    log(bt).iter().find_map(|e| match e {
        Event::Cast { u: x, kind: k, t } if *x == u && *k == kind => Some(*t),
        _ => None,
    })
}

fn casts(bt: &Battle, kind: Cast) -> usize {
    log(bt).iter().filter(|e| matches!(e, Event::Cast { kind: k, .. } if *k == kind)).count()
}

fn struck(bt: &Battle, a: usize, t: usize) -> bool {
    log(bt).iter().any(|e| matches!(e, Event::Hit { a: x, t: y, .. } if *x == a && *y == t))
}

/// A sturdy enemy that stands where it is put and strikes no one.
fn dummy() -> Template {
    let mut t = still(unit("pikiner"));
    t.hp = 200;
    t.die = 1;
    t.bonus = -9;
    t.morale = 99;
    t
}

// ---------------------------------------------------------------- the Sage

/// Цепная молния: the spell leaps on as a chain, from each one struck to the next within 2 cells — farther than the
/// two beside the target a plain spell reaches.
#[test]
fn the_chain_lightning_leaps_on() {
    for chain in [false, true] {
        let mut bt = Battle::new(1).with_log();
        let sage = if chain { armed(still(mudrets()), Ability::Lightning { n: 3 }) } else { still(mudrets()) };
        let s = bt.place(0, sage, 6, 10);
        let line: Vec<usize> = [11, 13, 15, 17].iter().map(|&x| bt.place(1, dummy(), x, 10)).collect();
        bt.step();
        assert!(struck(&bt, s, line[0]), "the spell missed its target");
        for &v in &line[1..] {
            assert_eq!(struck(&bt, s, v), chain, "chain {chain}: the leap to {v}");
        }
    }
}

/// Разряд в землю: instead of his spell, every enemy round him stunned.
#[test]
fn the_ground_discharge_stuns_those_round_him() {
    let mut bt = Battle::new(1).with_log();
    let s = bt.place(0, armed(still(mudrets()), Ability::Discharge { every: 1, radius: 1 }), 10, 10);
    let a = bt.place(1, dummy(), 12, 10);
    let b = bt.place(1, dummy(), 9, 9);
    let far = bt.place(1, dummy(), 14, 10);
    bt.step();
    assert!(cast(&bt, s, Cast::Discharge).is_some());
    let stunned = |t: usize| log(&bt).iter().any(|e| matches!(e, Event::Stun { t: x } if *x == t));
    assert!(stunned(a) && stunned(b), "those beside him were not stunned");
    assert!(!stunned(far), "one two cells off was stunned");
}

/// Огненная стена: once a battle, a wall of fire under the enemy's feet — it burns, and those in it burn.
#[test]
fn the_fire_wall_burns_once() {
    let mut bt = Battle::new(1).with_log();
    let s = bt.place(0, armed(still(mudrets()), Ability::Firewall { cells: 3 }), 6, 10);
    let e = bt.place(1, dummy(), 10, 10);
    bt.step();
    assert_eq!(cast(&bt, s, Cast::Firewall), Some(e));
    let fire = bt.flames();
    assert!((9..=11).all(|y| fire[(y * sim::battle::W + 10) as usize] > 0), "no wall of fire across the enemy's way");
    assert!(bt.units[e].burn > 0, "the one in the fire does not burn");
    for _ in 0..4 {
        bt.step();
    }
    assert_eq!(casts(&bt, Cast::Firewall), 1, "the wall rose twice");
}

/// Раскалённые клинки: the golem beside the Sage sets alight all it strikes this round.
#[test]
fn the_glowing_blades_set_alight() {
    let mut bt = Battle::new(1).with_log();
    let s = bt.place(0, armed(still(mudrets()), Ability::Blades { every: 1 }), 6, 10);
    let g = bt.place(0, still(strazh()), 8, 10);
    let e = bt.place(1, dummy(), 11, 10);
    bt.step();
    assert_eq!(cast(&bt, s, Cast::Blades), Some(g));
    assert!(struck(&bt, g, e));
    assert!(bt.units[e].burn > 0 || log(&bt).iter().any(|x| matches!(x, Event::Burn { t, .. } if *t == e)), "the blades set nothing alight");
}

// ---------------------------------------------------------------- the Forge

/// Дымовая труба: a shot into the smoke beside the Forge is lost one time in two.
#[test]
fn the_smokestack_hides_its_neighbours() {
    let mut bt = Battle::new(1).with_log();
    bt.place(0, still(with(gorn(), Trait::Smokestack)), 6, 10);
    let g = bt.place(0, still(strazh()), 8, 10);
    let mut shooter = still(unit("arbaletchik"));
    shooter.morale = 99;
    let a = bt.place(1, shooter, 13, 11);
    for _ in 0..10 {
        bt.step();
    }
    let lost = casts(&bt, Cast::Smoke);
    let hit = log(&bt).iter().filter(|e| matches!(e, Event::Hit { a: x, t, .. } if *x == a && *t == g)).count();
    assert!(lost > 0 && hit > 0, "lost {lost}, hit {hit}");
}

/// Паровой свисток: the enemies within two cells test their morale.
#[test]
fn the_whistle_scares() {
    let mut bt = Battle::new(1).with_log();
    let f = bt.place(0, armed(still(gorn()), Ability::Whistle { every: 1, die: 100, radius: 2 }), 10, 10);
    let mut timid = dummy();
    timid.morale = 5;
    let e = bt.place(1, timid, 13, 10);
    bt.step();
    assert!(cast(&bt, f, Cast::Whistle).is_some());
    assert!(log(&bt).iter().any(|x| matches!(x, Event::Flee { t } if *t == e)), "the shriek scared no one");
}

/// Пасть топки: fire two cells ahead — the ones before it set alight, not the one behind.
#[test]
fn the_maw_breathes_ahead() {
    let mut bt = Battle::new(1).with_log();
    let f = bt.place(0, armed(still(gorn()), Ability::Breath { every: 1, die: 6 }), 10, 10);
    let near = bt.place(1, dummy(), 12, 10);
    let next = bt.place(1, dummy(), 13, 11);
    let behind = bt.place(1, dummy(), 8, 10);
    bt.step();
    assert!(cast(&bt, f, Cast::Breath).is_some());
    assert!(struck(&bt, f, near) || struck(&bt, f, behind));
    let t = cast(&bt, f, Cast::Breath).unwrap();
    let (ahead, back) = if t == behind { (behind, near) } else { (near, behind) };
    assert!(struck(&bt, f, ahead) && bt.units[ahead].burn > 0);
    assert!(!struck(&bt, f, back), "the fire went behind it");
    let _ = next;
}

/// Жадная топка: three enemies falling burning beside it feed it — it spits a fireball.
#[test]
fn the_greedy_firebox_spits_back() {
    let mut bt = Battle::new(1).with_log();
    let f = bt.place(0, still(with(gorn(), Trait::Greedy)), 10, 10);
    for y in [8, 10, 12] {
        let mut weak = dummy();
        weak.hp = 2;
        let w = bt.place(1, weak, 13, y);
        bt.set_burning(w, 3);
    }
    let far = bt.place(1, dummy(), 15, 10);
    for _ in 0..3 {
        bt.step();
    }
    assert!(casts(&bt, Cast::Gulp) >= 3, "the firebox swallowed {}", casts(&bt, Cast::Gulp));
    assert!(cast(&bt, f, Cast::Fireball).is_some(), "fed three, it spat nothing");
    assert!(struck(&bt, f, far));
}

// ---------------------------------------------------------------- the Gun

/// Калёное ядро: the ball rolls on past the one it hit, and the one behind it in the trail is struck and burns.
#[test]
fn the_hot_ball_rolls_on() {
    let mut bt = Battle::new(1).with_log();
    let o = bt.place(0, still(with(orudie(), Trait::Hotshot)), 5, 10);
    let t = bt.place(1, dummy(), 9, 10);
    let behind = bt.place(1, dummy(), 10, 10);
    bt.step();
    assert_eq!(cast(&bt, o, Cast::Hotshot), Some(t));
    assert!(struck(&bt, o, behind), "the ball did not roll on");
    assert!(bt.flames()[(10 * sim::battle::W + 11) as usize] > 0, "no burning trail");
}

/// Бомба с фитилём: the bomb lies two rounds, its fuse hissing, then bursts with fire on its cell and round it.
#[test]
fn the_bomb_bursts_after_its_fuse() {
    let mut bt = Battle::new(1).with_log();
    let o = bt.place(0, armed(still(orudie()), Ability::Bomb { every: 1, die: 6, bonus: 2 }), 5, 10);
    let t = bt.place(1, dummy(), 9, 10);
    bt.step();
    assert_eq!(cast(&bt, o, Cast::Bomb), Some(t));
    let hp = bt.units[t].hp;
    let bursts = |bt: &Battle| log(bt).iter().filter(|e| matches!(e, Event::Bomb { left: 0, .. })).count();
    bt.step();
    assert_eq!(bursts(&bt), 0, "it burst before its fuse burnt down");
    bt.step();
    assert_eq!(bursts(&bt), 1);
    assert!(bt.units[t].hp < hp, "the burst did nothing");
    assert!(bt.units[t].burn > 0);
}

// ---------------------------------------------------------------- the Mechanic

/// Кран: a golem falling beside the Mechanic is caught, a quarter of its health — once a battle.
#[test]
fn the_crane_catches_one_falling() {
    let mut bt = Battle::new(1).with_log();
    let m = bt.place(0, armed(still(mekhanik()), Ability::Hoist { n: 1 }), 6, 10);
    let mut g = still(strazh());
    g.hp = 100;
    let g = bt.place(0, g, 7, 10);
    bt.units[g].hp = 1;
    let mut wolf = still(unit("volk"));
    wolf.bonus = 20;
    bt.place(1, wolf, 10, 10);
    bt.step();
    assert_eq!(cast(&bt, m, Cast::Hoist), Some(g), "the falling golem was not caught");
    assert!(bt.units[g].alive);
    // a quarter of its health (and the Mechanic's tune-up, 1 a round)
    assert!(bt.units[g].hp <= 25 + 1);
    bt.units[g].hp = 1;
    bt.step();
    assert!(!bt.units[g].alive, "caught twice in a battle");
}

/// Маслёнка: the oiled golem acts first of all next round.
#[test]
fn the_oil_can_puts_one_first() {
    let mut bt = Battle::new(1).with_log();
    bt.place(0, armed(still(mekhanik()), Ability::Grease { every: 1 }), 6, 10);
    let g = bt.place(0, still(strazh()), 7, 10);
    let mut quick = dummy();
    quick.init = 20;
    quick.die = 4;
    quick.bonus = 0;
    let e = bt.place(1, quick, 10, 10);
    bt.step();
    bt.step();
    // in the second round the Guard strikes before the quick one
    let r2 = log(&bt).iter().position(|x| matches!(x, Event::Round(2))).unwrap();
    let first = log(&bt)[r2..].iter().find_map(|x| match x {
        Event::Hit { a, .. } if *a == g || *a == e => Some(*a),
        _ => None,
    });
    assert_eq!(first, Some(g), "the oiled Guard did not strike first");
}

/// Сварка: the most damaged golem beside welded up; the sparks burn the enemies beside it.
#[test]
fn the_weld_mends_and_burns() {
    let mut bt = Battle::new(1).with_log();
    let m = bt.place(0, armed(still(mekhanik()), Ability::Weld { every: 1, amount: 3 }), 6, 10);
    let g = bt.place(0, still(strazh()), 7, 10);
    bt.units[g].hp = 50;
    let e = bt.place(1, dummy(), 10, 10);
    bt.step();
    assert_eq!(cast(&bt, m, Cast::Weld), Some(g));
    assert!(struck(&bt, m, e), "no sparks on the enemy beside it");
}

/// Масляный бак: the oiled enemy burns twice as hard.
#[test]
fn the_oil_tank_doubles_the_burn() {
    let mut bt = Battle::new(1).with_log();
    let m = bt.place(0, armed(still(mekhanik()), Ability::OilTank { every: 1 }), 6, 10);
    let oiled = bt.place(1, dummy(), 9, 10);
    let dry = bt.place(1, dummy(), 20, 20);
    bt.step();
    assert_eq!(cast(&bt, m, Cast::Oil), Some(oiled));
    assert!(bt.units[oiled].soaked && !bt.units[dry].soaked);
    bt.set_burning(oiled, 3);
    bt.set_burning(dry, 3);
    bt.step();
    let burn = |t: usize| log(&bt).iter().rev().find_map(|x| match x {
        Event::Burn { t: y, dmg } if *y == t => Some(*dmg),
        _ => None,
    });
    let (a, b) = (burn(oiled).unwrap(), burn(dry).unwrap());
    assert_eq!(a, 2 * b, "oiled {a}, dry {b}");
}
