//! Faction progression (docs/DEFENSE.md, «Прогрессия фракций»): the buildings' forks at level II, the heroes' ways and
//! the trials that open them.

use sim::battle::{GOO, W, ZONE};
use sim::data;
use sim::defense::{Defense, Order, Src, HOLD};
use sim::model::{Ability, Dmg, Trait};
use sim::run::Class;

fn free(d: &Defense, key: &str) -> (i32, i32) {
    (0..ZONE).flat_map(|x| (0..30).map(move |y| (x, y))).find(|&(x, y)| d.can_build(key, x, y)).expect("room")
}

/// A defense with no waves coming and money to spend.
fn quiet(class: Class, leader: usize, seed: u64) -> Defense {
    let mut d = Defense::new(class, leader, seed);
    d.next_wave = u32::MAX;
    d.run.money = 5000;
    d
}

/// A building of `key` built and forked `f`; its index.
fn forked(d: &mut Defense, key: &str, f: u8) -> usize {
    let (x, y) = free(d, key);
    assert!(d.order(Order::Build { key: key.into(), x, y }), "{key} built");
    let b = d.buildings.len() - 1;
    assert!(d.order(Order::Fork { b, f }), "{key} forked {f}");
    b
}

/// A dummy enemy that stands where it is put.
fn dummy(d: &mut Defense, x: i32, y: i32) -> usize {
    let mut t = data::unit("pikiner");
    t.speed = 0;
    t.hp = 1000;
    t.morale = 99;
    d.bt.arrive(1, t, x, y, 3).expect("room for the dummy")
}

// ---------------------------------------------------------------- forks

#[test]
fn every_fork_is_two_ways_at_level_two_and_only_there() {
    let mut forkable = 0;
    for b in &data::defense().buildings {
        assert!(b.forks.is_empty() || b.forks.len() == 2, "{}: two ways or none", b.key);
        assert!(b.forks.is_empty() || (!b.core && b.leader.is_none()), "{}: a core or a leader's own has no fork", b.key);
        forkable += usize::from(!b.forks.is_empty());
    }
    assert_eq!(forkable, 12, "the forks of docs/DEFENSE.md");
    let mut d = quiet(Class::Foundry, 1, 3);
    let b = forked(&mut d, "bashnya", 2);
    assert_eq!((d.buildings[b].level, d.fork_of(b)), (2, "garpun"));
    assert!(!d.order(Order::Fork { b, f: 1 }), "taken once");
    assert!(d.order(Order::Upgrade { b }), "and up to III as it was");
    assert_eq!(d.fork_of(b), "garpun", "the fork kept at III");
    // a plain II has no fork; a building with none cannot be forked
    let (x, y) = free(&d, "bashnya");
    assert!(d.order(Order::Build { key: "bashnya".into(), x, y }));
    let p = d.buildings.len() - 1;
    assert!(d.order(Order::Upgrade { b: p }));
    assert_eq!(d.fork_of(p), "");
    let (x, y) = free(&d, "tesla");
    assert!(d.order(Order::Build { key: "tesla".into(), x, y }));
    let t = d.buildings.len() - 1;
    assert!(!d.order(Order::Fork { b: t, f: 1 }), "the tesla tower has no fork");
    assert!(!d.order(Order::Fork { b: 0, f: 1 }), "nor the core");
}

#[test]
fn the_mortar_volleys_the_harpoon_pulls_the_spikes_prick() {
    let mut d = quiet(Class::Foundry, 1, 5);
    let m = forked(&mut d, "bashnya", 1);
    let h = forked(&mut d, "bashnya", 2);
    let s = forked(&mut d, "stena", 1);
    let body = |b: usize| d.bt.units[d.buildings[b].unit].t.clone();
    assert!(body(m).abilities.iter().any(|a| matches!(a, Ability::Volley { .. })), "the mortar volleys");
    assert!(!body(m).abilities.iter().any(|a| matches!(a, Ability::PointBlank)), "and cannot shoot close");
    assert!(body(h).abilities.iter().any(|a| matches!(a, Ability::Harpoon { .. })), "the harpoon pulls");
    assert!(body(s).traits.iter().any(|t| matches!(t, Trait::Thorns { .. })), "the spikes prick");
}

