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
    // a boss is its faction's boss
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

// ---- each fighter's own habits (CONCEPT.md, «Враги»: умения)

/// Damage `target` took from blows in `rounds` rounds.
fn taken(bt: &mut Battle, target: usize, rounds: u32) -> i32 {
    for _ in 0..rounds {
        bt.step();
    }
    bt.log.as_ref().unwrap().iter().filter_map(|e| if let Event::Hit { t, dmg, .. } = *e { (t == target).then_some(dmg) } else { None }).sum()
}

/// An unkillable target that does nothing back.
fn dummy(mut t: Template) -> Template {
    t.speed = 0;
    t.hp = 9999;
    t.traits.push(Trait::NoAttack);
    t
}

#[test]
fn shields_side_by_side_make_a_wall() {
    let mut bt = Battle::new(1);
    let a = bt.place(0, still(unit("shchitonosets")), 10, 10);
    // a blunt blow: plate halves blades and points, which would round the armor's points away
    let lone = bt.calc(a, 10, Dmg::Blunt, false);
    bt.place(0, still(unit("shchitonosets")), 10, 11);
    let one = bt.calc(a, 10, Dmg::Blunt, false);
    bt.place(0, still(unit("shchitonosets")), 10, 9);
    bt.place(0, still(unit("shchitonosets")), 9, 10);
    let three = bt.calc(a, 10, Dmg::Blunt, false);
    assert!(one < lone, "a neighbour's shield did not help: {lone} → {one}");
    assert_eq!(lone - three, 2 * (lone - one), "the wall gives more than +2");
}

#[test]
fn pikes_go_for_giants() {
    let dealt = |size: u32| {
        let mut bt = Battle::new(3).with_log();
        bt.place(0, still(unit("pikiner")), 10, 10);
        let mut t = dummy(strazh());
        t.size = size;
        t.armor = 0;
        let g = bt.place(1, t, 11, 10);
        taken(&mut bt, g, 40)
    };
    // a leader of size 4 is no giant yet: one cell, as a man
    let (small, four, big) = (dealt(3), dealt(4), dealt(5));
    assert!(big > small * 5 / 4, "a pike at a giant {big} vs a man {small}");
    assert!(four < small * 5 / 4, "a pike at size 4 {four} vs a man {small}");
}

#[test]
fn a_crossbowman_reloads_behind_its_pavise() {
    let shot = |pavise: bool| {
        let mut bt = Battle::new(7).with_log();
        let mut x = dummy(unit("arbaletchik"));
        if !pavise {
            x.traits.retain(|t| *t != Trait::Pavise);
        }
        x.armor = 0;
        let xi = bt.place(0, x, 4, 10);
        // a shooter that does not reload: it shoots every round, the pavise is up every second
        let mut gun = still(unit("arbaletchik"));
        gun.traits.retain(|t| *t != Trait::Reload);
        bt.place(1, gun, 9, 10);
        taken(&mut bt, xi, 40)
    };
    let (open, behind) = (shot(false), shot(true));
    assert!(behind < open, "the pavise stopped nothing: {open} → {behind}");
}

#[test]
fn a_fallen_chaplain_heals_and_hardens_his_own() {
    let mut bt = Battle::new(2).with_log();
    // his faith (Живучий) would hold him up through the first fatal blow; here he falls at once
    let mut chaplain = still(unit("kapellan"));
    chaplain.traits.retain(|t| *t != Trait::Stubborn);
    let c = bt.place(0, chaplain, 10, 10);
    let p = bt.place(0, still(unit("pikiner")), 10, 12);
    bt.units[p].hp = 3;
    bt.units[c].hp = 1;
    let mut killer = still(strazh());
    killer.die = 99;
    killer.init = 30;
    bt.place(1, killer, 11, 10);
    for _ in 0..3 {
        bt.step();
        if !bt.units[c].alive {
            break;
        }
    }
    assert!(!bt.units[c].alive, "the chaplain did not fall");
    assert_eq!(bt.units[p].zeal, 1, "his own took no heart");
    assert!(bt.units[p].hp >= 6, "his own were not healed: {}", bt.units[p].hp);
    assert!(bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Cast { kind: Cast::Martyr, .. })));
}

#[test]
fn shots_go_through_bones_and_blades_through_a_shroud() {
    // Пустые рёбра: a shot at a skeleton does half
    let at = |key: &str, keep: bool, melee: bool| {
        let mut bt = Battle::new(5).with_log();
        let mut t = dummy(unit(key));
        if !keep {
            t.traits.retain(|x| !matches!(x, Trait::Hollow | Trait::Incorporeal));
        }
        t.armor = 0;
        let ti = bt.place(0, t, 10, 10);
        if melee {
            bt.place(1, still(unit("pikiner")), 11, 10);
        } else {
            bt.place(1, still(unit("arbaletchik")), 15, 10);
        }
        taken(&mut bt, ti, 30)
    };
    assert!(at("skelet", true, false) * 3 < at("skelet", false, false) * 2, "shots at bones are not weaker");
    assert!(at("plakalshchitsa", true, true) * 3 < at("plakalshchitsa", false, true) * 2, "blades at a shroud are not weaker");
}

