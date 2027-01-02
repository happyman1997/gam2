//! Свои бойцы лидеров (docs/DEFENSE.md): every leader's own bodies — only his foundry casts them, only his hive hatches
//! them for metal — and the faction's shared ones, every leader's.

use sim::data;
use sim::defense::{own_units, Defense, Order, CASTABLE, HOARD_PARTS, HOARD_HP, SUBJECT_START};
use sim::model::Dmg;
use sim::run::Class;

/// A dummy enemy that stands where it is put: a pikeman with no speed and a lot of health.
fn dummy(d: &mut Defense, x: i32, y: i32) -> usize {
    let mut t = data::unit("pikiner");
    t.speed = 0;
    t.hp = 1000;
    t.morale = 99;
    d.bt.place(1, t, x, y)
}

fn quiet(class: Class, leader: usize, seed: u64) -> Defense {
    let mut d = Defense::new(class, leader, seed);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    d.run.lead_bonus = 20;
    d
}

fn named(d: &Defense, key: &str) -> Vec<usize> {
    let name = data::unit(key).name;
    (0..d.bt.units.len()).filter(|&k| d.bt.units[k].side == 0 && d.bt.units[k].present() && d.bt.units[k].t.name == name).collect()
}

#[test]
fn every_leader_has_his_own_bodies_and_the_faction_its_shared() {
    for class in [Class::Foundry, Class::Swarm] {
        let keys = class.leader_keys();
        for (l, &leader) in keys.iter().enumerate() {
            let d = quiet(class, l, 1);
            let own = own_units(leader);
            assert_eq!(own.len(), 2, "{leader}: two of his own");
            let can = d.castable();
            for k in &own {
                assert!(can.contains(k), "{leader} orders his {k}");
                assert!(d.can_cast(k), "{leader} can order his {k}");
            }
            // another leader's own is not his
            for other in keys.iter().filter(|&&o| o != leader) {
                for k in own_units(other) {
                    assert!(!can.contains(&k) && !d.can_cast(&k), "{leader} orders {other}'s {k}");
                }
            }
            // the faction's shared: the Foundry's five frames (the Father's foundry asleep: none of them)
            let shared = CASTABLE.iter().all(|k| can.iter().any(|c| c == k));
            match class {
                Class::Foundry if leader == "otets_kolossa" => assert!(!shared && CASTABLE.iter().all(|k| !d.can_cast(k))),
                Class::Foundry => assert!(shared, "{leader} casts the five frames"),
                Class::Swarm => assert_eq!(can, own, "the swarm orders its leader's own; the hive hatches its body"),
            }
        }
    }
    // the Father's foundry awake casts the five frames too
    let mut d = quiet(Class::Foundry, 0, 1);
    d.run.forge_awake = true;
    assert!(CASTABLE.iter().all(|k| d.can_cast(k)));
}

#[test]
fn the_father_casts_his_own_and_their_leadership_comes_off_the_weld() {
    let mut d = quiet(Class::Foundry, 0, 3);
    let before = d.welded();
    assert!(d.order(Order::Cast { key: "podnoschik".into() }));
    for _ in 0..12 {
        d.step();
    }
    assert!(!named(&d, "podnoschik").is_empty(), "the plate-bearer cast and out");
    assert_eq!(d.welded(), before - sim::run::Run::lead_cost(&data::unit("podnoschik")));
}

#[test]
fn the_plate_bearer_bolts_plates_on_the_colossus() {
    let mut d = quiet(Class::Foundry, 0, 5);
    let l = d.leader_unit().expect("the Colossus");
    let (x, y) = (d.bt.units[l].x, d.bt.units[l].y);
    let p = d.bt.arrive(0, data::unit("podnoschik"), x, y, 3).expect("room");
    dummy(&mut d, 30, 25);
    let plates = d.bt.units[l].plates;
    for _ in 0..7 {
        d.step();
    }
    assert!(d.bt.dist(p, l) <= sim::battle::RETINUE, "it keeps by him");
    assert!(d.bt.units[l].plates >= plates + 2, "a plate every third round: {} from {plates}", d.bt.units[l].plates);
}