#[test]
fn the_rubble_of_a_fallen_wall_stands_three_rounds() {
    let mut d = quiet(Class::Foundry, 1, 7);
    let b = forked(&mut d, "stena", 2);
    let u = d.buildings[b].unit;
    d.bt.hurt(u, 100_000, Dmg::Blunt);
    d.step();
    assert!(d.buildings[b].ruined);
    let rubble = |d: &Defense| d.bt.live().find(|&k| d.bt.units[k].present() && d.bt.units[k].t.name == "Завал");
    assert!(rubble(&d).is_some(), "the rubble stands where the wall stood");
    for _ in 0..4 {
        d.step();
    }
    assert!(rubble(&d).is_none(), "and crumbles away");
}

#[test]
fn the_flow_line_casts_fast_and_cheap_the_slipway_casts_a_rank_up() {
    // two golems queued: the slipway casts the first, the foundry the second
    let cast = |f: u8| {
        let mut d = quiet(Class::Foundry, 1, 9);
        d.run.lead_bonus += 10;
        forked(&mut d, "stapel", f);
        let before = d.run.money;
        let price = d.cast_price("mekhanik");
        assert!(d.order(Order::Cast { key: "mekhanik".into() }));
        assert!(d.order(Order::Cast { key: "mekhanik".into() }));
        let army = d.run.army.len();
        let mut rounds = 0;
        while d.run.army.len() < army + 2 && rounds < 200 {
            d.step();
            rounds += 1;
        }
        let seasoned = d.run.army[army..].iter().filter(|m| m.t.has(Trait::Seasoned)).count();
        (rounds, before - d.run.money, 2 * price, seasoned)
    };
    let (fast, paid, price, seasoned) = cast(2);
    assert_eq!(seasoned, 0, "the flow line casts plain");
    assert_eq!(paid, price - price / 2 / 3, "the flow line gives back a third");
    let (slow, _, _, seasoned) = cast(1);
    assert_eq!(seasoned, 1, "the slipway casts a rank up");
    assert!(slow > fast, "and slower: {slow} against {fast}");
    // one golem queued goes to the slipway, not to the foundry free beside it
    let mut d = quiet(Class::Foundry, 1, 9);
    forked(&mut d, "stapel", 1);
    let army = d.run.army.len();
    assert!(d.order(Order::Cast { key: "mekhanik".into() }));
    for _ in 0..200 {
        if d.run.army.len() > army {
            break;
        }
        d.step();
    }
    assert!(d.run.army.len() > army && d.run.army[army].t.has(Trait::Seasoned), "the slipway took it");
    // the Father's bot builds no slipway: his foundry casts nothing
    let mut d = Defense::new(Class::Foundry, 0, 13);
    d.play_bot(12, 900);
    assert!(!d.buildings.iter().any(|b| b.key == "stapel"), "a slipway for the Father");
}

#[test]
fn the_crucible_melts_a_wave_into_a_module_or_its_scrap() {
    let mut d = Defense::new(Class::Foundry, 1, 11);
    d.run.money = 5000;
    let b = forked(&mut d, "gorn", 2);
    let gu = d.buildings[b].unit;
    let mods = |d: &Defense| d.run.army.iter().map(|m| m.mods.len()).sum::<usize>();
    let (before, loot) = (mods(&d), d.stats.income[Src::Loot as usize]);
    let broken = d.broken;
    let mut rounds = 0;
    let mut beside = false;
    while d.broken == broken && rounds < 400 && !d.over {
        let live: Vec<usize> = d.bt.live().collect();
        for u in live {
            if d.bt.units[u].side == 1 && d.bt.units[u].present() {
                d.bt.hurt(u, 100_000, Dmg::Blunt);
            }
        }
        beside = d.bt.live().any(|k| k != gu && d.bt.units[k].side == 0 && d.bt.units[k].present() && d.bt.units[k].t.golem && d.bt.dist(gu, k) <= 1);
        d.step();
        rounds += 1;
    }
    assert!(d.broken > broken, "the wave broken");
    if beside {
        assert!(mods(&d) > before, "a module for the golem beside");
    } else {
        assert!(d.stats.income[Src::Loot as usize] >= loot + 10.0, "the scrap paid, none beside");
    }
}

