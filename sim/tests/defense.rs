//! The defense (docs/DEFENSE.md): the endless battle at the base, its waves, its buildings, its orders.

use sim::battle::{AURA_COVER, AURA_FIRE, AURA_REACH, HOLD_X, ZONE};
use sim::defense::{Defense, Order};
use sim::model::Trait;
use sim::run::{Class, Kind, ROOM};

/// The first place a building of `key` may go, scanning the zone column by column.
fn free(d: &Defense, key: &str) -> (i32, i32) {
    (0..ZONE).flat_map(|x| (0..30).map(move |y| (x, y))).find(|&(x, y)| d.can_build(key, x, y)).expect("room")
}

fn steps(d: &mut Defense, n: u32) {
    for _ in 0..n {
        d.step();
    }
}

#[test]
fn the_core_stands_and_the_army_before_it() {
    let d = Defense::new(Class::Foundry, 1, 5);
    let core = &d.bt.units[d.core()];
    assert!(core.t.has(Trait::Building) && core.x == 0, "the foundry on the left edge");
    assert!(!core.t.is_army(), "a building is no army");
    let army = d.bt.units.iter().filter(|u| u.side == 0 && u.t.is_army()).count();
    assert!(army >= 3, "the Inventor's start army before the core: {army}");
    assert!(d.bt.units.iter().filter(|u| u.side == 0).all(|u| u.x < ZONE), "all of it in the player's zone");
}

#[test]
fn the_waves_come_from_the_right_and_the_battle_never_ends_by_itself() {
    let mut d = Defense::new(Class::Foundry, 1, 7);
    steps(&mut d, 3);
    assert_eq!(d.wave, 1, "the first wave has come");
    let foes: Vec<_> = d.bt.units.iter().filter(|u| u.side == 1).collect();
    assert!(!foes.is_empty() && foes.iter().all(|u| u.x >= HOLD_X), "the wave stands at the right edge");
    // long past the old battles' limit, the battle goes on while the core stands
    steps(&mut d, 200);
    assert!(d.bt.round > 150 || d.over);
    assert!(d.wave >= 5, "the waves keep coming: {}", d.wave);
}

#[test]
fn a_wave_too_big_for_the_zone_comes_on_as_room_frees() {
    // a wave is sized by its strength, not cut to the enemy's zone
    let mut d = Defense::new(Class::Swarm, 0, 31);
    let big = d.run.wave_army(Kind::Fight, 5000.0);
    let room: i32 = big.iter().map(sim::run::room_cost).sum();
    assert!(room > ROOM, "the wave is bigger than the zone: {room} of {ROOM}");
    // the first wave and a crowd more behind it: what finds no room waits, and holds the next wave back
    while d.wave == 0 {
        d.step();
    }
    let skeleton = sim::data::unit("skelet");
    for _ in 0..800 {
        d.pending.push((1, skeleton.clone(), 0.0));
    }
    d.step();
    let waiting = d.pending.len();
    assert!(waiting > 0 && waiting < 800, "some came on, the rest wait: {waiting}");
    steps(&mut d, 40);
    assert!(d.pending.is_empty() || d.wave == 1, "no new wave while the last one waits");
    assert!(d.pending.len() <= waiting, "they come on as room frees");
}

#[test]
fn the_fallen_pay_their_waves_worth() {
    let mut d = Defense::new(Class::Foundry, 0, 33);
    let r = sim::data::defense();
    let start = d.run.money;
    while d.wave == 0 {
        d.step();
    }
    d.next_wave = u32::MAX; // the first wave alone
    while d.broken == 0 && !d.over && d.bt.round < 300 {
        d.step();
    }
    assert_eq!(d.broken, 1);
    // its bodies are worth `bounty` together (those that fled pay nothing), its breaking `wave_bonus`
    let earned = d.run.money - start;
    assert!(earned >= r.wave_bonus + r.bounty as i32 / 2 && earned <= r.wave_bonus + r.bounty as i32, "earned {earned}");
}

#[test]
fn the_army_holds_its_line_until_the_enemy_comes() {
    let mut d = Defense::new(Class::Foundry, 1, 9);
    d.step();
    d.step();
    // no wave yet: no one has left the zone
    assert_eq!(d.wave, 0);
    assert!(d.bt.units.iter().filter(|u| u.side == 0 && u.present()).all(|u| u.x < HOLD_X));
}

#[test]
fn the_core_fallen_is_the_end() {
    let mut d = Defense::new(Class::Swarm, 0, 11);
    let core = d.core();
    d.bt.units[core].hp = 1;
    // an enemy at the hive's doors: the wave comes and goes for it — sooner or later the hive falls
    for _ in 0..400 {
        if !d.step() {
            break;
        }
        d.bt.units[core].hp = d.bt.units[core].hp.min(1);
    }
    assert!(d.over, "the hive with 1 health fell");
    assert!(!d.step(), "nothing goes on after the end");
}

