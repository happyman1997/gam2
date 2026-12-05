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
    // its bodies are worth `bounty` together (those that fled pay nothing), its coming `stipend`, its breaking
    // `wave_bonus`
    let earned = d.run.money - start - r.stipend - r.wave_bonus;
    assert!(earned >= r.bounty as i32 / 2 && earned <= r.bounty as i32, "earned {earned}");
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

#[test]
fn every_building_stands_still_and_fears_nothing() {
    // the Building trait relies on the body: no speed, no fear, nothing pushes it
    for b in &sim::data::defense().buildings {
        let t = &b.body;
        assert!(t.has(Trait::Building), "{}: a building", b.key);
        assert_eq!(t.speed, 0, "{}: it never moves", b.key);
        assert!(t.has(Trait::Mindless) && t.has(Trait::Unstoppable), "{}: no fear, no push", b.key);
        assert!(!t.is_army(), "{}: no army", b.key);
    }
}

/// The Foundry's money and a trader with a golem for sale that needs no more than `lead` leadership.
fn golem_on_sale(d: &mut Defense, lead: u32) -> usize {
    d.run.money = 1000;
    for _ in 0..200 {
        let shop = d.run.shop();
        let fits = |o: &sim::run::Offer| o.find == sim::run::Find::Units && o.units.iter().map(sim::run::Run::lead_cost).sum::<u32>() <= lead;
        if let Some(i) = shop.offers.iter().position(|(o, _)| fits(o)) {
            d.shop = Some(shop);
            return i;
        }
    }
    panic!("no such golem at the trader");
}

#[test]
fn a_golem_bought_with_no_room_waits_and_comes_out() {
    // the Inventor: 10 of his 14 leadership held — room for a golem of 4
    let mut d = Defense::new(Class::Foundry, 1, 35);
    d.next_wave = u32::MAX;
    let free = d.run.lead_cap() - d.run.lead_used();
    let i = golem_on_sale(&mut d, free);
    // every cell round the core taken: walls, then small bodies in the gaps
    let mut walls = vec![];
    for body in [sim::data::building("stena").body.clone(), sim::data::osob()] {
        for x in 0..2 * ZONE {
            for y in 0..30 {
                while let Some(u) = d.bt.arrive(0, body.clone(), x, y, 0) {
                    walls.push(u);
                }
            }
        }
    }
    let army = d.run.army.len();
    assert!(d.order(Order::Buy { i, to: None }));
    assert_eq!(d.run.army.len(), army + 1, "bought");
    assert_eq!(d.returning.len(), 1, "no room: it waits");
    for u in walls {
        d.bt.withdraw(u);
    }
    d.step();
    assert!(d.returning.is_empty(), "room again: out it comes");
    assert!(d.bt.units.iter().any(|u| u.side == 0 && u.present() && u.t.name == d.run.army[army].t.name), "on the field");
}

#[test]
fn the_casting_queue_holds_its_leadership_against_a_golem_bought() {
    // the Inventor: 10 of 14 held; a mechanic (3) queued — a golem bought would go past 14
    let mut d = Defense::new(Class::Foundry, 1, 37);
    d.next_wave = u32::MAX;
    let free = d.run.lead_cap() - d.run.lead_used();
    let i = golem_on_sale(&mut d, free);
    assert!(d.order(Order::Cast { key: "mekhanik".into() }));
    let lead: u32 = d.shop.as_ref().unwrap().offers[i].0.units.iter().map(sim::run::Run::lead_cost).sum();
    assert!(lead + 3 > free, "the two would not fit together");
    assert!(!d.order(Order::Buy { i, to: None }), "the queue has the leadership");
    // and as the mechanic comes out, nothing went past the leadership
    steps(&mut d, 7);
    assert!(d.run.lead_used() <= d.run.lead_cap());
}

#[test]
fn the_bot_builds_again_what_fell() {
    let mut d = Defense::new(Class::Foundry, 0, 39);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    for _ in 0..6 {
        d.bot();
    }
    let wall = d.buildings.iter().position(|b| b.key == "stena").expect("the bot built a wall");
    let u = d.buildings[wall].unit;
    d.bt.hurt(u, 100_000, sim::model::Dmg::Blunt);
    d.step();
    assert!(d.buildings[wall].ruined);
    let before = d.buildings.len();
    d.run.money = 1000;
    d.bot();
    assert!(d.buildings.len() > before, "the bot built");
    assert_eq!(d.buildings[before].key, "stena", "the fallen wall first");
}