#[test]
fn the_quick_clutch_lays_larvae_the_heavy_one_big_bodies() {
    let laid = |f: u8| {
        let mut d = quiet(Class::Swarm, 0, 13);
        d.run.extra = 1000;
        forked(&mut d, "kladka", f);
        let names: Vec<String> = d.bt.live().map(|k| d.bt.units[k].t.name.to_string()).collect();
        for _ in 0..12 {
            d.step();
        }
        d.bt.live().filter(|&k| d.bt.units[k].side == 0 && d.bt.units[k].present()).map(|k| d.bt.units[k].t.clone()).filter(|t| !names.contains(&t.name.to_string()) || t.has(Trait::Seasoned)).collect::<Vec<_>>()
    };
    assert!(laid(1).iter().any(|t| t.name == "Личинка"), "the quick clutch lays larvae");
    assert!(laid(2).iter().any(|t| t.has(Trait::Seasoned)), "the heavy clutch lays bodies a rank up");
}

#[test]
fn the_ambush_nest_stuns_and_hatches_round_the_first_foe() {
    let mut d = quiet(Class::Swarm, 0, 15);
    d.run.extra = 1000;
    let b = forked(&mut d, "gnezdo", 2);
    let u = d.buildings[b].unit;
    let (x, y, f) = (d.bt.units[u].x, d.bt.units[u].y, d.bt.units[u].fp());
    let foe = dummy(&mut d, x + f, y);
    let hatched = d.stats.hatched;
    d.bt.log = Some(vec![]);
    d.step();
    assert!(d.bt.log.iter().flatten().any(|e| matches!(e, sim::battle::Event::Stun { t } if *t == foe)), "the ambush stuns");
    assert!(d.stats.hatched >= hatched + 4, "the bodies came out round it: {}", d.stats.hatched - hatched);
    // once a wave
    d.bt.log = Some(vec![]);
    d.step();
    assert!(!d.bt.log.iter().flatten().any(|e| matches!(e, sim::battle::Event::Stun { .. })), "once a wave");
}

#[test]
fn the_spill_gland_pours_slime_the_jet_hits_a_row() {
    let mut d = quiet(Class::Swarm, 0, 17);
    let b = forked(&mut d, "zheleza", 2);
    let u = d.buildings[b].unit;
    let (x, y) = (d.bt.units[u].x, d.bt.units[u].y);
    let foe = dummy(&mut d, x + 4, y);
    for _ in 0..6 {
        d.step();
    }
    let (fx, fy) = (d.bt.units[foe].x, d.bt.units[foe].y);
    let ground = d.bt.ground();
    let slimed = (-1..=2).flat_map(|i| (-1..=2).map(move |j| (fx + i, fy + j))).filter(|&(cx, cy)| (0..W).contains(&cx) && (0..30).contains(&cy)).any(|(cx, cy)| ground[(cy * W + cx) as usize] == GOO);
    assert!(slimed, "slime round the target");
}

#[test]
fn the_discharger_bolts_the_nearest() {
    let mut d = quiet(Class::Foundry, 1, 19);
    let b = forked(&mut d, "generator", 1);
    let u = d.buildings[b].unit;
    let (x, y, f) = (d.bt.units[u].x, d.bt.units[u].y, d.bt.units[u].fp());
    let foe = dummy(&mut d, x + f + 1, y);
    let hp = d.bt.units[foe].hp;
    d.step();
    assert!(d.bt.units[foe].hp < hp, "bolted");
}

