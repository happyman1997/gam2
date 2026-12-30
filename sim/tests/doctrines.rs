//! The swarm's mutations (doctrines): each changes how the whole swarm fights, and each has its price.

use sim::battle::Battle;
use sim::data::*;
use sim::model::{mitigate, Dmg, Template, Trait};
use sim::battle::{MIMIC_SHELL, MIMIC_SHOCK};
use sim::Event;

fn with(t: Template, tr: Trait) -> Template {
    t.with_trait(tr)
}

fn hits_by(bt: &Battle, a: usize) -> usize {
    bt.log.as_ref().unwrap().iter().filter(|e| matches!(e, Event::Hit { a: x, .. } if *x == a)).count()
}

/// Мошкара: every third fallen body turns into a midge cloud; a cloud is no army — a side of clouds alone has lost;
/// it thins out after two rounds.
#[test]
fn midges_rise_from_the_fallen() {
    let mut bt = Battle::new(3).with_log();
    bt.add_armies(&many(with(rabochaya(), Trait::Midges), 3), &[strazh()]);
    let o = bt.run();
    let cloud = bt.units.iter().position(|u| u.t.has(Trait::Cloud));
    assert!(cloud.is_some(), "the fallen body left no cloud");
    assert_eq!(o.winner, Some(1), "the cloud alone held the field");
    // a cloud standing alone thins out
    let mut bt = Battle::new(1);
    let c = bt.place(0, unit("moshkara"), 2, 2);
    bt.place(0, strazh(), 2, 20);
    bt.place(1, strazh(), 33, 20);
    for _ in 0..5 {
        bt.step();
    }
    assert!(!bt.units[c].alive, "the cloud is still there after five rounds");
}

/// The cloud stings past any armor, and a shooter it stands on sees nothing to shoot.
#[test]
fn a_cloud_stings_through_armor_and_blinds() {
    let mut bt = Battle::new(2).with_log();
    let g = bt.place(1, strazh(), 10, 10);
    let c = bt.place(0, unit("moshkara"), 9, 10);
    bt.place(0, strazh(), 2, 25); // the army the cloud belongs to (a cloud alone has lost)
    bt.step();
    let stung = bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Hit { a, t, dmg } if *a == c && *t == g && *dmg > 0));
    assert!(stung, "the cloud did not get through the Guard's armor");
    // a sage with a cloud on it: no spell at the worker in its range
    let mut bt = Battle::new(2).with_log();
    let m = bt.place(1, mudrets(), 10, 10);
    bt.place(0, unit("moshkara"), 9, 10);
    bt.place(0, rabochaya(), 7, 14);
    for _ in 0..2 {
        bt.step();
    }
    assert_eq!(hits_by(&bt, m), 0, "the sage shot through the cloud");
    // fire burns a cloud threefold
    let c = unit("moshkara");
    assert_eq!(mitigate(1, Dmg::Fire, &c, 0, false, false), 3);
}

/// Паутина: on its spinning round a body spins instead of striking; the enemy in the web spends two actions tearing
/// free; fire runs along the web onto the spinners.
#[test]
fn the_web_holds_and_burns() {
    let mut bt = Battle::new(4).with_log();
    let g = bt.place(1, strazh(), 10, 10);
    let w = bt.place(0, with(rabochaya(), Trait::Spinner), 9, 10);
    bt.step(); // round 1: the worker spins, the Guard, stuck, struggles
    assert_eq!(hits_by(&bt, w), 0, "the spinner struck on its spinning round");
    assert_eq!(hits_by(&bt, g), 0, "the Guard struck from the web");
    bt.step(); // round 2: the Guard tears free
    assert_eq!(hits_by(&bt, g), 0, "the Guard struck while tearing free");
    bt.step(); // round 3: free
    assert!(hits_by(&bt, g) > 0, "the Guard stayed stuck after tearing free");
    // a clump of spinners at a forge: the forge's heat sets one alight, the web carries it to the others
    let mut bt = Battle::new(4);
    bt.place(1, gorn(), 10, 10);
    let ws: Vec<usize> = (0..6).map(|k| bt.place(0, with(rabochaya(), Trait::Spinner), 8, 9 + k / 2)).collect();
    bt.step();
    let burning = ws.iter().filter(|&&k| bt.units[k].burn > 0 || !bt.units[k].alive).count();
    assert!(burning >= 3, "the fire did not run along the web: {burning} of {}", ws.len());
}

