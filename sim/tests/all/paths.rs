//! The leaders' paths (growth.ron, DEFENSE.md «Пути героев»): two paths of three steps for each leader, a step offered
//! once the one under it is taken; the third step — the path's summit — is a mechanic of its own, and each does what
//! its words say.

use sim::battle::{footprint, Battle, Cast, Event, LOOPHOLE_WALL};
use sim::data::*;
use sim::defense::{Defense, Order};
use sim::model::{Ability, Dmg, Template, Trait};
use sim::run::{Class, Run};

fn still(mut t: Template) -> Template {
    t.speed = 0;
    t
}

fn with(mut t: Template, x: Trait) -> Template {
    t.traits.push(x);
    t
}

/// A dummy that stands and takes blows: no attack, no armor, a lot of health.
fn dummy(mut t: Template) -> Template {
    t.speed = 0;
    t.armor = 0;
    t.hp = 999;
    t.traits.push(Trait::NoAttack);
    t
}

fn casts(bt: &Battle, u: usize, kind: Cast) -> usize {
    bt.log.as_ref().unwrap().iter().filter(|e| matches!(e, Event::Cast { u: a, kind: k, .. } if *a == u && *k == kind)).count()
}

fn summoned(bt: &Battle, side: u8) -> usize {
    bt.log.as_ref().unwrap().iter().filter(|e| matches!(e, Event::Summon { u } if bt.units[*u].side == side)).count()
}

fn leader_index(class: Class, key: &str) -> usize {
    class.leader_keys().iter().position(|k| *k == key).unwrap()
}

#[test]
fn each_leader_walks_two_paths_of_three_steps() {
    for class in [Class::Foundry, Class::Swarm] {
        for leader in 0..4 {
            let mut r = Run::new(class, leader, 1);
            let key = r.leader_key();
            let list = growth(key);
            assert_eq!(list.len(), 6, "{key}: not two paths of three");
            for p in 1..=2u8 {
                let mut steps: Vec<u8> = list.iter().filter(|g| g.path == p).map(|g| g.step).collect();
                steps.sort();
                assert_eq!(steps, vec![1, 2, 3], "{key}: path {p}");
            }
            for _ in 0..6 {
                let offer = r.growth_offer();
                let open = (1..=2u8).filter(|&p| list.iter().any(|g| g.path == p && !r.growth.contains(&g.key))).count();
                assert_eq!(offer.len(), open, "{key}: one step offered for each path not walked to its end");
                for k in &offer {
                    let g = growth_by_key(k).unwrap();
                    let under = list.iter().filter(|o| o.path == g.path && o.step < g.step).all(|o| r.growth.contains(&o.key));
                    assert!(under, "{key}: {k} offered before the steps under it");
                }
                r.grow(&offer[0]);
            }
            assert!(r.growth_offer().is_empty(), "{key}: all six taken, still offered");
        }
    }
}

/// Ярость машины: the Colossus below half his health shakes the ground every other round, not every sixth.
#[test]
fn the_furious_colossus_quakes_every_other_round() {
    let quakes = |fury: bool| {
        let mut bt = Battle::new(3).with_log();
        let mut c = still(otets_kolossa());
        c.hp = 1000;
        if fury {
            c.traits.push(Trait::Fury);
        }
        let l = bt.place(0, c, 10, 10);
        bt.units[l].hp = 400;
        bt.place(1, dummy(kopeyshchik()), 9, 11);
        for _ in 0..6 {
            bt.step();
        }
        casts(&bt, l, Cast::Quake)
    };
    let (calm, furious) = (quakes(false), quakes(true));
    assert!(calm <= 1, "{calm} quakes in 6 rounds without the fury");
    assert!(furious >= 3, "only {furious} quakes in 6 rounds with the fury");
}