#[test]
fn the_hollow_rampart_lets_its_bodies_out_as_it_falls() {
    let mut d = quiet(Class::Swarm, 0, 21);
    d.run.extra = 1000;
    let b = forked(&mut d, "val", 2);
    let hatched = d.stats.hatched;
    let u = d.buildings[b].unit;
    d.bt.hurt(u, 100_000, Dmg::Blunt);
    d.step();
    assert!(d.buildings[b].ruined);
    assert!(d.stats.hatched >= hatched + 2, "the bodies came out: {}", d.stats.hatched - hatched);
}

#[test]
fn the_bot_takes_forks() {
    for (class, f) in [(Class::Foundry, 1), (Class::Swarm, 2)] {
        let mut d = Defense::new(class, 0, 23);
        d.forks = f;
        d.play_bot(10, 700);
        let taken = (0..d.buildings.len()).filter(|&b| !d.fork_of(b).is_empty()).count();
        assert!(taken > 0, "{class:?}: the bot forked nothing");
    }
}

// ---------------------------------------------------------------- ways and trials

#[test]
fn every_hero_has_two_ways_of_his_own() {
    for class in [Class::Foundry, Class::Swarm] {
        for lead in class.leader_keys() {
            let ways = data::ways_of(lead);
            assert_eq!(ways.len(), 2, "{lead}: two ways");
            let growth = data::growth(lead);
            for w in ways {
                for g in &w.grow {
                    assert!(growth.iter().any(|s| &s.key == g), "{}: {g} is a step of {lead}'s paths", w.key);
                }
                for k in &w.ban {
                    let b = data::defense().buildings.iter().find(|b| &b.key == k).unwrap_or_else(|| panic!("{}: no building {k}", w.key));
                    assert!(b.leader.as_deref().is_none_or(|l| l == lead), "{}: {k} is not {lead}'s to shut", w.key);
                }
            }
        }
    }
}

#[test]
fn a_way_is_taken_before_the_first_wave_its_summits_and_bans_with_it() {
    let mut d = Defense::new(Class::Foundry, 1, 25);
    assert!(!d.take_way("w_nomad"), "not the Inventor's");
    assert!(d.take_way("w_current"));
    assert!(d.run.growth.iter().any(|g| g == "inventor_grid"), "the Grid from the start");
    assert_eq!(d.power_of("generator"), sim::data::building("generator").power / 2, "the grid drinks half a generator's");
    assert_eq!(d.power_of("bashnya"), sim::data::building("bashnya").power, "a tower eats as it ate");
    assert!(!d.take_way("w_proto"), "one way a defense");
    // the growth offers the steps below the summit, not the summit
    let offer = d.run.growth_offer();
    assert!(!offer.iter().any(|g| g == "inventor_grid"));
    // past the first wave none is taken
    let mut d = Defense::new(Class::Foundry, 1, 25);
    while d.wave == 0 {
        d.step();
    }
    assert!(!d.take_way("w_proto"));
}

#[test]
fn the_forge_awakes_for_the_father_the_last_of_his_kind_comes_back_a_wave_late() {
    let mut d = quiet(Class::Foundry, 0, 27);
    assert!(!d.can_cast("mekhanik"));
    assert!(d.take_way("w_forge"));
    assert!(d.can_cast("mekhanik"), "the Father casts with the forge awake");
    // the last of his kind: a rank up, and fallen he is cast anew a wave longer
    let mut d = quiet(Class::Foundry, 0, 29);
    assert!(d.take_way("w_last"));
    let colossus = (0..d.bt.units.len()).find(|&u| d.bt.units[u].present() && d.bt.units[u].t.name == "Отец колосса").unwrap();
    assert!(d.bt.units[colossus].t.has(Trait::Seasoned), "a rank up");
    d.bt.hurt(colossus, 1_000_000, Dmg::Blunt);
    let r = sim::data::defense();
    let back = |d: &Defense| d.bt.live().any(|u| d.bt.units[u].present() && d.bt.units[u].t.name == "Отец колосса");
    for _ in 0..r.leader_return + 2 {
        d.step();
    }
    assert!(!back(&d), "not back as a leader comes back");
    for _ in 0..r.wave_rounds + 2 {
        d.step();
    }
    assert!(back(&d), "back a wave later");
    assert!(!d.can_cast("mekhanik"), "his foundry sleeps");
}