/// Медовые соты: a wounded body next to its own mends two a round; a fallen one floods the cells round it with honey, and an
/// enemy blow from the honey lands weaker.
#[test]
fn honey_mends_and_floods() {
    let mut bt = Battle::new(6);
    let a = bt.place(0, with(soldat(), Trait::Honey), 2, 10);
    let b = bt.place(0, with(soldat(), Trait::Honey), 3, 10);
    bt.place(1, strazh(), 33, 10);
    bt.units[a].hp -= 5;
    bt.units[a].glued_until = 9;
    bt.units[b].glued_until = 9;
    bt.step();
    assert_eq!(bt.units[a].hp, bt.units[a].t.hp - 3, "no mending next to its own");
    // a fallen honey body floods its cells and the cells round them
    let mut bt = Battle::new(6);
    bt.add_armies(&many(with(rabochaya(), Trait::Honey), 12), &[strazh()]);
    bt.run();
    assert!(bt.honey().contains(&0), "the fallen left no honey");
    let _ = b;
}

/// Почкование: the first wound splits a body — a bud with half the health left; neither buds again.
#[test]
fn budding_splits_once() {
    let mut buds = 0;
    for seed in 0..6 {
        let mut bt = Battle::new(seed).with_log();
        bt.add_armies(&many(with(soldat(), Trait::Buds), 10), &[kamenshchik(), kamenshchik()]);
        bt.run();
        let born: Vec<usize> = bt.units.iter().filter(|u| u.side == 0 && u.src.is_none()).map(|u| u.id).collect();
        for &b in &born {
            assert!(!bt.units[b].t.has(Trait::Buds), "a bud that can bud again");
        }
        buds += born.len();
        assert!(born.len() <= 10, "a body budded more than once");
    }
    assert!(buds > 0, "no body ever budded");
}

/// Крылатый рой: a flyer in a cell of small ones is not trampled with them — the big blow takes only its target.
#[test]
fn flyers_are_not_trampled() {
    for flyer in [false, true] {
        let mut bt = Battle::new(8).with_log();
        let g = bt.place(1, otets_kolossa(), 10, 10);
        let w = if flyer { with(rabochaya(), Trait::Flyer) } else { rabochaya() };
        let ws: Vec<usize> = (0..4).map(|_| bt.place(0, w.clone(), 9, 10)).collect();
        bt.step();
        let hit = ws.iter().filter(|&&k| bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Hit { a, t, .. } if *a == g && *t == k))).count();
        if flyer {
            assert!(hit <= 1, "the colossus trampled {hit} flyers at once");
        } else {
            assert!(hit > 1, "the colossus did not trample the cell");
        }
    }
}

/// Стрекот: every second round an enemy with four chirring bodies beside it — a machine too — loses its blow.
#[test]
fn the_chirr_shakes_the_surrounded() {
    let mut bt = Battle::new(5).with_log();
    let g = bt.place(1, strazh(), 10, 10);
    for (x, y) in [(9, 10), (9, 11), (12, 10), (12, 11)] {
        let k = bt.place(0, with(soldat(), Trait::Chirr), x, y);
        bt.units[k].hp = 999; // they must outlive the Guard's blows
        bt.units[k].t.hp = 999;
    }
    bt.step();
    let before = hits_by(&bt, g);
    assert!(before > 0, "the Guard never struck");
    bt.step(); // round 2: it shakes
    assert_eq!(hits_by(&bt, g), before, "the Guard struck through the chirr");
    bt.step(); // round 3: free of it
    assert!(hits_by(&bt, g) > before, "the Guard stayed shaken");
}