/// Второе сердце: the blow that would break the Colossus leaves him half his health, once a battle, and he shakes
/// the ground at once; the next such blow breaks him.
#[test]
fn the_second_heart_beats_once() {
    let mut bt = Battle::new(5).with_log();
    let mut c = with(still(otets_kolossa()), Trait::SecondHeart);
    c.abilities.retain(|a| !matches!(a, Ability::Hurl { .. }));
    let l = bt.place(0, c, 10, 10);
    bt.units[l].hp = 1;
    let mut killer = still(unit("medved"));
    killer.die = 40;
    killer.bonus = 40;
    killer.hp = 999;
    killer.traits.retain(|t| !matches!(t, Trait::Fear { .. } | Trait::Rage | Trait::Wild));
    let k = bt.place(1, killer, 10 + footprint(otets_kolossa().size), 10);
    bt.step();
    assert!(bt.units[l].alive && bt.units[l].hearted, "the second heart did not beat");
    assert_eq!(bt.units[l].hp, bt.units[l].t.hp / 2, "not half his health back");
    bt.step();
    assert!(casts(&bt, l, Cast::Quake) >= 1, "no quake right after the heart (round 2 of a quake every 6)");
    bt.units[l].hp = 1;
    bt.units[k].stunned = false;
    for _ in 0..6 {
        if !bt.units[l].alive {
            break;
        }
        bt.units[k].stunned = false;
        bt.step();
    }
    assert!(!bt.units[l].alive, "the second heart beat twice");
}

/// Сеть на всю базу: the Inventor's net runs to the buildings of his side too.
#[test]
fn the_grid_takes_the_buildings_in() {
    let arcs = |grid: bool| {
        let mut bt = Battle::new(7).with_log();
        let mut inv = still(izobretatel());
        if grid {
            inv.traits.push(Trait::Grid);
        }
        bt.place(0, inv, 10, 10);
        let b = bt.place(0, building("stena").body.clone(), 14, 10);
        assert!(bt.units[b].t.has(Trait::Building));
        bt.place(1, dummy(kopeyshchik()), 30, 10);
        bt.step();
        bt.log.as_ref().unwrap().iter().filter(|e| matches!(e, Event::Arc { a, b: c } if *a == b || *c == b)).count()
    };
    assert_eq!(arcs(false), 0, "a building in the net without the grid");
    assert!(arcs(true) > 0, "the grid took no building in");
}

/// Прототип: the Inventor's augment reaches every golem of his on the field, not only those beside him.
#[test]
fn the_prototype_augments_the_far_golems() {
    let far = |proto: bool| {
        let mut bt = Battle::new(9).with_log();
        let mut inv = still(izobretatel());
        if proto {
            inv.traits.push(Trait::Prototype);
        }
        bt.place(0, inv, 2, 10);
        let mut g = still(strazh());
        g.abilities.push(Ability::Bolt { every: 3, die: 6, bonus: 0, dmg: Dmg::Blunt, range: 3 });
        let g = bt.place(0, g, 14, 10);
        bt.place(1, dummy(kopeyshchik()), 40, 10);
        bt.step();
        bt.units[g].augmented
    };
    assert!(!far(false), "a golem 12 cells off augmented without the prototype");
    assert!(far(true), "the prototype did not reach the far golem");
}

/// Мясорубка: the Maniac's kill — the next round he goes first and strikes twice.
#[test]
fn the_meat_grinder_strikes_twice_after_a_kill() {
    let mut bt = Battle::new(11).with_log();
    let mut m = with(still(manyak()), Trait::Frenzy);
    m.abilities.clear();
    m.traits.retain(|t| !matches!(t, Trait::Fear { .. }));
    m.die = 40;
    m.bonus = 40;
    m.hp = 999;
    let l = bt.place(0, m, 10, 10);
    let f = footprint(manyak().size);
    let weak = bt.place(1, dummy(kopeyshchik()), 10 + f, 10);
    bt.units[weak].hp = 1;
    let next = bt.place(1, dummy(kopeyshchik()), 10 - 1, 10);
    bt.step();
    assert!(!bt.units[weak].alive, "the first did not fall");
    assert_eq!(bt.units[l].frenzy, 2, "no frenzy after the kill");
    let before = bt.log.as_ref().unwrap().len();
    bt.units[next].hp = 999;
    bt.step();
    let blows = bt.log.as_ref().unwrap()[before..].iter().filter(|e| matches!(e, Event::Hit { a, .. } if *a == l)).count();
    assert!(blows >= 2, "only {blows} blows in the frenzied round");
}

/// Кладка в падали: an enemy falling within 2 cells of the Mother lets out her larva; farther, nothing.
#[test]
fn the_carrion_brood_hatches_from_the_fallen() {
    let larvae = |dx: i32| {
        let mut bt = Battle::new(13).with_log();
        let mut m = with(still(matka()), Trait::CarrionBrood);
        m.abilities.clear();
        bt.place(0, m, 10, 10);
        let e = bt.place(1, dummy(kopeyshchik()), 10 + footprint(matka().size) + dx, 10);
        bt.hurt(e, 10_000, Dmg::Blunt);
        summoned(&bt, 0)
    };
    assert_eq!(larvae(0), 1, "no larva from the enemy fallen beside her");
    assert_eq!(larvae(6), 0, "a larva from one fallen far off");
}

