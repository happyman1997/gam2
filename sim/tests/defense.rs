//! The defense (docs/DEFENSE.md): the endless battle at the base, its waves, its buildings, its orders.

use sim::battle::{AURA_COVER, AURA_FIRE, AURA_REACH, HOLD_X, ZONE};
use sim::defense::{Defense, Order, Src, ELITE_AT};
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
fn the_fallen_pay_half_their_worth_and_leave_the_rest_lying() {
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
    // its bodies are worth `bounty` together (those that fled pay nothing): half of it at once, no one to take the
    // rest; its coming pays `stipend`, its breaking `wave_bonus` and the metal unspent
    let kills = d.stats.income[Src::Kills as usize];
    assert!(kills >= r.bounty * r.kill_share / 2.0 && kills <= r.bounty * r.kill_share + 0.01, "kills {kills}");
    assert_eq!(d.stats.income[Src::Loot as usize], 0.0, "no yard: no trophies taken");
    let lying: Vec<usize> = (0..d.bt.units.len()).filter(|&k| d.trophy(k) > 0.0).collect();
    assert!(!lying.is_empty(), "the trophies lie on the corpses");
    assert_eq!(d.stats.income[Src::Waves as usize], (r.stipend + r.wave_bonus) as f32);
    let earned = d.run.money - start;
    assert_eq!(earned, d.stats.earned);
    // …and lost as they lie too long
    steps(&mut d, r.loot_rounds);
    assert!(lying.iter().all(|&k| d.trophy(k) == 0.0));
}

/// Kills every body of the player's army (their bodies go back to the core) — the waves come up to the base.
fn army_off(d: &mut Defense) {
    for u in 0..d.bt.units.len() {
        let v = &d.bt.units[u];
        if v.side == 0 && v.present() && v.t.is_army() {
            d.bt.hurt(u, 100_000, sim::model::Dmg::Blunt);
        }
    }
}

/// A dummy enemy that stands where it is put: a pikeman with no speed and a lot of health.
fn dummy(d: &mut Defense, x: i32, y: i32) -> usize {
    let mut t = sim::data::unit("pikiner");
    t.speed = 0;
    t.hp = 1000;
    t.morale = 99;
    d.bt.place(1, t, x, y)
}

#[test]
fn the_scrap_yard_takes_the_trophies_off_the_corpses_round_it() {
    let mut d = Defense::new(Class::Foundry, 1, 33);
    d.run.money = 1000;
    let (yx, yy) = (0..ZONE).rev().flat_map(|x| (10..20).map(move |y| (x, y))).find(|&(x, y)| d.can_build("sklad", x, y)).expect("room");
    assert!(d.order(Order::Build { key: "sklad".into(), x: yx, y: yy }));
    let yard = d.buildings.last().unwrap().unit;
    // every enemy that comes within 3 of the yard falls there
    let mut fallen = vec![];
    while fallen.len() < 4 && d.bt.round < 400 && !d.over {
        army_off(&mut d);
        d.step();
        for u in 0..d.bt.units.len() {
            if d.bt.units[u].side == 1 && d.bt.units[u].present() && d.bt.dist(yard, u) <= 3 {
                d.bt.hurt(u, 100_000, sim::model::Dmg::Pierce);
                fallen.push(u);
            }
        }
    }
    assert!(fallen.len() >= 4, "the waves came up to the yard: {}", fallen.len());
    // 3 a round
    steps(&mut d, fallen.len() as u32 / 3 + 2);
    for &u in &fallen {
        assert!(d.bt.units[u].spent, "taken for scrap: it rises no more");
        assert_eq!(d.trophy(u), 0.0);
    }
    assert!(d.stats.income[Src::Loot as usize] > 0.0, "the trophies paid");
}

#[test]
fn a_wave_broken_pays_for_the_metal_unspent() {
    let mut d = Defense::new(Class::Foundry, 0, 33);
    let r = sim::data::defense();
    d.run.money = 1000;
    until_wave(&mut d, 1);
    d.next_wave = u32::MAX;
    while d.broken == 0 && !d.over && d.bt.round < 300 {
        d.step();
    }
    assert_eq!(d.stats.income[Src::Interest as usize], r.interest_cap as f32, "at most the cap");
    let mut d = Defense::new(Class::Foundry, 0, 33);
    until_wave(&mut d, 1);
    d.next_wave = u32::MAX;
    while d.broken == 0 && !d.over && d.bt.round < 300 {
        d.run.money = 3 * r.interest_per + 2;
        d.step();
    }
    assert_eq!(d.stats.income[Src::Interest as usize], 3.0, "1 for every `interest_per`");
}

#[test]
fn a_wave_called_comes_now_and_pays_for_the_rounds_sooner() {
    let mut d = Defense::new(Class::Swarm, 0, 5);
    let r = sim::data::defense();
    until_wave(&mut d, 1);
    let gain = d.call_gain();
    assert_eq!(gain, d.next_wave - d.bt.round - 1);
    assert!(gain > 0);
    let money = d.run.money;
    assert!(d.order(Order::Call));
    assert_eq!(d.run.money, money + (gain as f32 * r.call_pay) as i32);
    assert_eq!(d.call_gain(), 0, "called already");
    assert!(!d.order(Order::Call));
    d.step();
    assert_eq!(d.wave, 2, "it came at once — two waves on the field");
    assert_eq!(d.stats.called, 1);
}

#[test]
fn a_ruin_is_built_again_at_its_level_and_a_foundrys_leaves_scrap_lying() {
    let mut d = Defense::new(Class::Foundry, 1, 7);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = free(&d, "stena");
    assert!(d.order(Order::Build { key: "stena".into(), x, y }));
    let b = d.buildings.len() - 1;
    assert!(d.order(Order::Upgrade { b }));
    let u = d.buildings[b].unit;
    let hp = d.bt.units[u].t.hp;
    assert!(!d.order(Order::Restore { b }), "it stands");
    d.bt.hurt(u, 100_000, sim::model::Dmg::Blunt);
    d.step();
    assert!(d.buildings[b].ruined);
    // a wall worth 5 and 10 for its level II: a quarter of it lies as scrap where it stood (a yard takes it), half of
    // it to build again
    assert_eq!(d.trophy(u), 15.0 * 0.25);
    assert_eq!(d.restore_price(b), 8);
    let money = d.run.money;
    assert!(d.order(Order::Restore { b }));
    assert_eq!(d.run.money, money - 8);
    let nu = d.buildings[b].unit;
    assert_eq!((d.buildings[b].level, d.bt.units[nu].t.hp, d.bt.units[nu].hp), (2, hp, hp));
    assert_eq!(d.stats.restored, 1);
    // the swarm's ruins leave nothing
    let mut s = Defense::new(Class::Swarm, 0, 7);
    s.next_wave = u32::MAX;
    s.run.money = 1000;
    let (x, y) = free(&s, "val");
    assert!(s.order(Order::Build { key: "val".into(), x, y }));
    let u = s.buildings.last().unwrap().unit;
    s.bt.hurt(u, 100_000, sim::model::Dmg::Blunt);
    s.step();
    assert_eq!(s.trophy(u), 0.0);
}

