//! The frontiers (frontiers.ron, docs/DEFENSE.md «Рубежи»): the map holds together, each field leaves the waves a
//! way to the core, the land does what it says, a defense on each frontier stands up and plays.

use std::collections::VecDeque;

use sim::battle::{footprint, Battle, H, OIL, ROCK, W, WATER, ZONE};
use sim::data::*;
use sim::defense::{Defense, Order};
use sim::model::{Trait, Weather};
use sim::run::Class;

#[test]
fn the_map_holds_together() {
    let f = frontiers();
    let keys: Vec<&str> = f.frontiers.iter().map(|x| x.key.as_str()).collect();
    assert!(keys.contains(&f.start.as_str()), "no start");
    for (i, k) in keys.iter().enumerate() {
        assert!(!keys[..i].contains(k), "{k} twice");
    }
    for x in &f.frontiers {
        for n in &x.next {
            assert!(keys.contains(&n.as_str()), "{}: leads to no frontier {n}", x.key);
        }
        for p in &x.terrain {
            assert!(p.x >= 0 && p.y >= 0 && p.w > 0 && p.h > 0 && p.x + p.w <= W && p.y + p.h <= H, "{}: a patch off the field", x.key);
        }
        if let Some(k) = &x.first {
            assert!(rules().factions.iter().any(|f| &f.key == k), "{}: no faction {k}", x.key);
        }
    }
    // every frontier is reached from the start; the last one leads nowhere and is the only one with the last rule
    let mut seen = vec![f.start.clone()];
    let mut i = 0;
    while i < seen.len() {
        let x = frontier(&seen[i]).unwrap();
        for n in &x.next {
            if !seen.contains(n) {
                seen.push(n.clone());
            }
        }
        i += 1;
    }
    assert_eq!(seen.len(), keys.len(), "some frontiers cannot be reached");
    let last: Vec<_> = f.frontiers.iter().filter(|x| x.rule == FrontRule::Last).collect();
    assert_eq!(last.len(), 1);
    assert!(last[0].next.is_empty());
    assert!((12..=15).contains(&keys.len()), "the map has {} frontiers", keys.len());
}

#[test]
fn holding_a_frontier_opens_the_ones_it_leads_to() {
    let f = frontiers();
    assert_eq!(frontiers_open(&[]), vec![f.start.as_str()]);
    let held = vec![f.start.clone()];
    let open = frontiers_open(&held);
    let start = frontier(&f.start).unwrap();
    for n in &start.next {
        assert!(open.contains(&n.as_str()), "{n} not open");
    }
    assert_eq!(open.len(), 1 + start.next.len());
}

/// The waves come in at the field's right edge and make for the core: on every frontier a body of the biggest
/// footprint (a boss's) finds a way through the rock, and the core's corner and the zone's front are not walled up.
#[test]
fn every_field_leaves_a_way_to_the_core() {
    for x in &frontiers().frontiers {
        let bt = {
            let mut bt = Battle::new(1).endless();
            bt.lay_land(&x.terrain);
            bt
        };
        let land = bt.land();
        let f = footprint(7);
        let free = |cx: i32, cy: i32| cx >= 0 && cy >= 0 && cx + f <= W && cy + f <= H && (cy..cy + f).all(|y| (cx..cx + f).all(|xx| land[(y * W + xx) as usize] != ROCK));
        let mut seen = vec![false; (W * H) as usize];
        let mut q: VecDeque<(i32, i32)> = (0..H).filter(|&y| free(W - f, y)).map(|y| (W - f, y)).collect();
        for &(cx, cy) in &q {
            seen[(cy * W + cx) as usize] = true;
        }
        let mut reached = false;
        while let Some((cx, cy)) = q.pop_front() {
            if cx <= 3 {
                reached = true;
                break;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (cx + dx, cy + dy);
                if free(nx, ny) && !seen[(ny * W + nx) as usize] {
                    seen[(ny * W + nx) as usize] = true;
                    q.push_back((nx, ny));
                }
            }
        }
        assert!(reached, "{}: no way for a boss to the core", x.key);
        // the core's corner bare: the core and the army round it stand
        for y in 10..20 {
            for cx in 0..5 {
                assert_eq!(land[(y * W + cx) as usize], 0, "{}: land at the core ({cx}, {y})", x.key);
            }
        }
    }
}

/// Rock: no one stands on it nor builds; water: no one builds, and a body on foot that wades in stops there.
#[test]
fn rock_bars_and_water_wades() {
    let mut bt = Battle::new(3).with_log();
    bt.lay_land(&[Patch { kind: Land::Rock, x: 10, y: 10, w: 2, h: 2 }, Patch { kind: Land::Water, x: 20, y: 5, w: 3, h: 20 }]);
    assert!(!bt.fits_building(1, 10, 10));
    assert!(!bt.fits_building(1, 21, 10));
    assert!(bt.fits_building(1, 14, 10));
    assert!(bt.arrive(0, kopeyshchik(), 10, 10, 0).is_none_or(|u| !(10..12).contains(&bt.units[u].x) || !(10..12).contains(&bt.units[u].y)), "one stood on the rock");
    // a wolf runs at the swordsman across the water: in it, it goes no more than a cell a round
    let mut wolf = unit("volk");
    wolf.hp = 999;
    let w = bt.place(1, wolf, 26, 12);
    let mut guard = kopeyshchik();
    guard.hp = 999;
    guard.speed = 0;
    bt.place(0, guard, 12, 12);
    let mut xs = vec![];
    for _ in 0..12 {
        bt.step();
        xs.push(bt.units[w].x);
    }
    // the rounds that end in the water: a cell at most (the step out of it is free)
    let in_water: Vec<i32> = xs.windows(2).filter(|p| (20..23).contains(&p[1])).map(|p| p[0] - p[1]).collect();
    assert!(!in_water.is_empty(), "the wolf never waded: {xs:?}");
    assert!(in_water.iter().all(|&d| d <= 1), "the wolf ran through the water: {xs:?}");
}