#[test]
fn the_ways_set_their_rules() {
    // Сырой прототип: leadership one less
    let mut d = Defense::new(Class::Foundry, 1, 31);
    let cap = d.run.lead_cap();
    assert!(d.take_way("w_proto"));
    assert_eq!(d.run.lead_cap(), cap - 1);
    // Чужими руками: the swarm's limit a quarter less
    let mut d = Defense::new(Class::Swarm, 1, 33);
    let limit = d.run.limit();
    assert!(d.take_way("w_hands"));
    assert_eq!(d.run.limit(), limit * 3 / 4);
    // Город-крепость: golems twice the price
    let mut d = Defense::new(Class::Foundry, 3, 35);
    let price = d.cast_price("mekhanik");
    assert!(d.take_way("w_citadel"));
    assert_eq!(d.cast_price("mekhanik"), 2 * price);
    // Всё на запчасти: a building fallen gives half its price back, and its ruin stays
    let mut d = quiet(Class::Foundry, 2, 37);
    assert!(d.take_way("w_scrap"));
    let (x, y) = free(&d, "stena");
    assert!(d.order(Order::Build { key: "stena".into(), x, y }));
    let b = d.buildings.len() - 1;
    let money = d.run.money;
    let u = d.buildings[b].unit;
    d.bt.hurt(u, 100_000, Dmg::Blunt);
    d.step();
    assert!(d.run.money >= money + d.buildings[b].paid / 2, "half the price back");
    assert!(!d.restorable(b), "no ruin built again");
    // Без тормозов: no walls
    let mut d = Defense::new(Class::Foundry, 2, 39);
    assert!(d.take_way("w_brakes"));
    assert!(!d.allowed("stena"));
}

#[test]
fn the_sated_devourer_grows_not_but_feeds_the_swarm() {
    let mut d = quiet(Class::Swarm, 2, 41);
    d.run.extra = 1000;
    assert!(d.take_way("w_sated"));
    let (x, y) = free(&d, "zheludok");
    assert!(d.order(Order::Build { key: "zheludok".into(), x, y }));
    let dv = (0..d.bt.units.len()).find(|&u| d.bt.units[u].present() && d.bt.units[u].t.has(Trait::Grows)).unwrap();
    let hatched = d.stats.hatched;
    for _ in 0..6 {
        let foe = d.bt.arrive(1, data::unit("mechnik"), x + 3, y, 3).unwrap();
        d.bt.hurt(foe, 100_000, Dmg::Blunt);
        d.step();
    }
    assert!(d.bt.units[dv].meals >= 4, "he ate: {}", d.bt.units[dv].meals);
    assert_eq!(d.bt.units[dv].growth, 0, "and did not grow");
    assert!(d.stats.hatched >= hatched + 2 * 4, "two bodies a meal: {}", d.stats.hatched - hatched);
}

#[test]
fn the_plague_yard_lets_out_four_larvae() {
    let larvae = |yard: bool| {
        let mut d = quiet(Class::Swarm, 3, 43);
        if yard {
            assert!(d.take_way("w_yard"));
        }
        let foe = d.bt.arrive(1, data::unit("mechnik"), 20, 15, 3).unwrap();
        d.bt.infect(foe, 0);
        let before = d.bt.tally[0].plague_larvae;
        d.bt.hurt(foe, 100_000, Dmg::Blunt);
        d.step();
        d.bt.tally[0].plague_larvae - before
    };
    assert_eq!(larvae(false), 2);
    assert_eq!(larvae(true), 4);
}