/// A building of `key` over vein `v` (somewhere its cells cover it), if it may go there.
fn over_vein(d: &Defense, key: &str, v: usize) -> Option<(i32, i32)> {
    let (vx, vy, _) = d.veins[v];
    (vy - 1..=vy).flat_map(|y| (vx - 1..=vx).map(move |x| (x, y))).find(|&(x, y)| d.can_build(key, x, y))
}

#[test]
fn a_mine_goes_over_a_vein_and_pays_as_every_wave_comes_more_beside_a_forge() {
    let mut d = Defense::new(Class::Foundry, 1, 11);
    let r = sim::data::defense();
    assert_eq!(d.veins.len(), r.veins.len());
    for (i, &(x, _, rich)) in d.veins.iter().enumerate() {
        assert!(x >= r.veins[i].from && x <= r.veins[i].to && rich == r.veins[i].rich);
    }
    assert!(d.veins.iter().map(|v| v.2).max() > d.veins.iter().map(|v| v.2).min(), "the nearer the edge, the richer");
    d.run.money = 1000;
    // off a vein: no
    let off = (0..ZONE - 1).flat_map(|x| (0..29).map(move |y| (x, y))).find(|&(x, y)| d.vein_at(x, y, 2).is_none() && d.can_build("stena", x, y)).unwrap();
    assert!(!d.can_build("shakhta", off.0, off.1));
    let v = d.veins.iter().position(|v| v.2 == 6).unwrap();
    let (x, y) = over_vein(&d, "shakhta", v).expect("room over the vein");
    assert!(d.order(Order::Build { key: "shakhta".into(), x, y }));
    until_wave(&mut d, 1);
    assert_eq!(d.stats.income[Src::Mines as usize], 6.0);
    // Плавка: beside a forge, half again
    let g = [(x + 2, y), (x - 2, y), (x, y + 2), (x, y - 2)].into_iter().find(|&(gx, gy)| d.can_build("gorn", gx, gy)).expect("room beside");
    assert!(d.order(Order::Build { key: "gorn".into(), x: g.0, y: g.1 }));
    until_wave(&mut d, 2);
    assert_eq!(d.stats.income[Src::Mines as usize], 6.0 + 9.0);
}