#[test]
fn the_wight_drains_what_it_takes() {
    let mut bt = Battle::new(3).with_log();
    let w = bt.place(0, still(unit("kurgannik")), 10, 10);
    bt.units[w].hp = 5;
    let mut prey = dummy(unit("pikiner"));
    prey.armor = 0;
    bt.place(1, prey, 11, 10);
    for _ in 0..3 {
        bt.step();
    }
    assert!(bt.units[w].hp > 5, "the wight mended nothing");
    assert!(bt.log.as_ref().unwrap().iter().any(|e| matches!(*e, Event::Heal { u, t, .. } if u == w && t == w)));
}

#[test]
fn the_necromancer_hides_behind_bones() {
    let mut bt = Battle::new(4).with_log();
    let n = bt.place(0, dummy(unit("nekromant")), 10, 10);
    let s = bt.place(0, dummy(unit("skelet")), 10, 11);
    bt.place(1, still(unit("pikiner")), 11, 10);
    for _ in 0..4 {
        bt.step();
    }
    let log = bt.log.as_ref().unwrap();
    assert!(!log.iter().any(|e| matches!(*e, Event::Hit { t, dmg, .. } if t == n && dmg > 0)), "a blow reached the Necromancer");
    assert!(log.iter().any(|e| matches!(*e, Event::Hit { t, .. } if t == s)), "the skeleton took nothing");
}

#[test]
fn wolves_hamstring_crows_peck_and_roots_hold() {
    // a wolf's bite that gets through holds the bitten in place
    let mut bt = Battle::new(6);
    bt.place(0, still(unit("volk")), 10, 10);
    let mut prey = dummy(osob());
    prey.armor = 0;
    let p = bt.place(1, prey, 11, 10);
    for _ in 0..3 {
        bt.step();
    }
    assert!(bt.units[p].glued_until > 0, "the bitten one walks free");
    // a crow's peck blinds, one time in three
    let mut bt = Battle::new(6);
    bt.place(0, still(unit("voronyo")), 10, 10);
    let mut prey = dummy(osob());
    prey.armor = 0;
    let p = bt.place(1, prey, 11, 10);
    for _ in 0..12 {
        bt.step();
    }
    assert!(bt.units[p].blind_until > 0, "no eye pecked out in 12 rounds");
    // every third round the roots hold the enemies within 2 cells of the Master of the Thicket
    let mut bt = Battle::new(6).with_log();
    bt.place(0, dummy(unit("khozyain")), 10, 10);
    let far = bt.place(1, dummy(strazh()), 13, 10);
    for _ in 0..3 {
        bt.step();
    }
    assert!(bt.units[far].glued_until >= 3, "the roots held no one");
    assert!(bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Cast { kind: Cast::Roots, .. })));
}

#[test]
fn a_wounded_beast_rages_and_a_ghoul_smells_blood() {
    let dealt = |key: &str, hurt_self: bool, hurt_prey: bool| {
        let mut bt = Battle::new(9).with_log();
        let a = bt.place(0, still(unit(key)), 10, 10);
        if hurt_self {
            bt.units[a].hp = 1;
            bt.units[a].t.traits.push(Trait::Mindless);
        }
        let mut t = dummy(strazh());
        t.armor = 0;
        let g = bt.place(1, t, 11, 10);
        if hurt_prey {
            bt.units[g].hp = 2000;
            bt.units[g].t.hp = 9999;
        }
        taken(&mut bt, g, 30)
    };
    assert!(dealt("vepr", true, false) > dealt("vepr", false, false) * 6 / 5, "a wounded boar does not rage");
    assert!(dealt("upyr", false, true) > dealt("upyr", false, false) * 6 / 5, "a ghoul does not go for the wounded");
}

/// Зов стаи: the Master of the Thicket calls two wolves in behind the enemy every fourth round — four of them alive
/// at most, the next ones as those fall (a boss no one breaks does not pour them onto the core without end).
#[test]
fn the_masters_call_keeps_four_wolves_at_most() {
    let mut bt = Battle::new(5);
    let host = bt.place(1, dummy(unit("khozyain")), 30, 10);
    // what it calls them behind: a wall of bodies that strike no one and cannot be hurt
    for y in 4..16 {
        bt.place(0, dummy(unit("strazh")), 4, y);
    }
    let mut most = 0;
    let mut called = 0;
    for _ in 0..40 {
        bt.step();
        let pack = bt.units.iter().filter(|u| u.called_by == Some(host) && u.alive).count();
        most = most.max(pack);
        called = called.max(bt.units.iter().filter(|u| u.called_by == Some(host)).count());
    }
    assert!(called >= 4, "it called {called}");
    assert!(most <= sim::battle::CALLED, "{most} of its wolves alive at once");
}