#[test]
fn the_trials_count_what_the_defense_did() {
    let mut d = Defense::new(Class::Swarm, 3, 45);
    d.play_bot(8, 600);
    let t = d.bt.tally[0];
    assert!(t.infected > 0, "the Plague infected");
    let yard = data::way("w_yard").unwrap();
    assert_eq!(d.trial(yard).0, t.plague_larvae);
    let w = data::way("w_plague").unwrap();
    assert_eq!(d.trial(w), (t.infected, w.n));
    assert_eq!(d.trials_met().len(), data::ways_of("kukushka").iter().filter(|w| d.trial(w).0 >= d.trial(w).1).count());
    // the leader's streak: waves broken with him never fallen; the Colossus's kills (no leader's mark on him: the
    // defense counts its leader's)
    let mut d = Defense::new(Class::Foundry, 0, 47);
    d.play_bot(6, 500);
    assert!(d.deeds.best_streak <= d.broken);
    assert!(d.deeds.leader_kills > 0, "the Colossus felled none");
    // a frontier held with a spire never lost
    let dome = data::way("w_dome").unwrap();
    let mut d = Defense::new(Class::Swarm, 1, 49);
    assert_eq!(d.trial(dome), (0, 1), "no spire built");
    d.broken = HOLD;
    d.won = true;
    assert_eq!(d.trial(dome), (0, 1), "held, but no spire built");
}

#[test]
fn the_reforge_forges_the_lowest_module_of_the_army_wherever_its_golem_stands() {
    let mut d = quiet(Class::Foundry, 1, 51);
    let b = forked(&mut d, "sklad", 2);
    // a module to forge, on the first of the army, wherever it stands; the yard's scrap enough for two levels and a half
    d.run.army[0].mods.push("remont".into());
    let paid = d.stats.income[Src::Loot as usize];
    d.buildings[b].forged = 12.5;
    d.step();
    assert_eq!(d.run.raised, 2, "two levels forged");
    assert!((d.buildings[b].forged - 2.5).abs() < 0.01, "the rest kept: {}", d.buildings[b].forged);
    assert_eq!(d.stats.income[Src::Loot as usize], paid, "forged, not paid");
    // nothing left to forge: the scrap is paid
    for m in &mut d.run.army {
        for j in 0..m.mods.len() {
            while m.level(j) < 3 {
                let lv = m.level(j) + 1;
                while m.levels.len() < m.mods.len() {
                    m.levels.push(1);
                }
                m.levels[j] = lv;
            }
        }
    }
    d.buildings[b].forged = 12.0;
    d.step();
    assert!(d.stats.income[Src::Loot as usize] > paid, "paid when nothing is left to forge");
}

/// Перековка, the sorting's mirror: the corpse in mail goes to the forge, the wolf's hide pays as ever.
#[test]
fn the_reforge_forges_the_metal_and_pays_the_rest() {
    let take = |fork: u8| {
        let mut d = quiet(Class::Foundry, 1, 53);
        let b = forked(&mut d, "sklad", fork);
        d.run.army[0].mods.push("remont".into());
        let (yx, yy, yf) = {
            let u = &d.bt.units[d.buildings[b].unit];
            (u.x, u.y, u.fp())
        };
        let mail = dummy(&mut d, yx + yf, yy);
        let mut wolf = data::unit("volk");
        wolf.speed = 0;
        let wolf = d.bt.arrive(1, wolf, yx + yf, yy + 2, 3).expect("room for the wolf");
        d.set_worth(mail, 10.0);
        d.set_worth(wolf, 10.0);
        d.step();
        for k in [mail, wolf] {
            d.bt.hurt(k, 100_000, Dmg::Pierce);
        }
        let paid = d.stats.income[Src::Loot as usize];
        let forged = d.buildings[b].forged;
        d.step();
        d.step();
        assert!(d.bt.units[mail].spent && d.bt.units[wolf].spent, "both taken");
        (d.stats.income[Src::Loot as usize] - paid, d.buildings[b].forged - forged + d.run.raised as f32 * 5.0)
    };
    let (sort_paid, sort_forged) = take(1);
    let (re_paid, re_forged) = take(2);
    assert!(sort_paid > 0.0 && sort_forged == 0.0, "the sorting pays for the mail: {sort_paid}, {sort_forged}");
    assert!(re_forged > 0.0, "the mail forged: {re_forged}");
    assert!(re_paid > 0.0 && re_paid < sort_paid, "the hide paid, less than the mail twice: {re_paid} vs {sort_paid}");
}