/// Бездна: the Devourer swallows the big ones too — a bear — but never a boss.
#[test]
fn the_abyss_swallows_a_bear_not_a_boss() {
    let swallowed = |abyss: bool, boss: bool| {
        let mut bt = Battle::new(15).with_log();
        let mut d = still(pozhiratel());
        d.hp = 999;
        if abyss {
            d.traits.push(Trait::Abyss);
        }
        let i = bt.place(0, d, 10, 10);
        let mut bear = dummy(unit("medved"));
        if boss {
            bear.traits.push(Trait::Boss);
        }
        let b = bt.place(1, bear, 10 + footprint(pozhiratel().size), 10);
        for _ in 0..6 {
            bt.step();
        }
        bt.units[i].belly == Some(b) || bt.units[b].inside == Some(i)
    };
    assert!(!swallowed(false, false), "a bear swallowed without the abyss");
    assert!(swallowed(true, false), "the abyss did not swallow the bear");
    assert!(!swallowed(true, true), "the abyss swallowed a boss");
}

/// Выводок из брюха: a meal digested — two larvae out of the Devourer.
#[test]
fn the_belly_brood_spits_larvae() {
    let larvae = |brood: bool| {
        let mut bt = Battle::new(17).with_log();
        let mut d = still(pozhiratel());
        d.hp = 999;
        if brood {
            d.traits.push(Trait::BellyBrood);
        }
        let i = bt.place(0, d, 10, 10);
        let prey = bt.place(1, dummy(kopeyshchik()), 10 + footprint(pozhiratel().size), 10);
        bt.place(1, dummy(kopeyshchik()), 40, 10);
        for _ in 0..8 {
            bt.step();
            // swallowed whole: digested in a round
            if bt.units[i].belly == Some(prey) {
                bt.units[prey].hp = bt.units[prey].hp.min(1);
            }
        }
        assert!(!bt.units[prey].alive, "the prey not eaten");
        summoned(&bt, 0)
    };
    assert_eq!(larvae(false), 0);
    assert_eq!(larvae(true), 2, "not two larvae out of the belly");
}

/// Мор: an enemy the Plague's side has infected, falling, infects the enemies beside it.
#[test]
fn pestilence_spreads_from_the_fallen() {
    let caught = |pest: bool| {
        let mut bt = Battle::new(19).with_log();
        let mut p = still(kukushka());
        if pest {
            p.traits.push(Trait::Pestilence);
        }
        bt.place(0, p, 2, 2);
        let a = bt.place(1, dummy(kopeyshchik()), 30, 10);
        let b = bt.place(1, dummy(kopeyshchik()), 31, 10);
        assert!(bt.infect(a, 0));
        bt.hurt(a, 10_000, Dmg::Blunt);
        bt.units[b].infected.is_some()
    };
    assert!(!caught(false), "the sickness spread without the pestilence");
    assert!(caught(true), "the pestilence did not spread");
}

/// Перерождение: the Plague's cocoon lets out three larvae.
#[test]
fn rebirth_lets_larvae_out_of_the_cocoon() {
    let larvae = |rebirth: bool| {
        let mut bt = Battle::new(21).with_log();
        let mut p = with(still(kukushka()), Trait::Cocoon);
        if rebirth {
            p.traits.push(Trait::Rebirth);
        }
        let l = bt.place(0, p, 10, 10);
        bt.units[l].hp = 1;
        let mut killer = still(unit("medved"));
        killer.die = 40;
        killer.bonus = 40;
        killer.hp = 999;
        bt.place(1, killer, 10 + footprint(kukushka().size), 10);
        bt.step();
        assert!(bt.units[l].alive, "no cocoon");
        summoned(&bt, 0)
    };
    assert_eq!(larvae(true), larvae(false) + 3, "not three larvae out of the cocoon");
}

