//! The defense's late waves (docs/DEFENSE.md, «Поздние волны»): the seasoned blow and mind, the press into the gap,
//! the head clear after a muddle, the clutches' store of eggs, the reek over slime that spares the striker's own.

use sim::battle::{Battle, Event, GOO};
use sim::data::*;
use sim::defense::{Defense, Order};
use sim::model::{Dmg, Template, Trait};
use sim::run::Class;

/// A body that strikes hard and does not fall: `ranks` times seasoned.
fn striker(ranks: u32) -> Template {
    let mut t = soldat();
    t.bonus = 200;
    t.hp = 9999;
    t.speed = 0;
    for _ in 0..ranks {
        t.traits.push(Trait::Seasoned);
    }
    t
}

/// A small body of one health that strikes no one.
fn small() -> Template {
    let mut t = rabochaya();
    t.hp = 1;
    t.speed = 0;
    t.traits.push(Trait::NoAttack);
    t
}

/// Матёрый: a seasoned blow, having felled a small body, goes on into those beside it — three more at the second rank;
/// a plain one fells the one.
#[test]
fn a_seasoned_blow_goes_on() {
    let felled = |ranks: u32| {
        let mut bt = Battle::new(3);
        bt.place(1, striker(ranks), 10, 10);
        let ring: Vec<usize> = [(9, 10), (9, 9), (9, 11), (10, 9), (10, 11), (11, 9), (11, 10), (11, 11)].iter().map(|&(x, y)| bt.place(0, small(), x, y)).collect();
        bt.step();
        ring.iter().filter(|&&k| !bt.units[k].alive).count()
    };
    assert_eq!(felled(0), 1, "a plain blow fells one");
    assert!(felled(2) >= 3, "the second rank's blow went no farther: {}", felled(2));
}

/// Напор: a wave's body that fells one of the defense close steps into its place — in the defense's endless battle
/// only.
#[test]
fn the_wave_presses_into_the_gap() {
    let stands = |endless: bool| {
        let mut bt = Battle::new(4);
        if endless {
            bt = bt.endless();
        }
        let mut s = striker(0);
        s.speed = 2;
        let a = bt.place(1, s, 10, 10);
        bt.place(0, small(), 9, 10);
        bt.place(0, small(), 1, 28); // the defense stands on
        bt.step();
        (bt.units[a].x, bt.units[a].y)
    };
    assert_eq!(stands(true), (9, 10), "the wave did not step into the gap");
    assert_eq!(stands(false), (10, 10), "a plain battle's body stepped in");
}

/// Ясная голова: a mind muddled one round is clear the next — it cannot be muddled two rounds running.
#[test]
fn a_muddled_mind_clears() {
    let mut bt = Battle::new(5).endless();
    let t = bt.place(1, small(), 20, 10);
    bt.place(0, small(), 2, 10);
    bt.step();
    let r = bt.round;
    bt.muddle(t);
    assert_eq!(bt.units[t].muddled, r + 1);
    bt.step(); // muddled this round: no muddle for the next
    bt.muddle(t);
    assert_eq!(bt.units[t].muddled, r + 1, "muddled two rounds running");
    bt.step(); // clear: it may be muddled again
    bt.muddle(t);
    assert_eq!(bt.units[t].muddled, r + 3);
}

/// Матёрый: a seasoned mind holds — the third rank shrugs off three muddles in four.
#[test]
fn a_seasoned_mind_holds() {
    let took = |ranks: u32| {
        let mut bt = Battle::new(6).endless();
        let mut t = small();
        for _ in 0..ranks {
            t.traits.push(Trait::Seasoned);
        }
        let foes: Vec<usize> = (0..200).map(|k| bt.place(1, t.clone(), 12 + k % 20, k / 20)).collect();
        bt.place(0, small(), 2, 10);
        bt.step();
        for &k in &foes {
            bt.muddle(k);
        }
        foes.iter().filter(|&&k| bt.units[k].muddled > 0).count()
    };
    assert_eq!(took(0), 200);
    let held = took(3);
    assert!((25..=75).contains(&held), "a third-rank mind took {held} muddles of 200");
}

/// Запас яиц: a clutch lays from a wave's store — its rate for a wave's rounds — and lays no more till a wave is
/// broken.
#[test]
fn a_clutch_lays_a_waves_store() {
    let mut d = Defense::new(Class::Swarm, 1, 7);
    d.next_wave = u32::MAX;
    d.run.money = 1000;
    let (x, y) = (0..sim::battle::ZONE).flat_map(|x| (0..30).map(move |y| (x, y))).find(|&(x, y)| d.can_build("kladka", x, y)).expect("room");
    assert!(d.order(Order::Build { key: "kladka".into(), x, y }));
    let b = d.buildings.len() - 1;
    let store = data_rounds();
    for _ in 0..store + 10 {
        // the swarm keeps dying: the clutch never stops for the limit
        let bodies: Vec<usize> = (0..d.bt.units.len()).filter(|&k| d.bt.units[k].side == 0 && d.bt.units[k].present() && d.bt.units[k].t.is_army() && !d.bt.units[k].t.has(Trait::Leader)).collect();
        for k in bodies {
            d.bt.hurt(k, 1000, Dmg::Blunt);
        }
        d.step();
        assert!(d.buildings[b].laid <= store, "laid {} past the store of a level-1 clutch", d.buildings[b].laid);
    }
    assert_eq!(d.buildings[b].laid, store, "the clutch stopped short of its store");
}