#[test]
fn a_clutch_bought_with_no_room_hatches_later() {
    let mut d = Defense::new(Class::Swarm, 0, 41);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let shop = d.run.shop();
    let i = shop.offers.iter().position(|(o, _)| o.find == sim::run::Find::Units).expect("a clutch at the trader");
    let n = shop.offers[i].0.units.len() as u32;
    d.shop = Some(shop);
    // every cell taken
    let mut taken = vec![];
    for body in [sim::data::building("val").body.clone(), sim::data::osob()] {
        for x in 0..2 * ZONE {
            for y in 0..30 {
                while let Some(u) = d.bt.arrive(0, body.clone(), x, y, 0) {
                    taken.push(u);
                }
            }
        }
    }
    let hatched = d.stats.hatched;
    assert!(d.order(Order::Buy { i, to: None }));
    assert_eq!((d.stats.hatched, d.owed), (hatched, n), "no room: owed");
    for u in taken {
        d.bt.withdraw(u);
    }
    d.step();
    assert_eq!(d.owed, 0, "room again: hatched");
    assert!(d.stats.hatched >= hatched + n);
}

// ---------------------------------------------------------------- a wave is a battle

#[test]
fn as_a_wave_comes_the_battle_begins_again() {
    use sim::model::{Ability, Dmg};
    let mut bt = sim::Battle::new(3).endless();
    let inv = bt.place(0, sim::data::unit("izobretatel"), 2, 10);
    bt.step();
    bt.step();
    // after the start: a golem beside the Inventor, a body that brings the pandemic, an enemy
    let mut gun = sim::data::unit("orudie");
    gun.abilities = vec![Ability::Bolt { every: 3, die: 6, bonus: 0, dmg: Dmg::Shock, range: 1 }];
    let g = bt.place(0, gun, 2 + bt.units[inv].fp(), 10);
    let mut carrier = sim::data::osob();
    carrier.abilities.push(Ability::Pandemic { n: 1 });
    bt.place(0, carrier, 0, 0);
    let foe = bt.place(1, sim::data::unit("mechnik"), 30, 10);
    bt.step();
    assert!(!bt.units[g].augmented && bt.units[foe].infected.is_none(), "nothing begins in the middle of a battle");
    // a wave: the battle begins again for everyone on the field
    bt.wave_begins();
    bt.step();
    let up = Ability::Bolt { every: 2, die: 8, bonus: 0, dmg: Dmg::Shock, range: 1 };
    assert_eq!(bt.units[g].t.abilities, vec![up], "the augment on the golem cast later");
    assert_eq!(bt.units[foe].infected, Some(0), "the pandemic on the wave");
    // the next wave does not raise the augment again; a body made anew keeps it
    bt.wave_begins();
    bt.step();
    assert_eq!(bt.units[g].t.abilities, vec![up]);
    let mut plain = sim::data::unit("orudie");
    plain.abilities = vec![Ability::Bolt { every: 3, die: 6, bonus: 0, dmg: Dmg::Shock, range: 1 }];
    bt.refit(g, plain);
    assert_eq!(bt.units[g].t.abilities, vec![up], "refit keeps the battle's augment");
}

#[test]
fn the_swarms_limit_holds_the_larvae_out_of_the_enemy() {
    let larvae = |cap: Option<u32>| {
        let mut bt = sim::Battle::new(5).endless();
        let foe = bt.place(1, sim::data::unit("mechnik"), 20, 10);
        bt.units[foe].infected = Some(0);
        bt.cap[0] = cap;
        bt.hurt(foe, 100_000, sim::model::Dmg::Blunt);
        bt.units.iter().filter(|u| u.side == 0 && u.alive).count()
    };
    assert_eq!(larvae(None), 2, "no limit (a run's battle): two larvae");
    assert_eq!(larvae(Some(1)), 1, "room for one");
    assert_eq!(larvae(Some(0)), 0, "the swarm at its limit: none");
}

/// The swarm's Devourer on the field.
fn devourer(d: &Defense) -> Option<usize> {
    (0..d.bt.units.len()).find(|&u| {
        let v = &d.bt.units[u];
        v.side == 0 && v.present() && v.t.has(Trait::Grows) && v.t.has(Trait::Leader)
    })
}

#[test]
fn the_devourer_starves_only_in_a_battle_and_comes_back_fed_and_grown() {
    let mut d = Defense::new(Class::Swarm, 2, 43);
    d.next_wave = u32::MAX; // no wave: nothing to eat — and no battle to starve in
    let u = devourer(&d).unwrap();
    assert!(d.bt.units[u].t.traits.iter().any(|x| matches!(x, Trait::Hungry { .. })), "hungry at the start");
    let (hp, base) = (d.bt.units[u].hp, d.bt.units[u].t.hp);
    steps(&mut d, 10);
    assert_eq!(d.bt.units[u].hp, hp, "no hunger between battles");
    // grown twice, he falls: he comes back out of the hive with his growth, fed
    d.bt.units[u].growth = 2;
    d.bt.hurt(u, 100_000, sim::model::Dmg::Blunt);
    d.step();
    assert!(!d.bt.units[u].alive);
    steps(&mut d, sim::data::defense().leader_return + 1);
    let v = devourer(&d).expect("back out of the hive");
    assert_eq!(d.bt.units[v].growth, 2, "his growth kept");
    let grown = {
        let a = base + base / 2;
        a + a / 2
    };
    assert_eq!(d.bt.units[v].t.hp, grown);
    assert!(!d.bt.units[v].t.traits.iter().any(|x| matches!(x, Trait::Hungry { .. })), "fed");
}