/// Захват: the Hive Mind takes the strongest enemy within reach — never a boss; the one taken fights for the swarm,
/// is not counted against its limit, and is gone with the battle.
#[test]
fn the_capture_turns_an_enemy_and_melts_with_the_battle() {
    let mut bt = Battle::new(23).with_log();
    let mut m = still(razum());
    m.abilities = vec![Ability::Capture { every: 1 }];
    m.hp = 999;
    bt.place(0, m, 10, 10);
    let mut boss = dummy(unit("medved"));
    boss.traits.push(Trait::Boss);
    let boss = bt.place(1, boss, 13, 14);
    let e = bt.place(1, dummy(kopeyshchik()), 13, 10);
    let points = bt.points_of(0);
    bt.step();
    assert!(!bt.units[e].alive && !bt.units[e].on_field, "the enemy still stands for its side");
    assert!(bt.units[boss].alive && bt.units[boss].side == 1, "a boss taken");
    let thrall = bt.units.iter().position(|u| u.side == 0 && u.alive && u.t.has(Trait::Thrall)).expect("no one taken");
    assert_eq!(bt.units[thrall].t.name, bt.units[e].t.name);
    assert_eq!(bt.points_of(0), points, "the one taken counted against the swarm's limit");
    bt.melt_ghosts();
    assert!(!bt.units[thrall].alive, "the one taken stayed past the battle");
}

/// Бойницы: the Architect's walls shoot.
#[test]
fn the_loopholes_make_the_walls_shoot() {
    let walls = |loop_: bool| {
        let mut a = start_zodchiy();
        if loop_ {
            let l = a.iter().position(|t| t.has(Trait::Leader)).unwrap();
            a[l].traits.push(Trait::Loopholes);
        }
        let mut bt = Battle::new(25).with_log();
        bt.add_armies(&a, &swarm_start());
        bt.step();
        bt.units.iter().filter(|u| u.side == 0 && u.alive && u.t.has(Trait::Wall)).map(|u| (u.t.has(Trait::NoAttack), u.t.range)).collect::<Vec<_>>()
    };
    let (plain, shooting) = (walls(false), walls(true));
    assert!(!plain.is_empty() && plain.iter().all(|w| w.0), "the plain walls shoot");
    assert!(!shooting.is_empty() && shooting.iter().all(|w| !w.0 && w.1 == LOOPHOLE_WALL), "the walls with loopholes do not shoot: {shooting:?}");
}

/// A defense, its leader grown along a path up to `key` (the steps under it taken first).
fn grown(class: Class, leader: &str, seed: u64, key: &str) -> Defense {
    let mut d = Defense::new(class, leader_index(class, leader), seed);
    let g = growth_by_key(key).unwrap();
    let mut steps: Vec<_> = growth(leader).iter().filter(|o| o.path == g.path && o.step <= g.step).collect();
    steps.sort_by_key(|o| o.step);
    for s in steps {
        d.growth = vec![s.key.clone()];
        assert!(d.order(Order::Grow { key: s.key.clone() }), "{} not grown", s.key);
    }
    d
}

fn free(d: &Defense, key: &str) -> (i32, i32) {
    (0..sim::battle::ZONE).flat_map(|x| (0..30).map(move |y| (x, y))).find(|&(x, y)| d.can_build(key, x, y)).expect("room")
}

/// Это должно работать!: a fallen building of the Maniac's base bursts into parts over the enemies round it.
#[test]
fn the_junk_bursts_over_the_enemies() {
    let hurt = |junk: bool| {
        let mut d = if junk { grown(Class::Foundry, "manyak", 31, "maniac_junk") } else { Defense::new(Class::Foundry, leader_index(Class::Foundry, "manyak"), 31) };
        d.next_wave = u32::MAX;
        d.run.money = 1000;
        let (x, y) = free(&d, "stena");
        assert!(d.order(Order::Build { key: "stena".into(), x, y }));
        let u = d.buildings.last().unwrap().unit;
        let f = d.bt.units[u].fp();
        let e = d.bt.place(1, dummy(kopeyshchik()), x + f, y);
        d.bt.hurt(u, 100_000, Dmg::Blunt);
        d.step();
        999 - d.bt.units[e].hp
    };
    let (plain, junk) = (hurt(false), hurt(true));
    assert!(junk > plain, "the fallen building burst over no one: {junk} against {plain}");
}

/// Артель мастеров: a wave broken, each mason standing builds a ruin of the base again for nothing.
#[test]
fn the_guild_builds_the_ruins_again() {
    let restored = |guild: bool| {
        let mut d = grown(Class::Foundry, "zodchiy", 33, if guild { "builder_guild" } else { "builder_mason" });
        d.run.money = 1000;
        let (x, y) = free(&d, "stena");
        assert!(d.order(Order::Build { key: "stena".into(), x, y }));
        let b = d.buildings.len() - 1;
        let u = d.buildings[b].unit;
        d.bt.hurt(u, 100_000, Dmg::Blunt);
        d.step();
        assert!(d.buildings[b].ruined);
        while d.broken < 1 && !d.over {
            // one wave, now, and no other till it is broken
            d.next_wave = if d.wave == 0 { d.next_wave.min(d.bt.round + 1) } else { u32::MAX };
            d.step();
        }
        d.stats.restored
    };
    assert_eq!(restored(false), 0);
    assert!(restored(true) >= 1, "the guild built nothing again");
}