/// The frontier's oil seeps up again with a wave.
#[test]
fn the_oil_seeps_up_again() {
    let mut bt = Battle::new(5);
    bt.lay_land(&[Patch { kind: Land::Oil, x: 15, y: 15, w: 2, h: 2 }]);
    let c = (15 * W + 15) as usize;
    assert_eq!(bt.ground()[c], OIL);
    bt.pour(15, 15, 0);
    assert_eq!(bt.ground()[c], 0);
    bt.seep();
    assert_eq!(bt.ground()[c], OIL);
}

/// A defense on each frontier, of each class: it stands up (the core, the army, the veins clear of the land), its
/// rule and sky hold, and the bot plays it to its sixth wave.
#[test]
fn a_defense_stands_on_every_frontier() {
    for x in &frontiers().frontiers {
        for class in [Class::Foundry, Class::Swarm] {
            let mut d = Defense::start_on(class, 0, 7, 0, &x.key);
            assert_eq!(d.front, x.key);
            let land = d.bt.land().to_vec();
            for &(vx, vy, _) in &d.veins {
                assert_eq!(land[(vy * W + vx) as usize], 0, "{}: a vein under the land", x.key);
            }
            assert!(d.bt.units.iter().all(|u| !u.on_field || land[(u.y * W + u.x) as usize] != ROCK), "{}: one stands on rock", x.key);
            if let Some(k) = &x.first {
                assert_eq!(&d.coming().faction, k, "{}: the first faction", x.key);
            }
            if x.rule == FrontRule::Ruins {
                assert!(d.buildings.len() > 1 && d.buildings[1..].iter().all(|b| b.key == "stena" || b.key == "val"), "{}: no walls stand", x.key);
            }
            if x.rule == FrontRule::Rich {
                assert!(d.veins.iter().all(|v| v.2 >= 6), "{}: the veins not richer", x.key);
            }
            let broken = d.play_bot(6, 6 * 60);
            assert!(d.wave >= 6 || d.over, "{} ({class:?}): {broken} broken, only {} waves came", x.key, d.wave);
            if let Some(w) = x.sky {
                assert_eq!(d.bt.weather, w, "{}: not its sky", x.key);
            }
        }
    }
}

/// A wedge (the whole wave at one point of the line) on a frontier with rock at the edge comes on at open rows: it
/// waited for ever behind the pass's rock (seed 16838, its second wave).
#[test]
fn a_wedge_comes_on_past_the_rock() {
    for class in [Class::Foundry, Class::Swarm] {
        let mut d = Defense::start_on(class, 0, 16838, 0, "pereval");
        let broken = d.play_bot(3, 3 * 60);
        assert!(broken >= 3 || d.over, "{class:?}: stuck at wave {}, {} waiting", d.wave, d.pending.len());
    }
}

/// The last frontier: the factions come in turn, wave by wave.
#[test]
fn on_the_last_frontier_the_factions_come_in_turn() {
    let last = frontiers().frontiers.iter().find(|x| x.rule == FrontRule::Last).unwrap();
    let mut d = Defense::start_on(Class::Foundry, 0, 9, 0, &last.key);
    let mut seen = vec![];
    for _ in 0..3 {
        let c = d.coming();
        seen.push(c.faction.clone());
        d.next_wave = d.next_wave.min(d.bt.round + 1);
        let w = d.wave;
        while d.wave == w && !d.over {
            d.step();
        }
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 3, "not three factions in the first three waves");
    let _ = Weather::Clear;
}

/// The Architect's blueprint and a mason's walls go up on a frontier too, never on its rock or water.
#[test]
fn nothing_is_built_on_the_land() {
    let pass = frontier("pereval").unwrap();
    let mut d = Defense::start_on(Class::Foundry, 3, 11, 0, &pass.key);
    d.run.money = 10_000;
    let land = d.bt.land().to_vec();
    for x in 0..ZONE {
        for y in 0..H {
            if land[(y * W + x) as usize] != 0 {
                assert!(!d.can_build("stena", x, y), "a wall on the land at ({x}, {y})");
            }
        }
    }
    let _ = d.order(Order::Call);
    let _ = d.play_bot(2, 200);
    for u in d.bt.units.iter().filter(|u| u.alive && u.on_field && u.t.has(Trait::Wall)) {
        assert_ne!(land[(u.y * W + u.x) as usize], ROCK);
        assert_ne!(land[(u.y * W + u.x) as usize], WATER);
    }
}