#[test]
fn the_heir_strikes_twice_as_hard_with_his_leader_fallen() {
    let dealt = |fallen: bool| {
        let mut d = quiet(Class::Foundry, 0, 7);
        let l = d.leader_unit().expect("the Colossus");
        if fallen {
            d.bt.hurt(l, 100_000, Dmg::Blunt);
        } else {
            // he stands by, striking nothing
            let t = &mut d.bt.units[l].t;
            t.speed = 0;
            t.abilities.clear();
            t.traits.push(sim::model::Trait::NoAttack);
        }
        let f = dummy(&mut d, 14, 10);
        let mut t = data::unit("naslednik");
        t.speed = 0;
        d.bt.place(0, t, 12, 10);
        for _ in 0..8 {
            d.step();
        }
        1000 - d.bt.units[f].hp
    };
    let (kept, orphaned) = (dealt(false), dealt(true));
    assert!(orphaned as f32 > kept as f32 * 1.5, "twice as hard: {orphaned} to {kept}");
}

#[test]
fn the_inventors_subject_is_cast_with_his_augments() {
    let mut d = quiet(Class::Foundry, 1, 9);
    assert!(d.order(Order::Cast { key: "podopytny".into() }));
    for _ in 0..12 {
        d.step();
    }
    let name = data::unit("podopytny").name;
    let m = d.run.army.iter().find(|m| m.t.name == name).expect("cast");
    assert_eq!(m.mods.len(), SUBJECT_START);
    for k in &m.mods {
        let f = data::finds().modules.iter().find(|f| &f.key == k).expect("a module");
        assert_eq!(f.leader.as_deref(), Some("izobretatel"), "the Inventor's augment: {k}");
    }
}

#[test]
fn the_maniacs_hoard_is_bolted_out_of_the_scrap_heap() {
    let mut d = quiet(Class::Foundry, 2, 11);
    let (x, y) = (0..sim::battle::ZONE).flat_map(|x| (0..30).map(move |y| (x, y))).find(|&(x, y)| d.can_build("svalka", x, y)).expect("room");
    assert!(d.order(Order::Build { key: "svalka".into(), x, y }));
    let b = d.buildings.len() - 1;
    d.buildings[b].grown = HOARD_PARTS + 2;
    assert!(d.order(Order::Cast { key: "sborny".into() }));
    for _ in 0..12 {
        d.step();
    }
    let base = data::unit("sborny");
    let name = base.name.clone();
    let m = d.run.army.iter().find(|m| m.t.name == name).expect("cast");
    assert_eq!(m.t.bonus, base.bonus + HOARD_PARTS as i32);
    assert_eq!(m.t.hp, base.hp + HOARD_HP * HOARD_PARTS as i32);
    assert_eq!(d.buildings[b].grown, 2, "the parts taken off the pile");
}

#[test]
fn the_bomber_blows_up_among_the_enemies() {
    let mut d = quiet(Class::Foundry, 2, 13);
    let a = dummy(&mut d, 14, 10);
    let b = dummy(&mut d, 14, 11);
    let mut t = data::unit("smertnik");
    t.speed = 0;
    let s = d.bt.place(0, t, 13, 10);
    d.step();
    d.step();
    assert!(!d.bt.units[s].alive, "it is gone");
    assert!(d.bt.units[a].hp < 1000 && d.bt.units[b].hp < 1000, "both beside it burnt");
}

#[test]
fn a_new_barrel_rolls_out_a_wave_later() {
    let mut d = quiet(Class::Foundry, 2, 13);
    assert!(d.order(Order::Cast { key: "smertnik".into() }));
    let mut s = None;
    for _ in 0..40 {
        d.step();
        s = named(&d, "smertnik").first().copied();
        if s.is_some() {
            break;
        }
    }
    let s = s.expect("cast");
    let (x, y) = (d.bt.units[s].x, d.bt.units[s].y);
    dummy(&mut d, x + 1, y);
    dummy(&mut d, x - 1, y);
    let round = d.bt.round;
    for _ in 0..3 {
        d.step();
    }
    assert!(!d.bt.units[s].alive, "it blew up");
    let wave = data::defense().wave_rounds;
    let back = d.returning.iter().map(|&(_, at)| at).max().expect("hauled back");
    assert!(back >= round + wave, "back at {back}, a wave ({wave}) after {round}");
}

#[test]
fn the_swarm_hatches_its_leaders_own_for_metal_a_few_of_a_kind() {
    let mut d = quiet(Class::Swarm, 0, 15);
    let price = d.cast_price("kormilitsa");
    let money = d.run.money;
    assert!(d.order(Order::Cast { key: "kormilitsa".into() }));
    assert_eq!(d.run.money, money - price);
    d.step();
    assert_eq!(named(&d, "kormilitsa").len(), 1, "hatched at once");
    let most = data::defense().own_most;
    for _ in 1..most {
        assert!(d.order(Order::Cast { key: "kormilitsa".into() }));
    }
    assert!(!d.order(Order::Cast { key: "kormilitsa".into() }), "{most} of a kind at most");
    assert!(d.order(Order::Cast { key: "pretorianka".into() }), "another kind is another count");
}