/// Матка не умирает: once a battle the fallen Mother comes out again at once, with half her health.
#[test]
fn the_mother_comes_out_again_at_once() {
    let mut d = grown(Class::Swarm, "matka", 35, "matka_reborn");
    d.next_wave = u32::MAX;
    let lead = |d: &Defense| d.bt.units.iter().position(|u| u.side == 0 && u.present() && u.t.has(Trait::Leader));
    let m = lead(&d).expect("the Mother on the field");
    d.bt.hurt(m, 100_000, Dmg::Blunt);
    d.step();
    let again = lead(&d).expect("the Mother not out again");
    assert_ne!(again, m);
    assert_eq!(d.bt.units[again].hp, d.bt.units[again].t.hp / 2, "not half her health");
    d.bt.hurt(again, 100_000, Dmg::Blunt);
    d.step();
    assert!(lead(&d).is_none(), "out again twice in one battle");
}

/// Пси-купол: the Hive Mind's spire holds the dome — the one standing takes it up at once, one built again has it.
#[test]
fn the_dome_goes_up_over_the_spire() {
    let mut d = Defense::new(Class::Swarm, leader_index(Class::Swarm, "razum"), 37);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = free(&d, "psi");
    assert!(d.order(Order::Build { key: "psi".into(), x, y }));
    let b = d.buildings.len() - 1;
    let spire = d.buildings[b].unit;
    assert!(!d.bt.units[spire].t.has(Trait::Dome));
    for s in ["mind_will", "mind_shell", "mind_dome"] {
        d.growth = vec![s.into()];
        assert!(d.order(Order::Grow { key: s.into() }));
    }
    assert!(d.bt.units[spire].t.has(Trait::Dome), "the standing spire took no dome");
    d.bt.hurt(spire, 100_000, Dmg::Blunt);
    d.step();
    assert!(d.buildings[b].ruined);
    assert!(d.order(Order::Restore { b }));
    let again = d.buildings[b].unit;
    assert_ne!(again, spire);
    assert!(d.bt.units[again].t.has(Trait::Dome), "the spire built again has no dome");
}

/// Мёртвое гниёт: the dead take no sickness — but the Plague's, while she stands; and the sickness on them runs to no
/// one (the dead do not breathe), while on the living it runs on.
#[test]
fn the_plague_rots_the_dead_who_pass_it_to_no_one() {
    // the dead: not without the Plague, yes while she stands
    let mut bt = Battle::new(23);
    let bones = bt.place(1, dummy(unit("skelet")), 30, 10);
    assert!(!bt.infect(bones, 0), "the dead sick with no Plague");
    let p = bt.place(0, still(kukushka()), 2, 2);
    bt.place(0, dummy(rabochaya()), 2, 14);
    bt.step();
    assert!(bt.infect(bones, 0), "the Plague's sickness did not take the dead");
    bt.hurt(p, 10_000, Dmg::Blunt);
    bt.step();
    let more = bt.place(1, dummy(unit("skelet")), 30, 14);
    assert!(!bt.infect(more, 0), "the dead sick with the Plague fallen");
    // a sick dead one beside the dead and the living passes it to no one; a sick living one does
    let spread = |dead: bool| {
        let mut bt = Battle::new(29).with_log();
        bt.place(0, dummy(kukushka()), 2, 2);
        let body = |d: bool| if d { dummy(unit("skelet")) } else { dummy(kopeyshchik()) };
        let c = bt.place(1, body(dead), 30, 10);
        for (x, y, d) in [(31, 10, true), (29, 10, false), (30, 11, true), (30, 9, false)] {
            bt.place(1, body(d), x, y);
        }
        bt.step();
        assert!(bt.infect(c, 0));
        for _ in 0..12 {
            bt.step();
        }
        // passed on by the sick one itself (her spit every fourth round aside)
        casts(&bt, c, Cast::Contagion)
    };
    assert_eq!(spread(true), 0, "the dead passed the sickness on");
    assert!(spread(false) > 0, "the living did not pass it on");
}