/// A level-1 clutch alone: its store is a wave's rounds.
fn data_rounds() -> u32 {
    defense().wave_rounds
}

/// The reek over slime (acid into it) chokes the striker's enemies, not its own standing in the slime.
#[test]
fn the_reek_spares_the_strikers_own() {
    let mut bt = Battle::new(8).with_log();
    for x in 8..=12 {
        for y in 8..=12 {
            bt.pour(x, y, GOO);
        }
    }
    let mut biter = striker(0);
    biter.dmg = Dmg::Acid;
    biter.bonus = 2;
    biter.speed = 0;
    bt.place(0, biter, 10, 10);
    let own = bt.place(0, small(), 10, 11);
    let mut foe = rabochaya();
    foe.hp = 999;
    foe.speed = 0;
    foe.traits.push(Trait::NoAttack);
    let e = bt.place(1, foe.clone(), 11, 10);
    let e2 = bt.place(1, foe, 12, 11);
    bt.step();
    // the poison the reek gave, seen as it bites (a little of it is gone in the round's tick)
    let choked = |k: usize| bt.log.as_ref().unwrap().iter().any(|ev| matches!(ev, Event::Poison { t, .. } if *t == k)) || bt.units[k].poison > 0;
    assert!(!choked(own), "the reek choked the striker's own");
    assert!(choked(e) && choked(e2), "the reek choked no enemy");
}

/// Larvae that crawl out of an infected body, every third round, in `rounds` rounds: of side 0's, the body standing
/// with side `host`, the swarm's limit `cap` (none — no limit) with the swarm's twenty small bodies on the field.
fn crawled(host: u8, cap: Option<u32>, rounds: u32) -> usize {
    let mut bt = Battle::new(9).endless();
    bt.cap[0] = cap;
    let mut body = soldat();
    body.hp = 9999;
    body.speed = 0;
    body.traits.push(Trait::NoAttack);
    let h = bt.place(host, body, 18, 15);
    bt.units[h].infected = Some(0);
    for k in 0..20 {
        bt.place(0, small(), 1 + k % 4, 2 + k / 4);
    }
    bt.place(1, small(), 34, 28); // an enemy stands on: the battle goes on
    for _ in 0..rounds {
        bt.step();
    }
    bt.units.iter().filter(|u| u.side == 0 && u.t.name == "Личинка").count()
}

/// A parasite in an enemy's body lets out a larva every third round; a body of the swarm's own (a puppet, its larvae
/// working it) lets none out while it stands — and none crawls out past the swarm's limit.
#[test]
fn a_parasite_crawls_out_of_an_enemy_under_the_limit() {
    assert_eq!(crawled(1, None, 6), 2, "a larva every third round out of an infected enemy");
    assert_eq!(crawled(0, None, 6), 0, "the swarm's own body let larvae out");
    assert_eq!(crawled(1, Some(20), 6), 0, "a larva past the swarm's limit");
}

/// How far a wolf walks in a round out of the swarm's honey of `level` (its body's fallen flooded it).
fn wades(level: u32) -> i32 {
    let mut bt = Battle::new(10).endless();
    let mut comb = small();
    for _ in 0..level {
        comb.traits.push(Trait::Honey);
    }
    let c = bt.place(0, comb, 20, 10);
    bt.hurt(c, 1000, Dmg::Blunt);
    assert_eq!(bt.honey()[(10 * sim::battle::W + 21) as usize], 0, "the fallen comb flooded no honey");
    bt.place(0, small(), 2, 10); // what the wolf goes for, far off
    let mut wolf = unit("volk");
    wolf.traits.clear();
    let w = bt.place(1, wolf, 21, 10);
    bt.step();
    21 - bt.units[w].x
}

/// Вязкий мёд: an enemy in the swarm's honey wades — a step a round, not three; it is not held fast (the defense's
/// honey never dries, and a wave held fast in it stood for ever).
#[test]
fn the_honey_slows_and_holds_no_one_fast() {
    assert_eq!(wades(1), 3, "the first level's honey slowed the wolf");
    assert_eq!(wades(2), 1, "the viscous honey: a step a round");
}

/// Сытое брюхо: the Devourer is grown full at his second stage (at his third with Третья ступень) — then the
/// defense's stomach turns his meals into bodies of his swarm.
#[test]
fn the_devourer_grows_full() {
    let mut bt = Battle::new(11).endless();
    let d = bt.place(0, unit("pozhiratel"), 4, 10);
    bt.place(1, small(), 30, 10);
    assert!(!bt.grown_full(d));
    for _ in 0..4 {
        bt.feed(d);
    }
    assert_eq!(bt.units[d].growth, 2);
    assert!(bt.grown_full(d), "the second stage is his last");
    let mut third = unit("pozhiratel");
    third.traits.push(Trait::ThirdStage);
    let t = bt.place(0, third, 4, 20);
    bt.units[t].growth = 2;
    assert!(!bt.grown_full(t), "with the third stage he grows on");
}
