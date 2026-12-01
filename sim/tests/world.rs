//! The world's enemies (CONCEPT.md, «Враги»): each fighter's strength and weakness does what it says.

use sim::battle::{Battle, Cast, Event};
use sim::data::*;
use sim::model::{Dmg, Template, Trait};
use sim::run::{Class, Kind, Run};

fn still(mut t: Template) -> Template {
    t.speed = 0;
    t
}

#[test]
fn every_fighter_of_the_world_is_its_own() {
    // not a copy of a class's fighter: no golem, no swarm body among them, each of the three factions its own five
    for f in &rules().factions {
        assert!(f.units.len() >= 4, "{}: fewer than four fighters", f.key);
        for key in f.units.iter().map(|(k, _)| k).chain(std::iter::once(&f.boss)) {
            let t = unit(key);
            assert!(!t.golem && !t.has(Trait::Staya), "{key} is a class's fighter");
        }
        assert!(unit(&f.boss).has(Trait::Leader), "{}: its boss is no leader", f.key);
    }
}

#[test]
fn a_run_goes_through_the_three_factions() {
    let r = Run::new(Class::Swarm, 0, 3);
    let mut acts = r.acts.clone();
    acts.sort();
    assert_eq!(acts, vec!["graveyard", "order", "thicket"]);
    // the first road's enemy is the first act's faction; a boss is its boss
    let f = r.faction();
    assert_eq!(r.path[0].enemy_key, f.key);
    let mut r2 = Run::new(Class::Foundry, 0, 3);
    let (boss, key) = r2.enemy_of(Kind::Boss, 4.0);
    assert_eq!(key, r2.faction().boss);
    assert!(boss[0].has(Trait::Boss));
}

#[test]
fn the_crossbow_reloads() {
    let mut bt = Battle::new(1).with_log();
    let x = bt.place(0, still(unit("arbaletchik")), 4, 10);
    let g = bt.place(1, still(strazh()), 9, 10);
    bt.units[g].hp = 999;
    for _ in 0..6 {
        bt.step();
    }
    let shots = bt.log.as_ref().unwrap().iter().filter(|e| matches!(**e, Event::Hit { a, .. } if a == x)).count();
    assert!((2..=3).contains(&shots), "{shots} shots in 6 rounds");
}

#[test]
fn the_dead_fear_nothing_and_sicken_not() {
    let mut bt = Battle::new(1);
    let s = bt.place(0, still(unit("skelet")), 10, 10);
    let mut bug = still(osob());
    bug.traits.extend([Trait::Infects, Trait::Muddle]);
    bug.die = 30;
    let b = bt.place(1, bug, 11, 10);
    bt.units[b].hp = 999;
    bt.units[s].hp = 999;
    for _ in 0..4 {
        bt.step();
    }
    assert!(bt.units[s].infected.is_none(), "a skeleton caught the sickness");
    assert_eq!(bt.units[s].muddled, 0, "a skeleton's mind was muddled");
    // fire burns them twice as hard
    let sk = unit("skelet");
    let man = unit("pikiner");
    assert!(sim::model::mitigate(5, Dmg::Fire, &sk, 1, false, false) > sim::model::mitigate(5, Dmg::Fire, &man, 1, false, false));
}

#[test]
fn a_skeleton_gets_up_unless_broken() {
    let fell = |dmg: Dmg| {
        let mut bt = Battle::new(2).with_log();
        let s = bt.place(0, still(unit("skelet")), 10, 10);
        let mut k = still(osob());
        k.die = 40;
        k.bonus = 40;
        k.dmg = dmg;
        k.traits.retain(|x| *x != Trait::Devour);
        bt.place(1, k, 11, 10);
        bt.step();
        bt.step();
        assert!(!bt.units[s].alive, "the skeleton did not fall");
        // how many times it got up: the bones that rose where it fell
        bt.units.iter().filter(|u| &*u.t.name == "Скелет" && u.id != s).count()
    };
    assert_eq!(fell(Dmg::Pierce), 1, "a skeleton stabbed did not get up");
    assert_eq!(fell(Dmg::Blunt), 0, "a skeleton crushed got up");
}

#[test]
fn the_necromancer_raises_and_they_fall_with_him() {
    let mut bt = Battle::new(4).with_log();
    let n = bt.place(0, still(unit("nekromant")), 6, 10);
    // the dead round him: men of his own side, fallen already
    for y in [8, 12] {
        let m = bt.place(0, still(unit("pikiner")), 8, y);
        bt.units[m].hp = 1;
        bt.units[m].alive = false;
    }
    let g = bt.place(1, still(strazh()), 30, 10);
    bt.units[g].hp = 999;
    for _ in 0..3 {
        bt.step();
    }
    let raised: Vec<usize> = (0..bt.units.len()).filter(|&k| bt.units[k].alive && bt.units[k].t.has(Trait::Raised)).collect();
    assert!(!raised.is_empty(), "no one raised");
    assert!(bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Cast { kind: Cast::Raise, .. })));
    // he falls: they fall
    bt.units[n].hp = 1;
    let mut killer = still(strazh());
    killer.die = 99;
    killer.init = 30;
    bt.place(1, killer, 5, 10);
    bt.step();
    assert!(!bt.units[n].alive, "the Necromancer did not fall");
    assert!(raised.iter().all(|&k| !bt.units[k].alive), "the raised outlived him");
}

#[test]
fn the_master_calls_wolves_and_the_wolves_hunt() {
    let mut bt = Battle::new(5).with_log();
    bt.place(0, still(unit("khozyain")), 4, 10);
    let g = bt.place(1, still(strazh()), 30, 10);
    bt.units[g].hp = 999;
    for _ in 0..4 {
        bt.step();
    }
    let wolves = bt.units.iter().filter(|u| &*u.t.name == "Волк" && u.side == 0).count();
    assert!(wolves >= 2, "{wolves} wolves at his call");
}

#[test]
fn a_burning_beast_runs() {
    let mut ran = 0;
    for seed in 0..20 {
        let mut bt = Battle::new(seed).with_log();
        let w = bt.place(0, still(unit("volk")), 10, 10);
        bt.units[w].burn = 3;
        bt.units[w].hp = 99;
        bt.place(1, still(strazh()), 30, 10);
        bt.step();
        if bt.units[w].fleeing {
            ran += 1;
        }
    }
    assert!(ran > 0, "no burning wolf ran");
}
