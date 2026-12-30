//! The lull after a boss (docs/DEFENSE.md, «Затишье»): its shifts till dawn — building, a sortie, the scouting, the
//! workshop and the molt, the trader for the night, rest — and the next wave waiting for its dawn.

use sim::data;
use sim::defense::{Defense, Order, Shift};
use sim::model::Weather;
use sim::run::{Class, Effect, Kind, BOSS_EVERY};

/// A defense played by the bot to the first lull (the boss of the first faction broken, the field clear).
fn to_lull(class: Class, leader: usize, seed: u64) -> Defense {
    let mut d = Defense::new(class, leader, seed);
    while d.lull.is_none() {
        assert!(!d.over && d.bt.round < 2000, "the core fell before the first boss: {class:?} {leader} {seed}");
        d.bot();
        d.step();
    }
    d
}

/// Every body's member is one of the army.
fn members_whole(d: &Defense) {
    for m in d.returning.iter().map(|r| r.0) {
        assert!(m < d.run.army.len(), "a member hauled back past the army");
    }
}

#[test]
fn a_boss_holds_the_next_wave_and_the_lull_follows_it() {
    let mut d = Defense::new(Class::Foundry, 0, 3);
    while d.wave < BOSS_EVERY {
        d.bot();
        d.step();
        assert!(!d.over);
    }
    assert_eq!(d.next_wave, d.wave_at + data::defense().boss_hold, "the boss's wave holds the next back, two waves' rounds");
    assert!(d.boss_standing());
    assert_eq!(d.call_gain(), 0, "no calling a wave on a boss");
    while d.lull.is_none() {
        d.bot();
        d.step();
        assert!(d.wave == BOSS_EVERY, "no wave comes before the lull");
    }
    let l = d.lull.as_ref().unwrap();
    assert_eq!(l.left, data::defense().lull.shifts);
    assert!(d.pause, "the picture stops for it");
    assert_eq!(d.broken, BOSS_EVERY);
    assert!(!d.growth.is_empty(), "the leader grows on top of the shifts");
    assert_eq!(d.next_wave, d.bt.round + 1 + 3 * data::defense().breather, "a long breather after its dawn");
    // the rounds wait: orders, not rounds
    let round = d.bt.round;
    assert!(d.order(Order::Shift { s: Shift::Rest }));
    assert_eq!(d.bt.round, round);
    assert!(!d.order(Order::Charge), "no charge in the lull");
    assert!(!d.order(Order::Call), "no call in the lull");
    // dawn: the lull over, the next wave after its breather
    assert!(d.order(Order::Dawn));
    assert!(d.lull.is_none());
    assert!(!d.order(Order::Dawn), "dawn once");
    while d.wave == BOSS_EVERY {
        d.step();
    }
    assert_eq!(d.bt.round, round + 1 + 3 * data::defense().breather);
}

/// A boss the army cannot break holds the next wave back two waves' rounds, not for ever: then it comes. Once the boss
/// is broken no other comes till the lull (those on the field are broken first), and the scouting looks at the act
/// no wave of which has come yet.
#[test]
fn a_boss_holds_the_next_wave_two_waves_rounds_at_most() {
    let mut d = to_lull(Class::Swarm, 1, 30);
    assert_eq!(d.wave, BOSS_EVERY + 1, "the boss stood past its hold: one wave came over it, and no more");
    assert_eq!(d.broken, BOSS_EVERY + 1);
    let mut s = d.clone();
    assert!(s.order(Order::Shift { s: Shift::Scout }));
    let roads = s.lull.as_ref().unwrap().roads.clone();
    assert_eq!(roads[0].faction, s.run.acts[2], "the act after the one begun");
    assert!(s.order(Order::Road { i: 1 }));
    assert_eq!(s.run.acts[2], roads[1].faction);
    assert_eq!(s.coming().faction, d.coming().faction, "the next wave is the begun act's still");
}

#[test]
fn three_shifts_each_deed_once() {
    let mut d = to_lull(Class::Foundry, 0, 5);
    assert!(d.can_shift(Shift::Rest));
    assert!(d.order(Order::Shift { s: Shift::Rest }));
    assert!(!d.order(Order::Shift { s: Shift::Rest }), "a deed once");
    assert!(d.order(Order::Shift { s: Shift::Night }));
    assert!(d.order(Order::Shift { s: Shift::Build }));
    assert_eq!(d.lull.as_ref().unwrap().left, 0);
    for s in Shift::ALL {
        assert!(!d.can_shift(s), "{s:?} with no shift left");
    }
    // a step is the dawn too (the tools that only step)
    d.step();
    assert!(d.lull.is_none());
    assert!(!d.can_shift(Shift::Scout));
}