#[test]
fn the_field_clear_is_a_battle_over() {
    let mut d = Defense::new(Class::Swarm, 2, 45);
    while d.wave == 0 {
        d.step();
    }
    d.next_wave = u32::MAX;
    let u = devourer(&d).unwrap();
    let base = d.bt.units[u].t.hp;
    d.bt.units[u].growth = 2;
    d.bt.units[u].meals = 5;
    d.bt.units[u].t.hp += 100;
    // the whole wave falls at once
    d.pending.clear();
    for _ in 0..5 {
        for k in 0..d.bt.units.len() {
            if d.bt.units[k].side == 1 && d.bt.units[k].present() {
                d.bt.hurt(k, 100_000, sim::model::Dmg::Blunt);
            }
        }
    }
    let won = d.run.stats.won;
    d.step();
    assert_eq!(d.broken, 1);
    assert_eq!(d.run.stats.won, won + 1, "the run counts a battle won");
    assert_eq!((d.bt.units[u].growth, d.bt.units[u].meals), (0, 0), "the battle's growth is gone");
    assert_eq!(d.bt.units[u].t.hp, base, "his body as the run has it");
    assert!(d.bt.marks[0].iter().all(|&m| m == 0), "the artifacts' marks went to the run");
}

// ---------------------------------------------------------------- the way through, the charge

#[test]
fn its_own_walk_through_a_building_the_enemy_does_not() {
    let mut bt = sim::Battle::new(7).endless();
    let wall = bt.place(0, sim::data::building("stena").body.clone(), 10, 10);
    let golem = sim::data::unit("strazh");
    assert!(bt.fits(0, 1, 10, 10) && bt.fits(0, golem.size, 10, 10), "its own stand in its building's cells");
    assert!(!bt.fits(1, 1, 10, 10) && !bt.fits(1, 1, 11, 11), "the enemy does not get in");
    assert!(!bt.fits_building(5, 11, 11), "no building on a building");
    // a body of its own in there: no building on it either; the building fallen, the enemy may come in
    bt.place(0, sim::data::osob(), 10, 10);
    assert!(!bt.fits_building(5, 9, 9), "no building on a body");
    bt.hurt(wall, 100_000, sim::model::Dmg::Blunt);
    assert!(!bt.units[wall].alive);
    assert!(bt.fits(1, 1, 11, 11), "the wall's cells are free of it");
    // the army's way to the enemy goes straight through its own line of walls
    let mut bt = sim::Battle::new(9).endless();
    for y in (0..30).step_by(2) {
        bt.place(0, sim::data::building("stena").body.clone(), 6, y);
    }
    let me = bt.place(0, sim::data::unit("strazh"), 2, 14);
    bt.place(1, sim::data::unit("mechnik"), 30, 14);
    for _ in 0..8 {
        bt.step();
    }
    assert!(bt.units[me].x >= 8, "through the line of walls: at {}", bt.units[me].x);
}

#[test]
fn the_charge_takes_the_army_off_its_line_and_waits_to_be_ordered_again() {
    let mut d = Defense::new(Class::Foundry, 1, 47);
    d.next_wave = u32::MAX; // no wave: the army would hold its line
    assert!(d.order(Order::Charge));
    assert!(!d.order(Order::Charge), "not again so soon");
    d.step();
    assert!(d.bt.charge && !d.bt.holding, "charging: no line");
    let r = sim::data::defense();
    steps(&mut d, r.charge_rounds);
    assert!(!d.bt.charge && d.bt.holding, "the charge over: back to the line");
    while d.bt.round < r.charge_every {
        assert!(!d.can_charge());
        d.step();
    }
    assert!(d.can_charge(), "ready again");
}

#[test]
fn every_wave_pays_its_stipend_as_it_comes() {
    let mut d = Defense::new(Class::Swarm, 0, 49);
    steps(&mut d, 2);
    let before = d.run.money;
    d.step();
    assert_eq!(d.wave, 1);
    assert!(d.run.money >= before + sim::data::defense().stipend, "{} → {}", before, d.run.money);
}