#[test]
fn the_swarms_root_eater_needs_its_chain_and_feeds_the_clutch_and_the_rampart() {
    let mut d = Defense::new(Class::Swarm, 0, 11);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    // a vein beside the hive, one far from it
    let core = d.core();
    let (cx, cy, cf) = (d.bt.units[core].x, d.bt.units[core].y, d.bt.units[core].fp());
    d.veins = vec![(cx + cf + 1, cy + 1, 2), (ZONE - 2, 2, 4)];
    assert!(over_vein(&d, "korneed", 1).is_none(), "far from the chain: no");
    let (x, y) = over_vein(&d, "korneed", 0).expect("beside the hive");
    assert!(d.order(Order::Build { key: "korneed".into(), x, y }));
    let k = d.buildings.last().unwrap().unit;
    // Сытая кладка, Корни: a clutch and a rampart beside it
    let beside = |d: &Defense, key: &str| {
        (0..ZONE).flat_map(|x| (0..30).map(move |y| (x, y))).find(|&(x, y)| d.can_build(key, x, y) && sim::battle::rect_dist(x, y, 2, d.bt.units[k].x, d.bt.units[k].y, 2) <= 1)
    };
    let (vx, vy) = beside(&d, "val").expect("room beside");
    assert!(d.order(Order::Build { key: "val".into(), x: vx, y: vy }));
    let val = d.buildings.len() - 1;
    let hp = d.bt.units[d.buildings[val].unit].t.hp;
    until_wave(&mut d, 1);
    assert_eq!(d.stats.income[Src::Mines as usize], 2.0);
    let u = d.buildings[val].unit;
    assert_eq!((d.buildings[val].grown, d.bt.units[u].t.hp), (1, hp + hp / 10), "the rampart grew");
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
fn the_bot_builds_again_what_fell_where_it_stood() {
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
    // the bot builds the ruin again where it stood (half its price), before anything new
    let (x, y) = (d.bt.units[u].x, d.bt.units[u].y);
    d.run.money = 1000;
    d.bot();
    assert!(!d.buildings[wall].ruined, "the fallen wall first");
    let nu = d.buildings[wall].unit;
    assert_ne!(nu, u);
    assert_eq!((d.bt.units[nu].x, d.bt.units[nu].y), (x, y));
    assert_eq!(d.bt.units[nu].hp, d.bt.units[nu].t.hp);
    assert!(d.orders.iter().any(|o| o.1 == Order::Restore { b: wall }));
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
    // the dock makes half his own health again (the welding, on top, is not made more)
    let own = sim::data::unit("otets_kolossa").hp;
    let (x, y) = free(&d, "dok");
    assert!(d.order(Order::Build { key: "dok".into(), x, y }));
    assert_eq!((d.bt.units[c].t.hp, d.bt.units[c].t.bonus), (hp + own / 2, bonus + 2), "the dock I: half his health again, +2 to his blow");
    let b = d.buildings.iter().position(|b| b.key == "dok").unwrap();
    assert!(d.order(Order::Upgrade { b }));
    assert_eq!((d.bt.units[c].t.hp, d.bt.units[c].t.bonus), (hp + own * 2 / 2, bonus + 4), "the dock II");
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
fn the_incubator_hatches_and_makes_the_clutches_beside_it_lay_more() {
    // the incubator nowhere, beside the clutch, away from it (above the hive)
    let hatched = |incubator: Option<(i32, i32)>| {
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
        if let Some((dx, dy)) = incubator {
            let (x, y) = (cx + dx, cy + dy);
            assert!(d.order(Order::Build { key: "inkubator".into(), x, y }), "the incubator at {x},{y}");
        }
        let before = d.stats.hatched;
        d.step();
        d.stats.hatched - before
    };
    let none = hatched(None);
    assert_eq!(hatched(Some((6, 0))), none + 2, "the incubator I: one of its own, one more of the clutch beside it");
    assert_eq!(hatched(Some((0, -2))), none + 1, "away from the clutch: its own alone");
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
    // the Devourer's stomach: a corpse near it is a meal for him (the swarm at its limit: nothing hatched counts the
    // arrived one along — the deeds count every body first)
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

/// A cell with no one on the field within 3 of it, and the building `far` more than 8 off: a corpse put there is
/// nobody's meal but the bodies put beside it.
fn lonely(d: &Defense, far: Option<usize>) -> (i32, i32) {
    (2..ZONE - 2).flat_map(|x| (3..27).map(move |y| (x, y))).find(|&(x, y)| {
        d.bt.units.iter().all(|u| !u.present() || sim::battle::rect_dist(x - 1, y - 1, 3, u.x, u.y, u.fp()) > 3)
            && far.is_none_or(|b| sim::battle::rect_dist(x, y, 1, d.bt.units[b].x, d.bt.units[b].y, d.bt.units[b].fp()) > 8)
    }).expect("an empty corner")
}

/// Two corpses side by side — an enemy's and one of the swarm's own — with a body of the swarm beside each.
fn a_table(d: &mut Defense, far: Option<usize>) -> ([usize; 2], [usize; 2]) {
    let (x, y) = lonely(d, far);
    let foe = d.bt.place(1, sim::data::unit("mechnik"), x, y);
    let own = d.bt.place(0, sim::data::osob(), x - 1, y);
    d.bt.hurt(foe, 100_000, sim::model::Dmg::Blunt);
    d.bt.hurt(own, 100_000, sim::model::Dmg::Blunt);
    let a = d.bt.place(0, sim::data::osob(), x, y + 1);
    let b = d.bt.place(0, sim::data::osob(), x - 1, y - 1);
    ([foe, own], [a, b])
}

#[test]
fn the_devourers_swarm_eats_its_fallen_where_they_lie_while_the_stomach_stands() {
    let base = sim::data::osob().hp;
    // Пир: each body eats a corpse beside it — the enemy's and its own kind's — and grows a stage: half its health
    // more, healed by as much
    let mut d = Defense::new(Class::Swarm, 2, 73);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = free(&d, "zheludok");
    assert!(d.order(Order::Build { key: "zheludok".into(), x, y }));
    let stomach = d.buildings.last().unwrap().unit;
    let (dead, bodies) = a_table(&mut d, Some(stomach));
    d.step();
    for k in dead {
        assert!(d.bt.units[k].spent && !d.bt.units[k].on_field, "eaten where it lay: gone, it rises no more");
    }
    for b in bodies {
        let u = &d.bt.units[b];
        assert_eq!((u.growth, u.t.hp), (1, base + base / 2), "a stage grown");
        assert_eq!(u.hp, u.t.hp, "healed by as much");
    }
    // a stomach of I: a stage a wave, no more
    let b = bodies[0];
    let (bx, by) = (d.bt.units[b].x, d.bt.units[b].y);
    let more = d.bt.place(1, sim::data::unit("mechnik"), bx + 1, by);
    d.bt.hurt(more, 100_000, sim::model::Dmg::Blunt);
    d.step();
    assert!(d.bt.units[more].on_field, "the stomach's level of stages and no more");
    assert_eq!(d.bt.units[b].growth, 1);
    // what is eaten is laid again: two meals, a body out of the hive (room made under the limit: the swarm taken off
    // the field, no corpses left of it)
    let hatched = |table: bool| {
        let mut d = Defense::new(Class::Swarm, 2, 79);
        d.next_wave = u32::MAX;
        d.run.money = 1000;
        let (x, y) = free(&d, "zheludok");
        assert!(d.order(Order::Build { key: "zheludok".into(), x, y }));
        let stomach = d.buildings.last().unwrap().unit;
        for u in 0..d.bt.units.len() {
            let v = &d.bt.units[u];
            if v.side == 0 && v.present() && v.t.is_army() && !v.t.has(Trait::Leader) {
                d.bt.withdraw(u);
            }
        }
        if table {
            a_table(&mut d, Some(stomach));
        }
        d.step();
        d.stats.hatched
    };
    assert_eq!(hatched(true), hatched(false) + 1, "two meals, one body laid");
    // no stomach — no feast; nor for the Mother's swarm
    for leader in [2usize, 0] {
        let mut d = Defense::new(Class::Swarm, leader, 75);
        d.next_wave = u32::MAX;
        let (dead, bodies) = a_table(&mut d, None);
        d.step();
        assert!(dead.iter().all(|&k| d.bt.units[k].on_field), "leader {leader}: left lying");
        assert!(bodies.iter().all(|&b| d.bt.units[b].growth == 0));
    }
}

/// A cell no one stands on, `r` cells off `(x, y, f)`'s footprint.
fn empty_near(d: &Defense, x: i32, y: i32, f: i32, r: i32) -> (i32, i32) {
    (x - r..x + f + r).flat_map(|cx| (y - r..y + f + r).map(move |cy| (cx, cy))).find(|&(cx, cy)| {
        (1..sim::battle::W - 1).contains(&cx) && (1..sim::battle::H - 1).contains(&cy)
            && sim::battle::rect_dist(x, y, f, cx, cy, 1) == r
            && d.bt.units.iter().all(|u| !u.present() || sim::battle::rect_dist(cx, cy, 1, u.x, u.y, u.fp()) > 0)
    }).expect("room near")
}

/// Голод ведёт: with no enemy near, a hungry body of the Devourer's swarm goes for a corpse lying within four cells and
/// eats it; the Devourer eats at the feast himself, and a meal of his swarm eaten beside him is his too (Одна глотка).
#[test]
fn the_hungry_go_to_the_meat_and_the_devourer_eats_with_his_swarm() {
    let mut d = Defense::new(Class::Swarm, 2, 83);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = free(&d, "zheludok");
    assert!(d.order(Order::Build { key: "zheludok".into(), x, y }));
    let stomach = d.buildings.last().unwrap().unit;
    d.step();
    assert!(!d.bt.larder.is_empty(), "the feast laid out for the battle");
    // a body three cells off a corpse walks to it and eats it
    let (x, y) = lonely(&d, Some(stomach));
    let meat = d.bt.place(1, sim::data::unit("mechnik"), x + 1, y);
    d.bt.hurt(meat, 100_000, sim::model::Dmg::Blunt);
    let body = d.bt.place(0, sim::data::osob(), x - 2, y);
    let far = |d: &Defense| sim::battle::rect_dist(d.bt.units[body].x, d.bt.units[body].y, 1, x + 1, y, 1);
    let was = far(&d);
    d.step();
    assert!(far(&d) < was, "the hungry body went for the meat: {} → {}", was, far(&d));
    for _ in 0..4 {
        d.step();
    }
    assert!(d.bt.units[meat].spent, "the meat eaten");
    // the Devourer at the feast: a corpse beside him his meal, and one eaten by his swarm beside him his too
    let dv = (0..d.bt.units.len()).find(|&k| d.bt.units[k].present() && d.bt.units[k].side == 0 && d.bt.units[k].t.has(Trait::Leader)).unwrap();
    // his swarm round him taken off the field, to make room at his table
    for u in 0..d.bt.units.len() {
        let v = &d.bt.units[u];
        if v.side == 0 && v.present() && v.t.is_army() && !v.t.has(Trait::Leader) && d.bt.dist(dv, u) <= 5 {
            d.bt.withdraw(u);
        }
    }
    let (vx, vy, vf) = (d.bt.units[dv].x, d.bt.units[dv].y, d.bt.units[dv].fp());
    let (cx, cy) = empty_near(&d, vx, vy, vf, 1);
    // (one of his own: an enemy falling beside him he eats as it falls, the feast or not)
    let his = d.bt.place(0, sim::data::osob(), cx, cy);
    d.bt.hurt(his, 100_000, sim::model::Dmg::Blunt);
    let (ex, ey) = empty_near(&d, vx, vy, vf, 3);
    let (mx, my) = empty_near(&d, ex, ey, 1, 1);
    let theirs = d.bt.place(1, sim::data::unit("mechnik"), mx, my);
    d.bt.hurt(theirs, 100_000, sim::model::Dmg::Blunt);
    let eater = d.bt.place(0, sim::data::osob(), ex, ey);
    let meals = d.bt.units[dv].meals;
    d.step();
    assert!(d.bt.units[his].spent && d.bt.units[theirs].spent, "both eaten");
    assert_eq!(d.bt.units[eater].growth, 1);
    assert_eq!(d.bt.units[dv].meals, meals + 2, "his meal and his swarm's beside him");
    // the stomach ruined: the feast over, nothing laid out
    d.bt.hurt(stomach, 100_000, sim::model::Dmg::Blunt);
    d.step();
    assert!(d.bt.larder.is_empty(), "no stomach, no feast");
}

#[test]
fn the_feast_is_digested_with_its_wave() {
    let mut d = Defense::new(Class::Swarm, 2, 77);
    d.run.money = 1000;
    let (x, y) = free(&d, "zheludok");
    assert!(d.order(Order::Build { key: "zheludok".into(), x, y }));
    let (mut fed, mut broken) = (false, false);
    while d.broken < 2 && !d.over && d.bt.round < 600 {
        let was = d.broken;
        d.bot();
        d.step();
        let osob = sim::data::osob().name;
        let bodies: Vec<&sim::battle::Unit> = d.bt.units.iter().filter(|u| u.side == 0 && u.present() && u.t.is_army() && !u.t.has(Trait::Leader)).collect();
        fed |= bodies.iter().any(|u| u.growth > 0);
        if d.broken > was {
            broken = true;
            assert!(bodies.iter().all(|u| u.growth == 0), "a wave broken: the stages gone");
            let hp: Vec<i32> = bodies.iter().filter(|u| u.t.name == osob).map(|u| u.t.hp).collect();
            assert!(hp.windows(2).all(|w| w[0] == w[1]), "every body made again as it hatches: {hp:?}");
            assert!(bodies.iter().all(|u| u.hp <= u.t.hp));
        }
    }
    assert!(fed && broken, "the swarm fed on the field and a wave was broken: {fed} {broken}");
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
        // an elite is a fifth stronger, as in the run (Heat: twin — `heat.twin_elite` instead); a boss a third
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
    assert_eq!(r(hot.budget(4, Kind::Fight), cold.budget(4, Kind::Fight)), 1.1, "horde: a fight a tenth more");
    // the elite and the boss by their own burdens, horde not on top
    assert_eq!(r(hot.budget(5, Kind::Boss), cold.budget(5, Kind::Boss)), r(h.tyrant, 1.0), "tyrant: a boss more");
    assert_eq!(r(hot.budget(3, Kind::Elite), cold.budget(3, Kind::Elite)), r(h.twin_elite / 1.2, 1.0), "twin: an elite more");
    // dear: the base's prices `dear` tenths, the fraction dropped — the small ones not a fifth or a third dearer for a
    // tenth
    let dear = |p: i32| p * h.dear as i32 / 10;
    assert!(dear(10) > 10, "a tenth dearer from ten on");
    for k in ["bashnya", "stena", "gorn", "stapel"] {
        assert_eq!(hot.price(k), dear(cold.price(k)), "{k}");
    }
    for k in ["strazh", "mekhanik"] {
        assert_eq!(hot.cast_price(k), dear(cold.cast_price(k)), "{k}");
    }
    assert_eq!(hot.price("stena"), cold.price("stena"), "a wall for 5 stays 5");
    // greed: what the enemy pays is less — the waves called sooner too
    let (mut a, mut b) = (cold, hot);
    let gain = a.call_gain();
    assert!(gain > 0 && gain == b.call_gain(), "the first wave can be called");
    let (ma, mb) = (a.run.money, b.run.money);
    assert!(a.order(Order::Call) && b.order(Order::Call));
    let pay = gain as f32 * sim::data::defense().call_pay;
    assert_eq!(a.run.money - ma, pay.floor() as i32);
    assert_eq!(b.run.money - mb, (pay * h.greed).floor() as i32);
    // but a wave's coming pays as much (cut too, it pushed the swarm over at its first boss)
    let (ma, mb) = (a.run.money, b.run.money);
    until_wave(&mut a, 1);
    until_wave(&mut b, 1);
    let s = sim::data::defense().stipend;
    assert_eq!(a.run.money - ma, s);
    assert_eq!(b.run.money - mb, s);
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
fn heat_scarce_the_trader_brings_one_good_less_and_a_wave_pays_half_as_it_comes() {
    let offers = |heat: u8| {
        let mut d = Defense::start(Class::Foundry, 1, 47, heat);
        while d.shop.is_none() && !d.over && d.bt.round < 600 {
            d.bot();
            d.step();
        }
        d.shop.expect("the trader has come").offers.len()
    };
    assert_eq!(offers(7), offers(0) - 1);
    let stipend = |scarce: bool| {
        let mut d = Defense::new(Class::Foundry, 1, 47);
        if scarce {
            d.run.curses.push(sim::run::Burden::Scarce);
        }
        until_wave(&mut d, 1);
        d.stats.income[Src::Waves as usize]
    };
    assert_eq!(stipend(true), stipend(false) / 2.0, "half the stipend");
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
    // (a golem's Щитовая стена, bought at the trader, lays its two past the limit: it is the module's, once)
    assert!(most > 4 && most <= sim::battle::WALLS_STANDING + 2, "his blueprint and masons' walls standing at most: {most}");
    // and he builds a quarter cheaper, rounded: a tower 8 for 10, a wall 4 for 5
    let other = Defense::new(Class::Foundry, 1, 53);
    assert_eq!((d.price("bashnya"), d.price("stena")), (8, 4));
    assert_eq!((other.price("bashnya"), other.price("stena")), (10, 5));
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

/// The first place beside building unit `k` (within a cell) a building of `key` may go.
fn beside_of(d: &Defense, key: &str, k: usize) -> (i32, i32) {
    let (kx, ky, kf) = (d.bt.units[k].x, d.bt.units[k].y, d.bt.units[k].fp());
    (0..ZONE)
        .flat_map(|x| (0..30).map(move |y| (x, y)))
        .find(|&(x, y)| d.can_build(key, x, y) && sim::battle::rect_dist(x, y, 2, kx, ky, kf) <= 1)
        .expect("room beside")
}

fn build(d: &mut Defense, key: &str, x: i32, y: i32) -> usize {
    assert!(d.order(Order::Build { key: key.into(), x, y }), "{key} at {x},{y}");
    d.buildings.last().unwrap().unit
}

#[test]
fn the_pairs_of_the_foundry_red_shot_and_the_drift() {
    let mut d = Defense::new(Class::Foundry, 1, 13);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    // Калёные ядра: a tower beside a forge shoots fire
    let tower = build(&mut d, "bashnya", 8, 4);
    let (x, y) = beside_of(&d, "gorn", tower);
    build(&mut d, "gorn", x, y);
    // Штрек: a wall beside a mine mends itself from the vein
    d.veins = vec![(4, 24, 3)];
    let (x, y) = over_vein(&d, "shakhta", 0).expect("room over the vein");
    let mine = build(&mut d, "shakhta", x, y);
    let (x, y) = beside_of(&d, "stena", mine);
    let wall = build(&mut d, "stena", x, y);
    d.bt.hurt(wall, 50, sim::model::Dmg::Blunt);
    let hp = d.bt.units[wall].hp;
    d.step();
    assert!(d.bt.units[tower].aura & AURA_FIRE != 0, "red-hot shot");
    assert_eq!(d.bt.units[wall].hp, hp + 3, "the wall mended from the vein");
}

#[test]
fn the_pairs_of_the_foundry_grapeshot_and_the_arrester() {
    for (with, want) in [("sklad", 3), ("generator", 2)] {
        let mut d = Defense::new(Class::Foundry, 1, 13);
        d.next_wave = u32::MAX;
        d.run.money = 1000;
        let tower = build(&mut d, "bashnya", 10, 4);
        let (x, y) = beside_of(&d, with, tower);
        build(&mut d, with, x, y);
        army_off(&mut d);
        // three enemies side by side, within 6 of the tower, far from the rest of the base (the middle one first: the
        // nearest the tower, it is the one shot)
        let foes: Vec<usize> = [4, 3, 5].into_iter().map(|y| dummy(&mut d, 13, y)).collect();
        steps(&mut d, 2);
        let hurt = foes.iter().filter(|&&f| d.bt.units[f].hp < 1000).count();
        assert!(hurt >= want, "{with}: {hurt} of them hurt");
    }
}

#[test]
fn the_inventors_tesla_tower_makes_the_gun_towers_near_it_arresters() {
    let mut d = Defense::new(Class::Foundry, 1, 13);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let tower = build(&mut d, "bashnya", 10, 4);
    let (x, y) = beside_of(&d, "tesla", tower);
    build(&mut d, "tesla", x, y);
    army_off(&mut d);
    let foes: Vec<usize> = [4, 3, 5].into_iter().map(|y| dummy(&mut d, 13, y)).collect();
    steps(&mut d, 2);
    // the tower's own shot, the bolt and its leap
    let hurt = foes.iter().filter(|&&f| d.bt.units[f].hp < 1000).count();
    assert!(hurt >= 2, "{hurt} of them hurt");
}

#[test]
fn a_gun_tower_fed_by_a_generator_and_the_tesla_tower_bolts_twice() {
    // what the tower does to three dummies in 6 rounds: fed by a generator alone, by it and the tesla tower
    let dealt = |tesla: bool| {
        let mut d = Defense::new(Class::Foundry, 1, 13);
        d.next_wave = u32::MAX;
        d.run.money = 1000;
        let tower = build(&mut d, "bashnya", 10, 4);
        let (x, y) = beside_of(&d, "generator", tower);
        build(&mut d, "generator", x, y);
        if tesla {
            let (x, y) = beside_of(&d, "tesla", tower);
            build(&mut d, "tesla", x, y);
        }
        army_off(&mut d);
        let foes: Vec<usize> = [4, 3, 5].into_iter().map(|y| dummy(&mut d, 13, y)).collect();
        steps(&mut d, 6);
        foes.iter().map(|&f| 1000 - d.bt.units[f].hp).sum::<i32>()
    };
    let (one, both) = (dealt(false), dealt(true));
    assert!(both > one * 5 / 4, "fed twice, the tower did {both} to {one}");
}

#[test]
fn the_scrap_heap_piles_what_finds_no_room_and_hurls_it() {
    use sim::defense::HEAP_MAX;
    // what the heap hurls at four dummies in 8 rounds, its pile as given
    let hurled = |pile: u32| {
        let mut d = Defense::new(Class::Foundry, 2, 55);
        d.next_wave = u32::MAX;
        d.run.money = 1000;
        build(&mut d, "svalka", 8, 2);
        let b = d.buildings.len() - 1;
        d.buildings[b].grown = pile;
        army_off(&mut d);
        let foes: Vec<usize> = [(13, 2), (13, 3), (14, 2), (14, 3)].into_iter().map(|(x, y)| dummy(&mut d, x, y)).collect();
        steps(&mut d, 8);
        (foes.iter().filter(|&&f| d.bt.units[f].hp < 1000).count(), foes.iter().map(|&f| 1000 - d.bt.units[f].hp).sum::<i32>())
    };
    let (bare, full) = (hurled(0), hurled(HEAP_MAX));
    assert!(bare.0 >= 3, "the heap hurls at the one it aims at and those beside it: {bare:?}");
    assert!(full.1 > bare.1 * 2, "a pile of {HEAP_MAX}, a harder throw: {full:?} to {bare:?}");
    // no room on any body of the base: every part goes on the pile, `HEAP_MAX` at most
    let mut d = Defense::new(Class::Foundry, 2, 55);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    build(&mut d, "svalka", 8, 2);
    let b = d.buildings.len() - 1;
    for u in &mut d.bt.units {
        if u.side == 0 {
            u.trophies = 2;
        }
    }
    for k in 0..HEAP_MAX + 2 {
        let foe = d.bt.arrive(1, sim::data::unit("volk"), 12, 2 + (k as i32 % 3), 3).unwrap();
        d.step();
        d.bt.hurt(foe, 100_000, sim::model::Dmg::Blunt);
        d.step();
    }
    assert_eq!(d.buildings[b].grown, HEAP_MAX, "the pile at most {HEAP_MAX}");
    // a level up keeps the pile
    assert!(d.order(Order::Upgrade { b }));
    assert_eq!(d.buildings[b].grown, HEAP_MAX);
}

#[test]
fn the_pair_of_the_foundry_remelting_a_slipway_beside_a_yard_casts_cheaper() {
    let mut d = Defense::new(Class::Foundry, 1, 13);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let slip = build(&mut d, "stapel", 6, 2);
    let (x, y) = beside_of(&d, "sklad", slip);
    build(&mut d, "sklad", x, y);
    // the foundry busy: the slipway casts it (the leadership to hold it)
    d.buildings[0].casting = Some(("strazh".into(), 100));
    d.run.lead_bonus += 20;
    let key = sim::defense::CASTABLE.into_iter().find(|k| d.can_cast(k)).expect("one to cast");
    let price = d.cast_price(key);
    assert!(d.order(Order::Cast { key: key.into() }));
    let money = d.run.money;
    d.step();
    // a third of its price back
    assert_eq!(d.run.money, money + price / 3);
}

#[test]
fn the_pair_of_the_swarm_ambush_a_body_leaps_out_of_the_rampart() {
    let mut d = Defense::new(Class::Swarm, 0, 13);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let core = d.core();
    let (x, y) = beside_of(&d, "val", core);
    let val = build(&mut d, "val", x, y);
    let (x, y) = beside_of(&d, "gnezdo", val);
    build(&mut d, "gnezdo", x, y);
    // the swarm under its limit, an enemy at the rampart
    army_off(&mut d);
    let (vx, vy) = (d.bt.units[val].x, d.bt.units[val].y);
    let spot = [(vx + 2, vy), (vx + 2, vy + 1), (vx, vy + 2), (vx, vy - 1)].into_iter().find(|&(x, y)| d.bt.fits(1, 3, x, y)).expect("room at it");
    dummy(&mut d, spot.0, spot.1);
    let hatched = d.stats.hatched;
    d.step();
    let r = sim::data::defense();
    assert!(d.stats.hatched > hatched + r.hatch, "the ambush: {} > {}", d.stats.hatched - hatched, r.hatch);
}

// ---------------------------------------------------------------- the bot's strategies (DEFENSE.md, «Шаг 4»)

#[test]
fn every_strategys_plan_is_of_its_class_and_its_pairs_are_its_own() {
    use sim::defense::Strategy;
    for class in [Class::Foundry, Class::Swarm] {
        let d = Defense::new(class, 1, 1);
        let ours: Vec<&str> = d.buildable().iter().map(|b| b.key.as_str()).collect();
        for s in Strategy::ALL {
            for e in s.plan(class) {
                for k in e.split('@') {
                    assert!(ours.contains(&k), "{:?} {}: {k} is not the class's", class, s.key());
                }
            }
        }
    }
}

#[test]
fn a_pair_goes_beside_its_partner() {
    use sim::defense::Strategy;
    let mut d = Defense::new(Class::Foundry, 1, 3);
    d.strategy = Strategy::Butcher;
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    for _ in 0..12 {
        d.bot();
        d.step();
    }
    let yards: Vec<usize> = d.buildings.iter().filter(|b| b.key == "sklad").map(|b| b.unit).collect();
    let towers: Vec<usize> = d.buildings.iter().filter(|b| b.key == "bashnya").map(|b| b.unit).collect();
    assert!(!yards.is_empty() && !towers.is_empty());
    assert!(towers.iter().any(|&t| yards.iter().any(|&y| d.bt.dist(t, y) <= 1)), "Картечь: a tower beside a yard");
}

#[test]
fn the_miser_keeps_its_money_and_calls_the_waves_sooner() {
    use sim::defense::Strategy;
    let r = sim::data::defense();
    let mut d = Defense::new(Class::Foundry, 1, 3);
    d.strategy = Strategy::Miser;
    d.run.money = 1000;
    d.play_bot(4, 400);
    assert!(d.stats.called > 0, "it called");
    assert!(d.stats.income[Src::Call as usize] > 0.0);
    // its base standing, it spends only what is past the reserve
    let mut d = Defense::new(Class::Foundry, 1, 3);
    d.strategy = Strategy::Miser;
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    for _ in 0..30 {
        d.bot();
        d.step();
    }
    assert!(d.buildings.len() >= 5);
    d.run.money = r.interest_per * r.interest_cap + 3;
    let before = d.buildings.len();
    d.bot();
    assert_eq!(d.buildings.len(), before, "nothing past the reserve");
    assert!(d.run.money >= r.interest_per * r.interest_cap);
}

#[test]
fn under_the_faction_the_counter_builds_after_its_plan() {
    use sim::defense::Strategy;
    assert_eq!(Strategy::against(Class::Foundry, "order"), Strategy::Miner);
    assert_eq!(Strategy::against(Class::Foundry, "graveyard"), Strategy::Butcher);
    assert_eq!(Strategy::against(Class::Swarm, "graveyard"), Strategy::Mixed);
    assert_eq!(Strategy::against(Class::Foundry, "thicket"), Strategy::Mixed);
    // every wave of the Order: the counter builds as the miner, a mine first after a tower
    let mut d = Defense::new(Class::Foundry, 1, 3);
    d.only_faction("order");
    assert_eq!(d.coming().faction, "order");
    d.strategy = Strategy::Counter;
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    for _ in 0..4 {
        d.bot();
        d.step();
    }
    let keys: Vec<&str> = d.buildings.iter().map(|b| b.key.as_str()).collect();
    assert_eq!(&keys[1..3], ["bashnya", "shakhta"], "{keys:?}");
}

#[test]
fn every_wave_of_one_faction() {
    let mut d = Defense::new(Class::Foundry, 1, 3);
    d.only_faction("thicket");
    until_wave(&mut d, 12);
    assert!(d.run.acts.iter().all(|k| k == "thicket"));
}

#[test]
fn the_swarms_miner_chains_its_chambers_to_a_far_vein() {
    use sim::defense::Strategy;
    let mut d = Defense::new(Class::Swarm, 0, 3);
    d.strategy = Strategy::Miner;
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    // one vein, far from the hive
    d.veins = vec![(ZONE - 2, 3, 8)];
    for _ in 0..40 {
        d.bot();
        d.step();
        if d.free_veins().is_empty() {
            break;
        }
    }
    assert!(d.free_veins().is_empty(), "a root-eater on the far vein: {:?}", d.buildings.iter().map(|b| &b.key).collect::<Vec<_>>());
}

#[test]
fn a_corpse_leaves_what_its_class_takes() {
    // the Foundry's yard takes the scrap of armor: a beast's hide leaves half
    let r = sim::data::defense();
    for (class, faction, whole) in [(Class::Foundry, "order", true), (Class::Foundry, "thicket", false), (Class::Swarm, "thicket", true)] {
        let mut d = Defense::new(class, 1, 3);
        d.only_faction(faction);
        until_wave(&mut d, 1);
        d.next_wave = u32::MAX;
        let mut seen = false;
        while !seen && d.bt.round < 200 && !d.over {
            d.step();
            for k in 0..d.bt.units.len() {
                let t = d.trophy(k);
                if t > 0.0 {
                    let a = d.bt.units[k].t.armor_type;
                    let full = r.spoils[if class == Class::Foundry { "foundry" } else { "swarm" }].contains(&a);
                    if full == whole {
                        seen = true;
                    }
                    assert!(t > 0.0);
                }
            }
        }
        assert!(seen, "{class:?} against {faction}: a corpse that leaves {}", if whole { "all" } else { "half" });
    }
}

#[test]
fn the_bot_plays_every_strategy_with_every_leader() {
    use sim::defense::Strategy;
    // a smoke test: nothing breaks as the bot builds, casts, drags, chains, calls, restores
    for class in [Class::Foundry, Class::Swarm] {
        for leader in 0..class.leaders().len() {
            for s in Strategy::ALL {
                let mut d = Defense::new(class, leader, 8919);
                d.strategy = s;
                d.play_bot(6, 360);
                assert!(d.wave >= 1, "{class:?} {leader} {s:?}");
            }
            // and under all of Heat
            let mut d = Defense::start(class, leader, 8919, 8);
            d.play_bot(6, 360);
            assert!(d.wave >= 1, "{class:?} {leader} at Heat 8");
        }
    }
}

#[test]
fn the_feeding_chamber_drags_the_enemys_dead_not_the_swarms() {
    let mut d = Defense::new(Class::Swarm, 0, 13);
    // the Order's: no one risen or raised, every body worth its pay
    d.only_faction("order");
    d.run.money = 1000;
    let core = d.core();
    let (x, y) = beside_of(&d, "kormovaya", core);
    let chamber = build(&mut d, "kormovaya", x, y);
    // the swarm's own dead all round it (older ones, and nearer) — it passes them by: they pay nothing; the waves
    // walk up to the hive
    army_off(&mut d);
    d.step();
    let mut foe = None;
    while foe.is_none() && d.bt.round < 300 && !d.over {
        d.step();
        foe = d.bt.live().find(|&k| d.bt.units[k].side == 1 && d.bt.units[k].present() && d.bt.dist(k, chamber) <= 3);
    }
    let foe = foe.expect("an enemy at the chamber");
    d.bt.hurt(foe, 100_000, sim::model::Dmg::Blunt);
    // paid after the round — its trophies on it, not dragged off before that
    d.step();
    let loot = d.trophy(foe);
    assert!(loot > 0.0, "the fallen enemy holds its trophies");
    let before = d.stats.income[Src::Loot as usize];
    d.step();
    assert_eq!(d.trophy(foe), 0.0, "taken");
    assert!(d.bt.units[foe].spent, "dragged in");
    assert!(d.stats.income[Src::Loot as usize] - before >= loot - 1e-3, "paid whole, not gnawed");
}

#[test]
fn the_miser_calls_the_next_wave_once_its_army_is_whole() {
    use sim::defense::Strategy;
    let miser = || {
        let mut d = Defense::new(Class::Swarm, 1, 21);
        d.strategy = Strategy::Miser;
        d
    };
    let mut d = miser();
    let at = d.next_wave;
    // half the swarm gone: it waits for the hive to hatch it again
    let osob = sim::data::osob().name;
    let bodies: Vec<usize> = (0..d.bt.units.len()).filter(|&k| d.bt.units[k].side == 0 && d.bt.units[k].t.name == osob).collect();
    for &k in &bodies[..bodies.len() / 2] {
        d.bt.withdraw(k);
    }
    d.bot();
    assert_eq!(d.next_wave, at, "not called with half a swarm");
    let mut d = miser();
    d.bot();
    assert!(d.next_wave < at, "called with the swarm whole");
}

/// Запасные части: a golem broken beside a Mechanic with spare parts is hauled back and out again twice as soon.
#[test]
fn spare_parts_bring_the_broken_back_sooner() {
    let due = |spares: bool| {
        let mut d = Defense::new(Class::Foundry, 1, 19);
        d.next_wave = u32::MAX; // no waves: nothing else breaks
        d.step();
        let g = (0..d.bt.units.len()).find(|&u| d.bt.units[u].side == 0 && d.bt.units[u].present() && d.bt.units[u].t.golem).unwrap();
        if spares {
            let mut m = sim::data::mekhanik();
            m.traits.push(Trait::Spares);
            let (x, y) = (d.bt.units[g].x, d.bt.units[g].y);
            let k = d.bt.arrive(0, m, x, y, 2).unwrap();
            assert!(d.bt.dist(g, k) <= 1, "the Mechanic is not beside the golem");
        }
        d.bt.hurt(g, 10_000, sim::model::Dmg::Blunt);
        d.step();
        assert_eq!(d.returning.len(), 1, "the broken golem is on its way back");
        d.returning[0].1 - d.bt.round
    };
    let (plain, spared) = (due(false), due(true));
    assert_eq!(spared, plain / 2, "{plain} rounds plain, {spared} with spare parts");
}

/// The Hive Mind's mirage in the endless battle: its ghosts stay ghosts as the swarm is made again (a mutation taken),
/// a ghost a pair of bodies at most, and they melt as the field is clear — the swarm keeps to its limit. (Once the
/// ghosts were made whole bodies by every mutation, mirage and all: twins of twins, thousands of bodies by wave 15.)
#[test]
fn the_mirage_breeds_no_bodies_and_melts_with_the_battle() {
    let mut d = Defense::start(Class::Swarm, 1, 1000, 0);
    let ghosts = |d: &Defense| d.bt.live().filter(|&k| d.bt.units[k].side == 0 && d.bt.units[k].present() && d.bt.units[k].t.has(Trait::Ghost)).count();
    let mirage = |d: &Defense| d.bt.live().filter(|&k| d.bt.units[k].present() && d.bt.units[k].t.has(Trait::Mirage)).count();
    let mut lulls = 0;
    while !d.over && d.broken < 15 {
        d.bot();
        d.step();
        let (g, m) = (ghosts(&d), mirage(&d));
        assert!(g <= m.div_ceil(2), "round {}: {g} ghosts for {m} bodies with the mirage", d.bt.round);
        let (pts, limit, members) = (d.bt.points_of(0), d.run.limit(), d.run.army.len() as u32);
        // the hatching keeps to the limit; only the run's own bodies coming back out may go past it
        assert!(pts <= limit + members, "round {}: {pts} points of bodies, the limit {limit}", d.bt.round);
        if d.lull.is_some() {
            lulls += 1;
            assert_eq!(g, 0, "the field clear for the lull: the mirage melted");
        }
    }
    assert!(d.run.mutations.iter().any(|(k, _)| k == "m_mirage"), "the bot took the mirage: {:?}", d.run.mutations);
    assert!(lulls > 0, "a lull came");
}

/// Who leaves the endless battle's field alive — runs off it in fear, is taken off it, goes over — is let go at the
/// round's end, once the defense has counted it (the away, the golems hauled back): the rounds do not go over them for
/// ever. (The Mother's swarm, its bodies running off in fear, had 8 500 of them by wave 35.)
#[test]
fn those_off_the_field_alive_are_let_go() {
    let mut d = Defense::start(Class::Swarm, 0, 1000, 0);
    d.bt.log = Some(vec![]);
    let mut fled = 0;
    while !d.over && d.broken < 12 {
        d.bot();
        d.step();
        let log = d.bt.log.as_mut().expect("the log on");
        fled += log.iter().filter(|e| matches!(e, sim::battle::Event::Left { .. })).count();
        log.clear();
        let off = d.bt.live().filter(|&k| d.bt.units[k].alive && !d.bt.units[k].on_field && d.bt.units[k].inside.is_none()).count();
        assert_eq!(off, 0, "round {}: {off} alive off the field", d.bt.round);
    }
    assert!(fled > 0, "some ran off the field");
}


/// A defense put away as it stands (serde: the battle, the base, the run — not the orders that made it) and taken up
/// again goes on as if it had never been put away: the same rounds, the same waves, to the last die.
#[test]
fn a_defense_put_away_as_it_stands_goes_on_as_the_same() {
    for (class, leader, seed) in [(Class::Swarm, 2, 41), (Class::Foundry, 0, 43)] {
        let mut d = Defense::with_log(class, leader, seed);
        while d.broken < 2 && !d.over {
            d.bot();
            d.step();
        }
        // mid-wave: the swarm on the field, the enemy coming
        while d.bt.round % 7 != 3 {
            d.step();
        }
        let kept = serde_json::to_string(&d).expect("a defense put away");
        let mut back: Defense = serde_json::from_str(&kept).expect("a defense taken up");
        assert!(back.bt.log.is_some(), "its events told as they were");
        assert_eq!(serde_json::to_string(&back).unwrap(), kept, "taken up as it was put away");
        for _ in 0..240 {
            for x in [&mut d, &mut back] {
                x.bot();
                x.step();
                if let Some(g) = x.bt.log.as_mut() {
                    g.clear();
                }
            }
        }
        assert_eq!(serde_json::to_string(&back).unwrap(), serde_json::to_string(&d).unwrap(), "{class:?}: went on as the same defense");
        assert!(d.bt.round > 240);
    }
}

/// Колосс держит ворота: while the Father's dock stands, his Colossus holds the enemies a cell further a level of it (two
/// at most) — the wave cannot slip past him to the towers; the dock ruined, as any.
#[test]
fn the_colossus_holds_the_gate_while_his_dock_stands() {
    let mut d = Defense::new(Class::Foundry, 0, 91);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let colossus = d.leader_unit().expect("the Colossus");
    d.step();
    let bare = d.bt.hold_of(colossus);
    assert_eq!(bare, sim::battle::HOLD);
    let (x, y) = free(&d, "dok");
    assert!(d.order(Order::Build { key: "dok".into(), x, y }));
    let dok = d.buildings.iter().position(|b| b.key == "dok").unwrap();
    d.step();
    assert_eq!(d.bt.hold_of(colossus), bare + 1, "a cell further at level I");
    for _ in 0..3 {
        d.order(Order::Upgrade { b: dok });
    }
    d.step();
    assert_eq!(d.buildings[dok].level, 3);
    assert_eq!(d.bt.hold_of(colossus), bare + 2, "two at most");
    let u = d.buildings[dok].unit;
    d.bt.hurt(u, 100_000, sim::model::Dmg::Blunt);
    d.step();
    assert_eq!(d.bt.hold_of(colossus), bare, "the dock ruined");
}

/// Наплавка: the Father's foundry casts no golems — the leadership no golem holds is welded onto the Colossus, 10
/// health a point and +1 to his blow every three; with the foundry awake the golems come on top of the whole; none for
/// the other leaders.
#[test]
fn the_father_welds_his_leadership_onto_the_colossus() {
    let d = Defense::new(Class::Foundry, 0, 91);
    let colossus = d.leader_unit().expect("the Colossus");
    let w = d.welded();
    assert!(w > 0, "leadership free at the start: {w}");
    assert_eq!(w, d.run.lead_cap() - d.run.lead_used());
    let base = sim::data::unit("otets_kolossa");
    let t = &d.bt.units[colossus].t;
    assert_eq!(t.hp, base.hp + 10 * w as i32, "10 health a point");
    assert_eq!(t.bonus, base.bonus + w as i32 / 3, "+1 to the blow every three");
    let mut awake = Defense::new(Class::Foundry, 0, 91);
    awake.run.forge_awake = true;
    awake.run.money = 100;
    assert!(awake.order(Order::Cast { key: "strazh".into() }), "the foundry awake casts");
    assert_eq!(awake.welded(), awake.run.lead_cap(), "the foundry awake: the golems on top, the Colossus welded with the whole");
    assert_eq!(Defense::new(Class::Foundry, 1, 91).welded(), 0, "the Inventor casts");
}

// ---------------------------------------------------------------- Сход, the finale

#[test]
fn the_fifteenth_wave_is_the_gathering_of_the_three_bosses_and_broken_it_wins() {
    use sim::defense::HOLD;
    let mut d = Defense::new(Class::Foundry, 1, 83);
    d.wave = HOLD - 1;
    d.broken = HOLD - 1;
    until_wave(&mut d, HOLD);
    // the act's own boss and the two other factions' too, each with his escort
    let bosses = |d: &Defense| -> Vec<String> {
        let on = d.bt.units.iter().filter(|u| u.side == 1 && u.alive && u.t.has(Trait::Boss)).map(|u| u.t.name.to_string());
        on.chain(d.pending.iter().filter(|p| p.0 == HOLD && p.1.has(Trait::Boss)).map(|p| p.1.name.to_string())).collect()
    };
    let came = bosses(&d);
    assert_eq!(came.len(), 3, "{came:?}");
    for f in &sim::data::rules().factions {
        assert!(came.contains(&sim::data::unit(&f.boss).name.to_string()), "{} not at the Gathering: {came:?}", f.key);
    }
    assert!(!d.won, "won before it is broken");
    // all of it slain: the defense is won
    d.next_wave = u32::MAX;
    for _ in 0..400 {
        if d.won || d.over {
            break;
        }
        for u in &mut d.bt.units {
            if u.side == 1 && u.alive && u.on_field {
                u.hp = 0;
                u.alive = false;
            }
        }
        d.step();
    }
    assert!(d.won && !d.over, "the Gathering slain, the defense not won");
    assert_eq!(d.broken, HOLD);
}

#[test]
fn a_boss_wave_before_the_gathering_has_its_own_boss_alone() {
    let mut d = Defense::new(Class::Foundry, 1, 84);
    d.wave = 9;
    until_wave(&mut d, 10);
    let n = d.bt.units.iter().filter(|u| u.side == 1 && u.alive && u.t.has(Trait::Boss)).count() + d.pending.iter().filter(|p| p.0 == 10 && p.1.has(Trait::Boss)).count();
    assert_eq!(n, 1);
}

#[test]
fn at_the_gathering_each_boss_goes_his_own_factions_way() {
    use sim::defense::HOLD;
    let mut d = Defense::new(Class::Foundry, 1, 85);
    // the act's own faction the Graveyard's: the Master musters and the Thicket's roots break up all the same
    d.run.acts[2] = "graveyard".into();
    d.wave = HOLD - 1;
    until_wave(&mut d, HOLD);
    d.next_wave = u32::MAX;
    steps(&mut d, 60);
    assert!(d.stats.mustered > 0, "the Order's boss mustered no squad at the Gathering");
    assert!(d.stats.rooted > 0, "the Thicket's boss put down no roots at the Gathering");
}