#[test]
fn rest_mends_the_base_and_the_army_and_brings_the_broken_out() {
    for class in [Class::Foundry, Class::Swarm] {
        let mut d = to_lull(class, 1, 7);
        // hurt everything a little
        for u in 0..d.bt.units.len() {
            let v = &mut d.bt.units[u];
            if v.side == 0 && v.present() && v.hp > 2 {
                v.hp -= 1;
            }
        }
        assert!(d.order(Order::Shift { s: Shift::Rest }));
        for u in 0..d.bt.units.len() {
            let v = &d.bt.units[u];
            if v.side == 0 && v.present() {
                assert_eq!(v.hp, v.t.hp, "{class:?}: {} not whole", v.t.name);
            }
        }
        assert!(d.returning.is_empty(), "{class:?}: the broken out");
        if class == Class::Swarm {
            assert!(d.bt.points_of(0) >= d.run.limit() || d.bt.points_of(0) > 0, "the swarm hatched");
        }
    }
}

#[test]
fn the_building_shift_pulls_down_for_what_was_paid_and_halves_the_levels() {
    let mut d = to_lull(Class::Foundry, 0, 10);
    let b = (1..d.buildings.len()).find(|&b| !d.buildings[b].ruined).expect("a building standing");
    assert!(!d.can_demolish(b), "no pulling down without the building shift");
    let up = d.upgrade_price(b);
    assert!(d.order(Order::Shift { s: Shift::Build }));
    if d.buildings[b].level < sim::defense::MAX_LEVEL {
        assert_eq!(d.upgrade_price(b), (up + 1) / 2, "a level up for half");
    }
    let paid = d.buildings[b].paid;
    assert!(paid > 0);
    let (money, n, unit) = (d.run.money, d.buildings.len(), d.buildings[b].unit);
    assert!(d.order(Order::Demolish { b }));
    assert_eq!(d.run.money, money + paid, "all that was paid back");
    assert_eq!(d.buildings.len(), n - 1);
    assert!(!d.bt.units[unit].present(), "off the field");
    assert!(!d.order(Order::Demolish { b: 0 }), "never the core");
    // a ruin: for nothing, built again for nothing
    if let Some(r) = (1..d.buildings.len()).find(|&r| d.buildings[r].ruined) {
        assert_eq!(d.restore_price(r), 0);
    }
}

#[test]
fn the_night_trader_brings_a_full_cart() {
    let mut d = to_lull(Class::Swarm, 0, 11);
    assert!(d.order(Order::Shift { s: Shift::Night }));
    let shop = d.shop.as_ref().expect("the trader for the night");
    assert_eq!(shop.artifacts.len(), data::defense().lull.night_arts);
    assert!(!shop.offers.is_empty());
    assert_eq!(d.trader_until, d.bt.round + data::defense().trader_rounds, "he stays a while after dawn");
}

#[test]
fn the_scouting_turns_the_next_faction_its_sky_and_its_pay() {
    let mut d = to_lull(Class::Foundry, 2, 2);
    assert_eq!(d.wave, BOSS_EVERY, "no wave came over the boss: the next is the planned act's first");
    let planned = d.coming().faction;
    let last = d.run.acts[0].clone();
    assert!(d.order(Order::Shift { s: Shift::Scout }));
    let roads = d.lull.as_ref().unwrap().roads.clone();
    assert_eq!(roads.len(), 2);
    assert_eq!(roads[0].faction, planned, "the first road is the one planned");
    assert!(!roads[0].rich && roads[1].rich);
    assert!(roads[1].faction != planned && roads[1].faction != last, "the other is neither planned nor just fought");
    assert!(roads[1].weather != Weather::Clear, "the other comes under a sky");
    assert!(d.order(Order::Road { i: 1 }));
    assert_eq!(d.coming().faction, roads[1].faction);
    // and back again
    assert!(d.order(Order::Road { i: 0 }));
    assert_eq!(d.coming().faction, planned);
    assert!(d.order(Order::Road { i: 1 }));
    assert!(d.order(Order::Dawn));
    // its five waves: under its sky, paying twice
    while d.wave == BOSS_EVERY {
        d.bot();
        d.step();
    }
    assert_eq!(d.bt.weather, roads[1].weather);
    assert!(d.rich.contains(&1));
    // the order of the factions after it stays a round of all three
    let acts: Vec<String> = (0..3).map(|k| d.run.acts.get(k + 1).cloned().unwrap_or_default()).collect();
    let mut sorted = acts.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 3, "the next three acts: all three factions, {acts:?}");
}