/// Мимикрия: a mimic swarm takes up the weapon of a machine it breaks or sees fall — a Sage's lightning, a Guard's shell.
#[test]
fn mimics_take_up_the_fallen_machines_weapons() {
    let mut bt = Battle::new(3).with_log();
    let m = bt.place(1, mudrets(), 10, 10);
    let g = bt.place(1, strazh(), 10, 20);
    let w = bt.place(0, with(soldat(), Trait::Mimic), 8, 10);
    bt.place(0, with(rabochaya(), Trait::Mimic), 2, 25);
    assert_eq!(bt.mimicry(0), 0);
    bt.units[m].hp = 1;
    for _ in 0..4 {
        bt.step();
        if !bt.units[m].alive {
            break;
        }
    }
    assert!(!bt.units[m].alive, "the sage did not fall");
    assert_ne!(bt.mimicry(0) & MIMIC_SHOCK, 0, "the swarm did not take up the lightning");
    // its next blows are lightning: the hits on the Guard are a Sage's, +50 % on metal
    let shocked = mitigate(4, Dmg::Shock, &bt.units[g].t, 0, false, false);
    assert!(shocked > mitigate(4, Dmg::Pierce, &bt.units[g].t, 0, false, false));
    let _ = w;
    assert_eq!(bt.mimicry(0) & MIMIC_SHELL, 0, "a shell taken from no Guard");
    // one weapon at a time: a Guard broken next, the lightning gives way to its shell
    bt.units[g].hp = 1;
    bt.units[g].t.hp = 100;
    let k = bt.place(0, with(soldat(), Trait::Mimic), 9, 20);
    let _ = k;
    for _ in 0..4 {
        bt.step();
        if bt.units[g].hp * 2 < bt.units[g].t.hp && bt.mimicry(0) & MIMIC_SHELL != 0 {
            break;
        }
    }
    assert_eq!(bt.mimicry(0), MIMIC_SHELL, "the lightning stayed beside the shell");
}

/// Кукловод: an infected machine that falls rises for the swarm for two rounds; then it falls apart, and larvae come
/// out of it; the puppet is no army.
#[test]
fn the_puppeteer_raises_the_fallen_machine() {
    let mut bt = Battle::new(6).with_log();
    let g = bt.place(1, strazh(), 10, 10);
    bt.place(1, strazh(), 30, 25);
    bt.place(0, with(soldat(), Trait::Puppeteer), 2, 25);
    bt.units[g].infected = Some(0);
    bt.units[g].hp = 1;
    bt.units[g].t.hp = 100;
    let n0 = bt.units.len();
    // the hit that kills it: let a puppeteer bite it to death
    let b = bt.place(0, with(soldat(), Trait::Puppeteer), 9, 10);
    let _ = b;
    for _ in 0..3 {
        bt.step();
        if !bt.units[g].alive {
            break;
        }
    }
    assert!(!bt.units[g].alive, "the Guard did not fall");
    let puppet = (n0..bt.units.len()).find(|&k| bt.units[k].t.has(Trait::Puppet)).expect("no puppet rose");
    assert_eq!(bt.units[puppet].side, 0);
    assert!(!bt.units[puppet].t.is_army());
    for _ in 0..4 {
        bt.step();
    }
    assert!(!bt.units[puppet].alive, "the puppet did not fall apart");
    let larvae = bt.units.iter().filter(|u| u.side == 0 && u.t.name == "Личинка").count();
    assert!(larvae >= 2, "no larvae came out of the hull");
}