#[test]
fn a_building_costs_its_price_and_stands_where_it_was_put() {
    let mut d = Defense::new(Class::Foundry, 1, 13);
    d.run.money = 100;
    assert!(d.order(Order::Build { key: "bashnya".into(), x: 8, y: 2 }));
    assert_eq!(d.run.money, 90);
    let b = d.buildings.last().unwrap();
    assert_eq!((d.bt.units[b.unit].x, d.bt.units[b.unit].y), (8, 2));
    // not past the zone, not on another, not the other class's
    assert!(!d.order(Order::Build { key: "bashnya".into(), x: ZONE - 1, y: 2 }));
    assert!(!d.order(Order::Build { key: "stena".into(), x: 8, y: 2 }));
    assert!(!d.order(Order::Build { key: "kladka".into(), x: 8, y: 6 }));
    // the Foundry's power: generators let more be built
    while d.power_free() >= 2 {
        let (x, y) = free(&d, "gorn");
        assert!(d.order(Order::Build { key: "gorn".into(), x, y }), "power {}", d.power_free());
    }
    let (x, y) = free(&d, "generator");
    assert!(!d.can_build("gorn", x, y), "no power left");
    assert!(d.order(Order::Build { key: "generator".into(), x, y }));
    assert!(d.power_free() >= 2);
}

#[test]
fn the_swarms_chambers_grow_from_the_hive() {
    let mut d = Defense::new(Class::Swarm, 0, 15);
    d.run.money = 100;
    let core = d.core();
    let (cx, cy) = (d.bt.units[core].x, d.bt.units[core].y);
    assert!(!d.order(Order::Build { key: "kladka".into(), x: 10, y: 0 }), "far from the hive: no");
    assert!(d.order(Order::Build { key: "kladka".into(), x: cx + 4, y: cy }), "beside the hive");
    assert!(d.order(Order::Build { key: "kladka".into(), x: cx + 6, y: cy }), "beside that chamber");
}

#[test]
fn the_buildings_give_their_neighbours() {
    let mut d = Defense::new(Class::Foundry, 1, 17);
    d.run.money = 100;
    assert!(d.order(Order::Build { key: "bashnya".into(), x: 4, y: 0 }));
    assert!(d.order(Order::Build { key: "stena".into(), x: 6, y: 0 }));
    assert!(d.order(Order::Build { key: "gorn".into(), x: 4, y: 2 }));
    d.step();
    let tower = d.buildings[1].unit;
    let wall = d.buildings[2].unit;
    let forge = d.buildings[3].unit;
    assert!(d.bt.units[tower].aura & AURA_COVER != 0, "the tower beside the wall is under its cover");
    assert!(d.bt.units[wall].aura & AURA_REACH == 0, "a wall shoots nothing: no reach for it");
    let _ = forge;
    // a golem put beside the forge strikes with fire
    let g = d.bt.arrive(0, sim::data::unit("strazh"), 6, 2, 0).unwrap();
    d.step();
    assert!(d.bt.units[g].aura & AURA_FIRE != 0, "the forge's heat on the golem beside it");
}

#[test]
fn the_foundry_casts_and_its_broken_come_back() {
    let mut d = Defense::new(Class::Foundry, 1, 19);
    d.next_wave = u32::MAX; // no waves: nothing else breaks
    d.run.money = 100;
    let before = d.run.army.len();
    assert!(d.order(Order::Cast { key: "mekhanik".into() }));
    assert!(!d.order(Order::Cast { key: "kolossus".into() }), "only the castable");
    steps(&mut d, 7);
    assert_eq!(d.run.army.len(), before + 1, "the golem is cast");
    assert_eq!(d.stats.cast, 1);
    // a golem broken: hauled back, it comes out again
    let g = (0..d.bt.units.len()).find(|&u| d.bt.units[u].side == 0 && d.bt.units[u].present() && d.bt.units[u].t.golem).unwrap();
    d.bt.hurt(g, 10_000, sim::model::Dmg::Blunt);
    d.step();
    assert_eq!(d.returning.len(), 1, "the broken golem is on its way back");
    steps(&mut d, 12);
    assert!(d.returning.is_empty(), "and it has come out");
}

#[test]
fn the_hive_hatches_to_the_limit() {
    let mut d = Defense::new(Class::Swarm, 0, 21);
    let bodies = |d: &Defense| d.bt.units.iter().filter(|u| u.side == 0 && u.present() && u.t.is_army()).count();
    // the swarm's start is under its limit: the hive lays
    let a = bodies(&d);
    d.step();
    assert!(bodies(&d) > a || d.stats.hatched == 0 && a as u32 >= d.run.limit(), "the hive lays");
    steps(&mut d, 60);
    let pts: u32 = d.bt.units.iter().filter(|u| u.side == 0 && u.present() && u.t.is_army() && !u.t.has(Trait::Leader)).map(|u| sim::run::Run::points(&u.t)).sum();
    assert!(pts <= d.run.limit() + 8, "not much past the limit: {pts} of {}", d.run.limit());
}

#[test]
fn a_seed_and_its_orders_play_the_same_defense() {
    let play = || {
        let mut d = Defense::new(Class::Foundry, 3, 23);
        d.play_bot(4, 150);
        (d.wave, d.broken, d.bt.round, d.run.money, d.bt.units.len(), d.orders.len())
    };
    assert_eq!(play(), play());
    // the orders alone, given again at their rounds, give the same
    let mut a = Defense::new(Class::Swarm, 1, 29);
    a.play_bot(3, 120);
    let mut b = Defense::new(Class::Swarm, 1, 29);
    let orders = a.orders.clone();
    let mut k = 0;
    while b.bt.round < a.bt.round {
        while k < orders.len() && orders[k].0 == b.bt.round {
            assert!(b.order(orders[k].1.clone()), "order {k} again: {:?}", orders[k]);
            k += 1;
        }
        b.step();
    }
    assert_eq!((a.wave, a.broken, a.run.money, a.bt.units.len()), (b.wave, b.broken, b.run.money, b.bt.units.len()));
}