#[test]
fn a_sortie_sends_a_squad_and_it_comes_back_with_something_or_not_at_all() {
    let mut seen_lost = false;
    let mut seen_art = false;
    for seed in 0..12 {
        let mut d = to_lull(Class::Foundry, 1, 100 + seed);
        if !d.can_shift(Shift::Sortie) {
            continue;
        }
        assert!(d.order(Order::Shift { s: Shift::Sortie }));
        let golems = d.squad_golems();
        let squad: Vec<usize> = golems.iter().copied().take(2).collect();
        let opts = d.sortie_options(&squad, 0);
        let ev = d.lull.as_ref().unwrap().sortie.unwrap();
        assert_eq!(opts.len(), data::events()[ev].options.len() + 1, "the event's own and the squad's way");
        assert!(opts.iter().all(|fx| !fx.contains(&Effect::Fight)), "its ambush is the squad's fight");
        let way = opts.len() - 1;
        assert_eq!(opts[way], vec![Effect::Chance(d.sortie_odds(&squad, 0), vec![Effect::Artifact], vec![Effect::Lost])]);
        assert_eq!(d.sortie_odds(&squad, 0) as u32, data::defense().lull.sortie_base + 2 * data::defense().lull.sortie_per);
        assert!(!d.sortie_can(way, &[], 0), "no squad, no sortie");
        let (army, arts) = (d.run.army.len(), d.run.artifacts.len());
        assert!(d.order(Order::Sortie { option: way, golems: squad.clone(), brood: 0 }));
        let (_, out) = d.lull.as_ref().unwrap().sortie_done.clone().unwrap();
        if out.lucky == Some(true) {
            assert!(d.run.artifacts.len() > arts || !out.got.is_empty(), "back with an artifact");
            assert_eq!(d.run.army.len(), army);
            seen_art = true;
        } else {
            assert_eq!(out.lost, squad.len() as u32);
            assert_eq!(d.run.army.len(), army - squad.len(), "not back by dawn: gone for good");
            seen_lost = true;
        }
        assert!(!d.order(Order::Sortie { option: way, golems: squad.clone(), brood: 0 }), "a sortie once");
        members_whole(&d);
        assert!(d.run.army.iter().any(|m| d.run.is_leader(m)), "the leader never goes");
        // the defense goes on with what is left
        d.order(Order::Dawn);
        d.play_bot(8, d.bt.round + 200);
        members_whole(&d);
    }
    assert!(seen_art && seen_lost, "both ends seen over the seeds");
}

#[test]
fn the_swarms_sortie_sends_a_brood() {
    for seed in 0..8 {
        let mut d = to_lull(Class::Swarm, 2, 200 + seed);
        if !d.can_shift(Shift::Sortie) {
            continue;
        }
        assert!(d.order(Order::Shift { s: Shift::Sortie }));
        assert!(d.brood_size(1) <= d.brood_size(2) && d.brood_size(2) <= d.brood_size(3));
        assert!(d.brood_size(1) >= 1);
        let way = d.sortie_options(&[], 3).len() - 1;
        assert!(!d.sortie_can(way, &[], 0), "a brood of no steps");
        let n = d.brood_size(3);
        assert!(d.order(Order::Sortie { option: way, golems: vec![], brood: 3 }));
        let (_, out) = d.lull.as_ref().unwrap().sortie_done.clone().unwrap();
        if out.lucky == Some(false) {
            assert_eq!(out.lost as usize, n, "the brood dead");
        }
        assert!(["wing", "leap", "acid", "mass"].contains(&d.sortie_way(&[]).as_str()));
        return;
    }
    panic!("no swarm sortie over the seeds");
}

#[test]
fn every_event_goes_out_as_a_sortie_with_any_option() {
    // every event fit, every option the squad can take: it does its part and leaves the army whole
    for class in [Class::Foundry, Class::Swarm] {
        let base = to_lull(class, 0, 31);
        for id in 0..data::events().len() {
            let ev = &data::events()[id];
            if ev.class.is_some_and(|c| c != class) {
                continue;
            }
            for o in 0..=ev.options.len() {
                let mut d = base.clone();
                d.run.money += 50;
                d.lull.as_mut().unwrap().sortie = Some(id);
                d.lull.as_mut().unwrap().left -= 1;
                let golems: Vec<usize> = d.squad_golems().into_iter().take(1).collect();
                if !d.sortie_can(o, &golems, 2) {
                    continue;
                }
                assert!(d.order(Order::Sortie { option: o, golems, brood: 2 }), "{} {o}", ev.key);
                members_whole(&d);
                assert!(d.run.army.iter().any(|m| d.run.is_leader(m)), "{} {o}: the leader stays", ev.key);
                assert!(d.run.seen.contains(&ev.key));
                d.order(Order::Dawn);
                for _ in 0..30 {
                    d.bot();
                    d.step();
                }
                members_whole(&d);
            }
        }
    }
}