/// A puppet held by Крепкие нити fights to the end of its battle, not past it: the defense's wave broken, it falls
/// apart (kept, the late waves' hulls, a rank up and up, piled into an army past any limit).
#[test]
fn a_puppet_lasts_its_battle_only() {
    let mut bt = Battle::new(6).endless();
    let p = bt.place(0, with(strazh(), Trait::Puppet), 10, 10);
    let own = bt.place(0, soldat(), 4, 10);
    bt.melt_ghosts();
    assert!(!bt.units[p].present(), "the puppet stays past its battle");
    assert!(bt.units[own].present(), "a body of the swarm's own went too");
}

/// Мираж: every second body gets a ghost twin as the battle begins; a ghost strikes no one and melts at the first blow.
#[test]
fn the_mirage_takes_the_blows() {
    let mut bt = Battle::new(2).with_log();
    bt.add_armies(&many(with(soldat(), Trait::Mirage), 9), &[strazh()]);
    bt.step();
    let ghosts: Vec<usize> = (0..bt.units.len()).filter(|&k| bt.units[k].t.has(Trait::Ghost)).collect();
    assert_eq!(ghosts.len(), 5, "every second body gets a ghost");
    while bt.step().is_none() {}
    for &k in &ghosts {
        assert_eq!(hits_by(&bt, k), 0, "a ghost struck");
    }
    let melted = ghosts.iter().filter(|&&k| !bt.units[k].alive).count();
    assert!(melted > 0, "no ghost took a blow");
}

/// Третья ступень — the Devourer's, from his swarm's Откормленная at its third level: the bodies carry it for him; he
/// grows on every meal, not every second, thrice, and at the third stage his blow tramples every enemy of size 5 or less
/// beside him.
#[test]
fn the_devourer_grows_a_third_stage() {
    use sim::run::{Class, Run};
    let mut r = Run::new(Class::Swarm, 2, 1);
    for _ in 0..3 {
        assert!(r.mutate("m_fattened"));
    }
    let lead = r.army.iter().position(|m| r.is_leader(m)).unwrap();
    let body = r.army.iter().position(|m| !r.is_leader(m)).unwrap();
    assert!(r.body(&r.army[body]).has(Trait::ThirdStage), "the swarm does not carry the third stage for him");
    // one meal — an enemy falling beside him — grows him with a body of the swarm's that carries it, not without
    for (third, grown) in [(true, 1), (false, 0)] {
        let mut bt = Battle::new(5);
        let d = bt.place(0, r.body(&r.army[lead]), 10, 10);
        let mut b = r.body(&r.army[body]);
        if !third {
            b.traits.retain(|x| *x != Trait::ThirdStage);
        }
        b.speed = 0;
        bt.place(0, b, 2, 2);
        let m = bt.place(1, mekhanik(), 11, 10);
        bt.units[m].hp = 1;
        bt.step();
        assert!(!bt.units[m].alive, "the golem beside him did not fall");
        assert_eq!(bt.units[d].growth, grown, "third stage {third}: one meal grew him {} times", bt.units[d].growth);
    }
    // grown thrice, it tramples the golems beside it with each blow
    let mut bt = Battle::new(3).with_log();
    let d = bt.place(0, r.body(&r.army[lead]), 10, 10);
    let mut far = r.body(&r.army[body]);
    far.speed = 0;
    bt.place(0, far, 2, 2);
    bt.units[d].growth = 3;
    let a = bt.place(1, mekhanik(), 13, 10);
    let b = bt.place(1, mekhanik(), 13, 12);
    let c = bt.place(1, strazh(), 10, 13);
    bt.step();
    let hit = |t: usize| bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Hit { a: x, t: y, .. } if *x == d && *y == t));
    let small = [a, b].iter().filter(|&&k| bt.dist(d, k) <= 1 && hit(k)).count();
    let near_small = [a, b].iter().filter(|&&k| bt.dist(d, k) <= 1).count();
    assert!(near_small >= 2, "the golems did not stand beside it");
    assert_eq!(small, near_small, "the third stage did not trample the small golems beside it");
    let _ = c;
}