#[test]
fn the_hive_lays_its_own_fallen_again() {
    let mut d = quiet(Class::Swarm, 0, 15);
    assert!(d.order(Order::Cast { key: "pretorianka".into() }));
    d.step();
    let k = named(&d, "pretorianka")[0];
    let money = d.run.money;
    d.bt.units[k].hp = 0;
    d.bt.units[k].alive = false;
    d.step();
    assert!(named(&d, "pretorianka").is_empty(), "fallen");
    let back = data::defense().return_rounds;
    for _ in 0..back + 1 {
        d.step();
    }
    assert_eq!(named(&d, "pretorianka").len(), 1, "laid again, {back} rounds after");
    let k = named(&d, "pretorianka")[0];
    assert!(d.bt.units[k].t.has(sim::model::Trait::Kept));
    let pts = d.bt.points_of(0);
    d.bt.units[k].alive = false;
    assert_eq!(d.bt.points_of(0), pts, "a caste over the limit");
    assert_eq!(d.run.money, money, "for nothing");
    assert_eq!(d.own_count("pretorianka"), 1, "one kept, as ordered");
}

#[test]
fn the_cuckoo_chick_hatches_behind_the_wave() {
    let mut d = quiet(Class::Swarm, 3, 17);
    dummy(&mut d, 24, 12);
    assert!(d.order(Order::Cast { key: "kukushonok".into() }));
    d.step();
    let k = named(&d, "kukushonok")[0];
    assert!(d.bt.units[k].x > 24, "behind the hindmost enemy: at {}", d.bt.units[k].x);
}

#[test]
fn the_carrier_bursts_infecting_the_enemies_round_it() {
    let mut d = quiet(Class::Swarm, 3, 19);
    let f = dummy(&mut d, 14, 10);
    let c = d.bt.place(0, data::unit("nositel"), 12, 10);
    d.bt.hurt(c, 100_000, Dmg::Blunt);
    assert_eq!(d.bt.units[f].infected, Some(0));
    assert!(d.bt.units[f].hp < 1000, "and the acid");
}

#[test]
fn the_larder_is_the_devourers_meal() {
    let mut d = quiet(Class::Swarm, 2, 21);
    let l = d.leader_unit().expect("the Devourer");
    let (x, y) = (d.bt.units[l].x, d.bt.units[l].y);
    let m = d.bt.arrive(0, data::unit("myasnoy_meshok"), x, y, 3).expect("room");
    let meals = d.bt.units[l].meals;
    d.bt.hurt(m, 100_000, Dmg::Blunt);
    assert_eq!(d.bt.units[l].meals, meals + 2, "two meals");
}

#[test]
fn the_psi_tick_muddles_the_nearest_enemy() {
    let mut d = quiet(Class::Swarm, 1, 23);
    let f = dummy(&mut d, 14, 10);
    let mut t = data::unit("psi_kleshch");
    t.speed = 0;
    d.bt.place(0, t, 12, 10);
    for _ in 0..4 {
        d.step();
    }
    assert!(d.bt.units[f].muddled > 0, "muddled");
}

#[test]
fn the_praetorian_takes_the_blows_meant_for_the_mother() {
    let taken = |guard: bool| {
        let mut d = quiet(Class::Swarm, 0, 25);
        let l = d.leader_unit().expect("the Mother");
        // the swarm off the field, but her: the bear has no one else to strike
        for k in 0..d.bt.units.len() {
            if k != l && d.bt.units[k].side == 0 && d.bt.units[k].present() && d.bt.units[k].t.is_army() {
                d.bt.hurt(k, 100_000, Dmg::Blunt);
            }
        }
        d.run.money = 0;
        let (x, y, f) = (d.bt.units[l].x, d.bt.units[l].y, d.bt.units[l].fp());
        let mut t = data::unit("medved");
        t.speed = 0;
        t.hp = 1000;
        t.morale = 99;
        d.bt.place(1, t, x + f, y);
        if guard {
            let mut p = data::unit("pretorianka");
            p.hp = 1000;
            d.bt.arrive(0, p, x + f, y + 2, 2).expect("room");
        }
        let hp = d.bt.units[l].hp;
        for _ in 0..3 {
            d.step();
        }
        hp - d.bt.units[l].hp
    };
    let (bare, guarded) = (taken(false), taken(true));
    assert!(guarded < bare, "the praetorian takes them: {guarded} to {bare}");
}


