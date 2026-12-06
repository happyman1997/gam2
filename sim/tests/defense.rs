//! The defense (docs/DEFENSE.md): the endless battle at the base, its waves, its buildings, its orders.

use sim::battle::{AURA_COVER, AURA_FIRE, AURA_REACH, HOLD_X, ZONE};
use sim::defense::{Defense, Order, ELITE_AT};
use sim::model::{Trait, Weather};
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
    // long past the old battles' limit, the battle goes on while the core stands (the bot builds it up)
    for _ in 0..200 {
        d.bot();
        d.step();
    }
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

#[test]
fn the_rampart_bites_once_a_round_the_most_hurt_at_it() {
    let mut d = Defense::new(Class::Swarm, 0, 23);
    d.next_wave = u32::MAX;
    d.run.money = 100;
    let (x, y) = free(&d, "val");
    assert!(d.order(Order::Build { key: "val".into(), x, y }));
    let val = d.buildings.last().unwrap().unit;
    let fp = d.bt.units[val].fp();
    // tough enemies all round it, one of them hurt
    let mut foe = sim::data::unit("volk");
    foe.hp = 500;
    foe.armor = 0;
    let ffp = sim::battle::footprint(foe.size);
    let mut foes = vec![];
    for (fx, fy) in [(x + fp, y), (x + fp, y + ffp), (x - ffp, y), (x, y + fp), (x, y - ffp)] {
        if let Some(k) = d.bt.arrive(1, foe.clone(), fx, fy, 0) {
            if d.bt.dist(val, k) <= 1 {
                foes.push(k);
            }
        }
    }
    assert!(foes.len() >= 2, "enemies at the rampart: {}", foes.len());
    d.bt.units[foes[1]].hp = 100;
    d.step();
    // one bite (d4) a round, however many stand at it; the most hurt takes it
    let bit = d.bt.dealt[val];
    assert!((1..=4).contains(&bit), "one bite: {bit}");
    assert!(d.bt.units[foes[1]].hp < 100, "the most hurt bitten");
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
fn a_wave_broken_is_a_battle_over() {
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

// ---------------------------------------------------------------- the leaders' own buildings

#[test]
fn each_leader_has_a_building_of_his_own_one_at_a_time() {
    for class in [Class::Foundry, Class::Swarm] {
        for leader in 0..4 {
            let mut d = Defense::new(class, leader, 51);
            let own: Vec<_> = d.buildable().into_iter().filter(|b| b.leader.is_some()).collect();
            assert_eq!(own.len(), 1, "{:?} {leader}: one of his own", class);
            assert_eq!(own[0].leader.as_deref(), Some(d.leader()));
            let key = own[0].key.clone();
            d.run.money = 1000;
            let (x, y) = free(&d, &key);
            assert!(d.order(Order::Build { key: key.clone(), x, y }));
            assert!((0..ZONE).all(|x| (0..30).all(|y| !d.can_build(&key, x, y))), "{key}: one at a time");
        }
    }
}

#[test]
fn the_fathers_foundry_casts_nothing_his_dock_makes_the_colossus() {
    let mut d = Defense::new(Class::Foundry, 0, 53);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    assert!(!d.can_cast("mekhanik"), "the Father's metal goes into the Colossus");
    let colossus = |d: &Defense| (0..d.bt.units.len()).find(|&u| d.bt.units[u].present() && d.bt.units[u].t.name == "Отец колосса").unwrap();
    let c = colossus(&d);
    let (hp, bonus) = (d.bt.units[c].t.hp, d.bt.units[c].t.bonus);
    let (x, y) = free(&d, "dok");
    assert!(d.order(Order::Build { key: "dok".into(), x, y }));
    assert_eq!((d.bt.units[c].t.hp, d.bt.units[c].t.bonus), (hp + hp / 2, bonus + 2), "the dock I: half his health again, +2 to his blow");
    let b = d.buildings.iter().position(|b| b.key == "dok").unwrap();
    assert!(d.order(Order::Upgrade { b }));
    assert_eq!((d.bt.units[c].t.hp, d.bt.units[c].t.bonus), (hp + hp * 2 / 2, bonus + 4), "the dock II");
    let u = d.buildings[b].unit;
    d.bt.hurt(u, 100_000, sim::model::Dmg::Blunt);
    d.step();
    assert_eq!((d.bt.units[c].t.hp, d.bt.units[c].t.bonus), (hp, bonus), "the dock fallen");
}

#[test]
fn the_scrap_heap_bolts_the_fallen_on_its_neighbours() {
    let mut d = Defense::new(Class::Foundry, 2, 55);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    assert!(d.order(Order::Build { key: "svalka".into(), x: 8, y: 2 }));
    assert!(d.order(Order::Build { key: "stena".into(), x: 10, y: 2 }));
    let wall = d.buildings.last().unwrap().unit;
    let foe = d.bt.arrive(1, sim::data::unit("volk"), 12, 2, 3).unwrap();
    d.step();
    d.bt.hurt(foe, 100_000, sim::model::Dmg::Blunt);
    d.step();
    let heap = d.buildings[1].unit;
    assert_eq!(d.bt.units[wall].trophies + d.bt.units[heap].trophies, 1, "a part of the wolf bolted on beside the heap");
}

#[test]
fn the_bastion_and_the_masons_mend_the_walls() {
    let mut d = Defense::new(Class::Foundry, 3, 57);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    assert!(d.order(Order::Build { key: "stena".into(), x: 12, y: 0 }));
    let wall = d.buildings.last().unwrap().unit;
    d.bt.units[wall].hp = 10;
    d.step();
    let alone = d.bt.units[wall].hp;
    assert!(d.order(Order::Build { key: "bastion".into(), x: 9, y: 0 }));
    d.step();
    assert!(d.bt.units[wall].hp >= alone + 4, "the bastion mends the wall within 3: {alone} → {}", d.bt.units[wall].hp);
    // a mason beside a wall mends it, wherever it stands
    let mason = d.bt.units.iter().position(|u| u.present() && u.t.name == "Каменщик").expect("the Architect's masons");
    let (mx, my) = (d.bt.units[mason].x, d.bt.units[mason].y);
    let w2 = d.bt.arrive(0, sim::data::unit("stena"), mx + 1, my, 2).unwrap();
    d.bt.units[w2].hp = 1;
    d.step();
    assert!(d.bt.units[w2].hp > 1 || d.bt.dist(mason, w2) > 1, "the mason mended the wall beside him");
}

#[test]
fn the_incubator_makes_the_clutches_beside_it_lay_more() {
    let hatched = |incubator: bool| {
        let mut d = Defense::new(Class::Swarm, 0, 59);
        d.next_wave = u32::MAX;
        d.run.money = 1000;
        // the swarm far under its limit
        for k in 0..d.bt.units.len() {
            if d.bt.units[k].side == 0 && d.bt.units[k].t.name == sim::data::osob().name {
                d.bt.withdraw(k);
            }
        }
        let core = d.core();
        let (cx, cy) = (d.bt.units[core].x, d.bt.units[core].y);
        assert!(d.order(Order::Build { key: "kladka".into(), x: cx + 4, y: cy }));
        if incubator {
            assert!(d.order(Order::Build { key: "inkubator".into(), x: cx + 6, y: cy }));
        }
        let before = d.stats.hatched;
        d.step();
        d.stats.hatched - before
    };
    assert_eq!(hatched(true), hatched(false) + 1, "the incubator I: one more a round");
}

#[test]
fn the_psi_spire_muddles_the_spore_pod_infects_the_stomach_feeds() {
    // the Hive Mind's spire: enemies near it strike their own
    let mut d = Defense::new(Class::Swarm, 1, 61);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = free(&d, "psi");
    assert!(d.order(Order::Build { key: "psi".into(), x, y }));
    let foe = d.bt.arrive(1, sim::data::unit("mechnik"), x + 3, y, 3).unwrap();
    steps(&mut d, 3);
    assert!(d.bt.units[foe].muddled > 0, "muddled by the spire");
    // the Plague's spore pod: enemies passing are infected
    let mut d = Defense::new(Class::Swarm, 3, 63);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = free(&d, "sporovnik");
    assert!(d.order(Order::Build { key: "sporovnik".into(), x, y }));
    let foe = d.bt.arrive(1, sim::data::unit("mechnik"), x + 3, y, 3).unwrap();
    d.step();
    assert_eq!(d.bt.units[foe].infected, Some(0), "infected by the spore pod");
    // the Devourer's stomach: a corpse near it is a meal for him
    let mut d = Defense::new(Class::Swarm, 2, 65);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = free(&d, "zheludok");
    assert!(d.order(Order::Build { key: "zheludok".into(), x, y }));
    let foe = d.bt.arrive(1, sim::data::unit("mechnik"), x + 3, y, 3).unwrap();
    d.bt.hurt(foe, 100_000, sim::model::Dmg::Blunt);
    let dv = devourer(&d).unwrap();
    let meals = d.bt.units[dv].meals;
    d.step();
    assert!(d.bt.units[foe].spent, "the stomach took the corpse");
    assert_eq!(d.bt.units[dv].meals, meals + 1, "a meal for the Devourer");
}

#[test]
fn the_tesla_tower_is_a_node_of_the_inventors_net() {
    let mut d = Defense::with_log(Class::Foundry, 1, 67);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = free(&d, "tesla");
    let near_golem = (0..ZONE).flat_map(|x| (0..30).map(move |y| (x, y))).find(|&(x, y)| {
        d.can_build("tesla", x, y) && d.bt.units.iter().any(|u| u.side == 0 && u.present() && u.t.golem && sim::battle::rect_dist(x, y, 2, u.x, u.y, u.fp()) <= 3)
    });
    let (x, y) = near_golem.unwrap_or((x, y));
    assert!(d.order(Order::Build { key: "tesla".into(), x, y }));
    let tower = d.buildings.last().unwrap().unit;
    d.bt.log.as_mut().unwrap().clear();
    d.step();
    let arcs = d.bt.log.as_ref().unwrap().iter().any(|e| matches!(e, sim::Event::Arc { a, b } if *a == tower || *b == tower));
    assert!(arcs, "lightning runs to the tower");
}

// ---------------------------------------------------------------- the small things: the summary, the pause, a plan

#[test]
fn every_battle_over_is_told_and_pauses_the_game() {
    let mut d = Defense::new(Class::Foundry, 1, 69);
    while d.broken == 0 && !d.over && d.bt.round < 300 {
        d.bot();
        d.step();
        if d.broken == 0 {
            assert!(!d.pause, "no pause before a wave is broken");
        }
    }
    assert!(d.pause, "a wave broken: the game pauses for the player");
    let s = &d.summaries[0];
    assert!(s.wave == 1 && s.rounds > 0 && s.kills > 0, "{s:?}");
    assert!(!s.dealt.is_empty() && s.dealt.windows(2).all(|w| w[0].1 >= w[1].1), "who did the most, first: {:?}", s.dealt);
}

#[test]
fn the_bot_builds_its_own_plan_when_given_one() {
    let mut d = Defense::new(Class::Foundry, 1, 71);
    d.next_wave = u32::MAX;
    d.plan = Some(vec!["stena".into()]);
    d.run.money = 300;
    for _ in 0..10 {
        d.bot();
        d.step();
    }
    assert!(d.buildings.len() > 3, "the bot built");
    assert!(d.buildings.iter().skip(1).all(|b| b.key == "stena"), "walls alone: {:?}", d.buildings.iter().map(|b| &b.key).collect::<Vec<_>>());
}

/// Steps until wave `n` has been sent (the waves made to come one after another, by the timer).
fn until_wave(d: &mut Defense, n: u32) {
    while d.wave < n && !d.over {
        d.next_wave = d.next_wave.min(d.bt.round + 1);
        d.step();
    }
}

#[test]
fn the_third_wave_of_a_faction_is_an_elite_with_a_face_heat_twin_two() {
    for heat in [0u8, 1] {
        let mut d = Defense::start(Class::Foundry, 1, 41, heat);
        until_wave(&mut d, ELITE_AT - 1);
        assert!(d.faces.is_empty(), "a plain wave has no face");
        until_wave(&mut d, ELITE_AT);
        let want = if heat == 0 { 1 } else { 2 };
        assert_eq!(d.faces.len(), want, "Heat {heat}: {:?}", d.faces);
        assert!(d.faces.len() < 2 || d.faces[0] != d.faces[1]);
        // an elite is a fifth stronger, as in the run (Heat: twin — half again); a boss a third
        let elite = if heat == 0 { 1.2 } else { sim::data::defense().heat.twin_elite };
        assert!((d.budget(3, Kind::Elite) / d.budget(3, Kind::Fight) - elite).abs() < 1e-4);
        assert!((d.budget(5, Kind::Boss) / d.budget(5, Kind::Fight) - 1.3).abs() < 1e-4);
    }
}

#[test]
fn heat_makes_the_waves_stronger_the_prices_dearer_the_pay_less() {
    let h = sim::data::defense().heat;
    let cold = Defense::new(Class::Foundry, 1, 43);
    // Heat 6: twin, storms, dear, greed, horde, tyrant
    let hot = Defense::start(Class::Foundry, 1, 43, 6);
    let r = |a: f32, b: f32| (a / b * 100.0).round() / 100.0;
    assert_eq!(r(hot.budget(4, Kind::Fight), cold.budget(4, Kind::Fight)), 1.1, "horde: a tenth more");
    assert_eq!(r(hot.budget(5, Kind::Boss), cold.budget(5, Kind::Boss)), r(1.1 * h.tyrant, 1.0), "tyrant: a boss more on top");
    let dear = |p: i32| (p * h.dear as i32 + 9) / 10;
    assert_eq!(hot.price("bashnya"), dear(cold.price("bashnya")), "dear");
    assert_eq!(hot.cast_price("strazh"), dear(cold.cast_price("strazh")));
    // greed: a wave's coming pays less
    let (mut a, mut b) = (cold, hot);
    let (ma, mb) = (a.run.money, b.run.money);
    until_wave(&mut a, 1);
    until_wave(&mut b, 1);
    let s = sim::data::defense().stipend;
    assert_eq!(a.run.money - ma, s);
    assert_eq!(b.run.money - mb, (s as f32 * h.greed).floor() as i32);
}

#[test]
fn heat_storms_puts_a_sky_over_every_faction() {
    let skies = |heat: u8| -> Vec<Weather> {
        (0..16)
            .map(|seed| {
                let mut d = Defense::start(Class::Foundry, 1, 100 + seed, heat);
                until_wave(&mut d, 1);
                d.bt.weather
            })
            .collect()
    };
    assert!(skies(0).iter().all(|&w| w == Weather::Clear), "no weather without Heat");
    let hot = skies(2);
    assert!(hot.iter().all(|&w| w != Weather::Clear), "every faction under a sky: {hot:?}");
    assert!([Weather::Storm, Weather::Quake, Weather::Night].iter().all(|w| hot.contains(w)), "{hot:?}");
}

#[test]
fn heat_scarce_the_trader_brings_one_good_less_and_a_wave_pays_nothing_as_it_comes() {
    let offers = |heat: u8| {
        let mut d = Defense::start(Class::Foundry, 1, 47, heat);
        while d.shop.is_none() && !d.over && d.bt.round < 600 {
            d.bot();
            d.step();
        }
        d.shop.expect("the trader has come").offers.len()
    };
    assert_eq!(offers(7), offers(0) - 1);
    let mut d = Defense::start(Class::Foundry, 1, 47, 7);
    let m = d.run.money;
    until_wave(&mut d, 1);
    assert_eq!(d.run.money, m, "no stipend");
}

#[test]
fn heat_lean_the_foundry_has_less_power() {
    let cold = Defense::new(Class::Foundry, 1, 49);
    let hot = Defense::start(Class::Foundry, 1, 49, 8);
    assert_eq!(hot.power_free(), cold.power_free() - 2);
    assert_eq!(hot.run.lead_cap() + 2, cold.run.lead_cap(), "and the run's leadership 2 less");
}

#[test]
fn a_wave_down_to_a_quarter_is_broken_and_the_rest_run() {
    let mut d = Defense::new(Class::Foundry, 1, 51);
    while d.wave == 0 || !d.pending.is_empty() {
        d.step();
    }
    d.next_wave = u32::MAX;
    let foes: Vec<usize> = (0..d.bt.units.len()).filter(|&k| d.bt.units[k].side == 1 && d.bt.units[k].present()).collect();
    let n = foes.len();
    let keep = n / 4;
    assert!(keep >= 2, "a wave big enough: {n}");
    // one more than a quarter standing: not broken yet
    for &k in &foes[..n - keep - 1] {
        d.bt.hurt(k, 100_000, sim::model::Dmg::Blunt);
    }
    d.step();
    assert_eq!(d.broken, 0, "{} of {n} stand", keep + 1);
    // a quarter: broken, the rest run
    d.bt.hurt(foes[n - keep - 1], 100_000, sim::model::Dmg::Blunt);
    d.step();
    assert_eq!(d.broken, 1);
    let left: Vec<usize> = foes[n - keep..].iter().copied().filter(|&k| d.bt.units[k].present()).collect();
    assert!(!left.is_empty() && left.iter().all(|&k| d.bt.units[k].fleeing), "the rest run");
}

#[test]
fn the_architects_walls_do_not_wall_up_the_base() {
    let mut d = Defense::new(Class::Foundry, 3, 53);
    let laid = |d: &Defense| d.bt.units.iter().filter(|u| u.side == 0 && u.present() && u.t.has(Trait::Wall) && !u.t.has(Trait::Building)).count();
    let mut most = 0;
    while d.wave < 8 && !d.over {
        d.bot();
        d.step();
        most = most.max(laid(&d));
    }
    assert!(most > 4 && most <= sim::battle::WALLS_STANDING, "his blueprint and masons' walls standing at most: {most}");
    // and he builds a quarter cheaper
    let other = Defense::new(Class::Foundry, 1, 53);
    assert_eq!(d.price("bashnya"), other.price("bashnya") * 3 / 4);
}

// ---------------------------------------------------------------- the waves grow: roles, ranks, the factions' growth

/// Steps the battle until `done` or `n` rounds have passed.
fn rounds_until(bt: &mut sim::Battle, n: u32, done: impl Fn(&sim::Battle) -> bool) {
    for _ in 0..n {
        if done(bt) {
            return;
        }
        bt.step();
    }
}

#[test]
fn the_siege_goes_for_the_buildings_not_the_bodies() {
    for siege in [true, false] {
        let mut bt = sim::Battle::new(5).endless();
        let forge = bt.place(0, sim::data::building("gorn").body.clone(), 2, 4);
        let mut still = sim::data::osob();
        still.speed = 0;
        let body = bt.place(0, still, 12, 22);
        let mut bear = sim::data::unit("medved");
        bear.hp = 500;
        if !siege {
            bear.traits.retain(|t| *t != Trait::Siege);
        }
        let b = bt.place(1, bear, 24, 12);
        let first = bt.dist(b, forge) < bt.dist(b, body);
        assert!(!first, "the body is nearer");
        rounds_until(&mut bt, 40, |bt| bt.dist(b, forge) <= 1 || bt.dist(b, body) <= 1);
        if siege {
            assert!(bt.dist(b, forge) <= 1, "the siege bear at the forge, past the body");
        } else {
            assert!(bt.dist(b, body) <= 1, "a bear goes for the nearest body");
        }
    }
}

#[test]
fn the_siege_strikes_a_building_twice_as_hard() {
    let mut dealt = [0, 0];
    for (k, siege) in [true, false].into_iter().enumerate() {
        for seed in 0..20 {
            let mut bt = sim::Battle::new(seed).endless();
            let mut wall = sim::data::building("stena").body.clone();
            wall.hp = 10_000;
            wall.armor = 0;
            let w = bt.place(0, wall, 10, 10);
            let mut bear = sim::data::unit("medved");
            if !siege {
                bear.traits.retain(|t| *t != Trait::Siege);
            }
            bt.place(1, bear, 12, 10);
            for _ in 0..6 {
                bt.step();
            }
            dealt[k] += 10_000 - bt.units[w].hp;
        }
    }
    let ratio = dealt[0] as f32 / dealt[1].max(1) as f32;
    assert!((1.6..2.4).contains(&ratio), "twice as hard: {dealt:?}");
}

#[test]
fn the_raiders_fly_over_for_the_rear_and_the_shooters_aim_at_the_towers() {
    // a crow: past the tower and the bodies, to the forge behind
    let mut bt = sim::Battle::new(7).endless();
    let tower = bt.place(0, sim::data::building("bashnya").body.clone(), 8, 12);
    let forge = bt.place(0, sim::data::building("gorn").body.clone(), 1, 20);
    let mut crow = sim::data::unit("voronyo");
    crow.hp = 500;
    let c = bt.place(1, crow, 20, 12);
    rounds_until(&mut bt, 30, |bt| bt.dist(c, forge) <= 1);
    assert!(bt.dist(c, forge) <= 1, "the raider at the rear: {} from the tower", bt.dist(c, tower));
    // a crossbowman with a forge nearer and a tower farther, both in reach: the tower takes the bolts
    let mut bt = sim::Battle::new(9).endless();
    let mut t = sim::data::building("bashnya").body.clone();
    t.die = 1;
    t.bonus = -10;
    let tower = bt.place(0, t, 13, 14);
    let forge = bt.place(0, sim::data::building("gorn").body.clone(), 15, 10);
    let mut xb = sim::data::unit("arbaletchik");
    xb.speed = 0;
    bt.place(1, xb, 19, 10);
    let (th, fh) = (bt.units[tower].hp, bt.units[forge].hp);
    for _ in 0..6 {
        bt.step();
    }
    assert!(bt.units[tower].hp < th, "the tower shot at");
    assert_eq!(bt.units[forge].hp, fh, "the forge nearer, not shot at");
}

#[test]
fn a_wave_too_many_for_the_field_comes_half_as_many_twice_as_strong() {
    let mut d = Defense::new(Class::Swarm, 0, 51);
    d.curve.first *= 20.0;
    until_wave(&mut d, 1);
    let cap = sim::data::defense().wave_cap;
    assert!(d.rank >= 1, "a rank up");
    let bodies = d.bt.units.iter().filter(|u| u.side == 1).count() + d.pending.len();
    assert!(bodies <= cap, "{bodies} bodies, at most {cap}");
    let u = d.bt.units.iter().find(|u| u.side == 1 && u.t.name == "Скелет" || u.side == 1 && u.t.name == "Волк" || u.side == 1 && u.t.name == "Щитоносец");
    if let Some(u) = u {
        let key = match &*u.t.name {
            "Скелет" => "skelet",
            "Волк" => "volk",
            _ => "shchitonosets",
        };
        assert_eq!(u.t.hp, sim::data::unit(key).hp * (1 << d.rank), "twice the health a rank");
    }
}

#[test]
fn the_later_circles_bring_the_factions_new_fighters() {
    let mut d = Defense::new(Class::Foundry, 0, 53);
    let more = [(sim::data::unit("taran"), 1, 3)];
    let army = d.run.wave_army_with(Kind::Fight, 40.0, &more, &Default::default());
    assert!(army.iter().any(|t| t.name == "Таран" || t.name == "Костяной колосс" || t.name == "Вожак"), "a new fighter on the ladder");
    let plain = d.run.wave_army(Kind::Fight, 40.0);
    assert!(!plain.iter().any(|t| t.name == "Таран"), "not without");
    // the defense's own: from the second circle (wave 16) on
    let r = sim::data::defense();
    for f in ["order", "graveyard", "thicket"] {
        assert!(r.tiers[f].iter().all(|t| t.circle >= 2), "{f}: not before the second circle");
    }
}

#[test]
fn those_that_got_away_come_back_to_lead_the_squads() {
    // the faction of the first act: veterans of it waiting
    for seed in 0..40u64 {
        let mut d = Defense::new(Class::Foundry, 1, seed);
        let key = d.run.acts[0].clone();
        if key == "graveyard" {
            continue;
        }
        d.veterans.insert(key.clone(), 50);
        until_wave(&mut d, 1);
        let head = if key == "order" { Trait::Sergeant } else { Trait::Alpha };
        let wave: Vec<&sim::battle::Unit> = d.bt.units.iter().filter(|u| u.side == 1).collect();
        let n = wave.len() + d.pending.len();
        let heads = wave.iter().filter(|u| u.t.has(head)).count() + d.pending.iter().filter(|p| p.1.has(head)).count();
        assert!(heads >= 1, "{key}: the veterans lead");
        let planned = d.design.as_ref().and_then(|k| sim::data::defense().plans[&key].iter().find(|p| &p.key == k)).map_or(0, |p| p.heads);
        assert!(heads as f32 <= n as f32 * sim::data::defense().veterans + planned as f32 + 1.0, "{key}: at most a share: {heads} of {n}");
        assert!(!d.veterans.contains_key(&key), "come back once");
        return;
    }
    panic!("no seed with the Order or the Thicket first");
}

#[test]
fn a_squad_does_not_run_beside_its_sergeant() {
    let mut ran = [0, 0];
    for (k, sergeant) in [true, false].into_iter().enumerate() {
        for seed in 0..30 {
            let mut bt = sim::Battle::new(seed).endless();
            let mut s = sim::data::unit("pikiner");
            if sergeant {
                s.traits.push(Trait::Sergeant);
            }
            s.hp = 500;
            bt.place(1, s, 20, 10);
            let mut man = sim::data::unit("pikiner");
            man.hp = 500;
            let m = bt.place(1, man, 21, 10);
            // a terror beside the man
            let mut bear = sim::data::unit("medved");
            bear.traits.retain(|t| !matches!(t, Trait::Fear { .. }));
            bear.traits.push(Trait::Fear { die: 20, radius: 3 });
            bear.hp = 500;
            bt.place(0, bear, 23, 10);
            for _ in 0..3 {
                bt.step();
            }
            if bt.units[m].fleeing {
                ran[k] += 1;
            }
        }
    }
    assert_eq!(ran[0], 0, "beside the sergeant no one runs");
    assert!(ran[1] > 5, "without him they run: {ran:?}");
}

#[test]
fn the_dead_left_on_the_field_rise_with_the_graveyard() {
    for seed in 0..40u64 {
        let mut d = Defense::new(Class::Foundry, 1, seed);
        if d.run.acts[0] != "graveyard" {
            continue;
        }
        // men fallen on the field, one of them burnt
        let mut dead = vec![];
        for y in 0..8 {
            let u = d.bt.place(0, sim::data::unit("voin"), 12, 2 + 3 * y);
            d.bt.hurt(u, 1000, sim::model::Dmg::Slash);
            dead.push(u);
        }
        d.bt.units[dead[0]].spent = true;
        until_wave(&mut d, 1);
        let risen: Vec<&sim::battle::Unit> = d.bt.units.iter().filter(|u| u.side == 1 && u.t.has(Trait::Raised)).collect();
        assert!(!risen.is_empty(), "the dead rose");
        assert!(risen.len() <= 7, "not the one used up");
        assert!(dead[1..].iter().filter(|&&u| d.bt.units[u].spent).count() == risen.len(), "each rose from a corpse");
        assert_eq!(d.stats.risen as usize, risen.len());
        return;
    }
    panic!("no seed with the Graveyard first");
}

#[test]
fn the_bone_colossus_takes_in_the_dead() {
    let mut bt = sim::Battle::new(3).endless();
    let c = bt.place(1, sim::data::unit("kostyanoy_koloss"), 20, 10);
    let u = bt.place(0, sim::data::unit("voin"), 18, 10);
    bt.hurt(u, 1000, sim::model::Dmg::Slash);
    let hp = bt.units[c].hp;
    bt.step();
    assert!(bt.units[u].spent, "taken in");
    assert_eq!(bt.units[c].hp, hp + 10, "and it grew");
}

#[test]
fn the_bot_sees_some_get_away() {
    let mut d = Defense::new(Class::Foundry, 1, 61);
    d.play_bot(8, 8 * 60);
    assert!(d.stats.escaped > 0, "the routed run off the field");
}

// ---------------------------------------------------------------- the plans of the waves, the bosses' ways

#[test]
fn the_next_wave_and_its_plan_are_known_before_it_comes() {
    let mut d = Defense::new(Class::Foundry, 1, 71);
    for n in 1..=6u32 {
        let c = d.coming();
        assert_eq!(c.wave, n);
        until_wave(&mut d, n);
        assert_eq!(d.design, c.design, "wave {n} goes by the plan shown");
        assert_eq!(c.kind == Kind::Boss, d.design.is_none(), "a boss's wave has no plan, the rest have");
        let plans = &sim::data::defense().plans[&c.faction];
        if let Some(p) = &c.design {
            assert!(plans.iter().any(|q| &q.key == p), "{p} is {}'s", c.faction);
        }
    }
}

/// A defense whose first wave is of `faction`, by `plan`.
fn first_wave_by(faction: &str, plan: &str, seed: u64) -> Defense {
    let mut d = Defense::new(Class::Foundry, 1, seed);
    for k in 0..3 {
        d.run.acts[k] = ["order", "graveyard", "thicket"].iter().cycle().skip_while(|f| **f != faction).nth(k).unwrap().to_string();
    }
    d.next_design = Some(plan.into());
    d.curve.first *= 4.0;
    until_wave(&mut d, 1);
    d
}

#[test]
fn a_plan_shapes_its_wave() {
    // the wedge: all of it at a band of six rows, two sergeants at its head
    let d = first_wave_by("order", "wedge", 73);
    let ys: Vec<i32> = d.bt.units.iter().filter(|u| u.side == 1).map(|u| u.y).collect();
    let (lo, hi) = (ys.iter().min().unwrap(), ys.iter().max().unwrap() + 1);
    assert!(hi - lo <= 12, "a wedge, a round after it came on at six rows: rows {lo}..{hi}");
    let heads = d.bt.units.iter().filter(|u| u.side == 1 && u.t.has(Trait::Sergeant)).count() + d.pending.iter().filter(|p| p.1.has(Trait::Sergeant)).count();
    assert!(heads >= 2, "its sergeants: {heads}");
    // the raid: crows the most of it
    let d = first_wave_by("thicket", "raid", 75);
    let all: Vec<&str> = d.bt.units.iter().filter(|u| u.side == 1).map(|u| u.t.name.as_ref()).chain(d.pending.iter().map(|p| p.1.name.as_ref())).collect();
    let crows = all.iter().filter(|n| **n == "Вороньё").count();
    assert!(crows * 2 > all.len(), "a raid of crows: {crows} of {}", all.len());
    // the siege: a ram in the first circle
    let d = first_wave_by("order", "siege", 77);
    let rams = d.bt.units.iter().filter(|u| u.side == 1 && u.t.name == "Таран").count() + d.pending.iter().filter(|p| p.1.name == "Таран").count();
    assert!(rams >= 1, "the siege brings its rams");
}

#[test]
fn the_master_musters_and_the_lord_of_the_thicket_roots() {
    let r = sim::data::defense();
    for (faction, seed) in [("order", 81u64), ("thicket", 83)] {
        let mut d = Defense::new(Class::Foundry, 1, seed);
        for k in 0..3 {
            d.run.acts[k] = ["order", "graveyard", "thicket"].iter().cycle().skip_while(|f| **f != faction).nth(k).unwrap().to_string();
        }
        until_wave(&mut d, 5);
        d.next_wave = u32::MAX;
        steps(&mut d, 2 * r.muster_every.max(r.roots_every));
        if faction == "order" {
            assert!(d.stats.mustered >= r.muster.len() as u32, "the Master's squads came");
        } else {
            assert!(d.stats.rooted >= 1, "the roots broke up under the base");
        }
    }
}