#[test]
fn the_workshop_moves_and_melts_and_the_molt_digests_and_takes() {
    // the Foundry: a module moved where it fits, only in the workshop
    let mut d = to_lull(Class::Foundry, 1, 17);
    let from = (0..d.run.army.len()).find(|&i| !d.run.army[i].mods.is_empty());
    if let Some(from) = from {
        let key = d.run.army[from].mods[0].clone();
        let to = (0..d.run.army.len()).find(|&i| i != from && d.run.fits(i, &key));
        if let Some(to) = to {
            assert!(!d.order(Order::MoveModule { from, j: 0, to }), "not without the workshop");
            assert!(d.order(Order::Shift { s: Shift::Workshop }));
            assert!(d.order(Order::MoveModule { from, j: 0, to }));
            assert!(d.run.army[to].mods.contains(&key));
        }
    }
    // the swarm: one mutation digested for its biomass, one of three of its pool taken
    let mut d = to_lull(Class::Swarm, 0, 19);
    assert!(d.order(Order::Shift { s: Shift::Workshop }));
    assert!(!d.finds.is_empty() || d.run.mutations_open().is_empty());
    if let Some(o) = d.finds.first().cloned() {
        let to = d.run.targets(&o).first().cloned();
        let before = d.run.mutations.len();
        assert!(d.order(Order::Take { i: 0, to }));
        assert!(d.finds.is_empty());
        assert!(d.run.mutations.len() >= before);
    }
    if let Some((k, _)) = d.run.mutations.first().cloned() {
        let money = d.run.money;
        assert!(d.order(Order::Digest { key: k.clone() }));
        assert!(d.run.mutation_level(&k) == 0 && d.run.money > money);
        let other = d.run.mutations.first().map(|m| m.0.clone());
        if let Some(o) = other {
            assert!(!d.order(Order::Digest { key: o }), "one a lull");
        }
    }
}

#[test]
fn a_lulls_orders_play_the_same_defense_again() {
    // the game's save: the seed and the orders, the lull's among them, give the same defense
    let mut a = to_lull(Class::Foundry, 3, 41);
    assert!(a.order(Order::Shift { s: Shift::Scout }));
    assert!(a.order(Order::Road { i: 1 }));
    if a.can_shift(Shift::Sortie) {
        assert!(a.order(Order::Shift { s: Shift::Sortie }));
        let squad: Vec<usize> = a.squad_golems().into_iter().take(1).collect();
        let way = a.sortie_options(&squad, 0).len() - 1;
        assert!(a.order(Order::Sortie { option: way, golems: squad, brood: 0 }));
    }
    assert!(a.order(Order::Shift { s: Shift::Build }));
    if let Some(b) = (1..a.buildings.len()).find(|&b| !a.buildings[b].ruined) {
        assert!(a.order(Order::Demolish { b }));
    }
    assert!(a.order(Order::Dawn));
    a.play_bot(8, a.bt.round + 120);
    let mut b = Defense::new(Class::Foundry, 3, 41);
    let orders = a.orders.clone();
    let mut k = 0;
    while b.bt.round < a.bt.round {
        while k < orders.len() && orders[k].0 == b.bt.round {
            assert!(b.order(orders[k].1.clone()), "order {k} again: {:?}", orders[k]);
            k += 1;
        }
        b.step();
    }
    let print = |d: &Defense| (d.wave, d.broken, d.run.money, d.bt.units.len(), d.run.army.len(), d.run.acts.clone(), d.buildings.len());
    assert_eq!(print(&a), print(&b));
}

#[test]
fn the_waves_after_a_lull_come_as_ever_and_the_next_boss_brings_another() {
    let mut d = to_lull(Class::Swarm, 1, 44);
    d.order(Order::Dawn);
    while d.lull.is_none() && !d.over && d.bt.round < 3000 {
        d.bot();
        d.step();
    }
    if !d.over {
        assert_eq!(d.wave, 2 * BOSS_EVERY);
        assert_eq!(d.coming().kind, Kind::Fight);
    }
}
