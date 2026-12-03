//! The run's journey (CONCEPT.md, «События», «Торговец», «Жар», «Открытия»): every event's every option does what it
//! says for every leader, the chains come back an act later, an ambush does not end the run; the trader's new goods,
//! buying back, whetting and digesting; the burdens of Heat and the curses; what is shut is never offered.

use sim::data;
use sim::model::{Affix, Artifact, Weather};
use sim::run::{self, Burden, Class, Effect, Find, Kind, Reward, Run, Target, HEAT};

/// A run of the class and leader a few battles in: some money, a module or a mutation, an artifact asleep.
fn grown(class: Class, leader: usize) -> Run {
    let mut r = Run::new(class, leader, 3 + leader as u64);
    r.money = 60;
    r.fight = 4;
    if let Some(o) = r.find(3, false).into_iter().find(|o| o.find != Find::Units) {
        let to = r.targets(&o).into_iter().next();
        r.take_find(&o, to.as_ref());
    }
    if r.artifacts.is_empty() {
        r.take(&Reward::Artifact(Artifact::Grani));
    }
    if class == Class::Swarm {
        for _ in 0..40 {
            r.take(&Reward::Brood(vec![data::osob()]));
        }
    }
    r
}

#[test]
fn every_option_of_every_event_does_its_part() {
    for class in [Class::Foundry, Class::Swarm] {
        for leader in 0..4 {
            let lead = class.leader_keys()[leader];
            for (id, ev) in data::events().iter().enumerate() {
                if ev.class.is_some_and(|c| c != class) || ev.leader.as_deref().is_some_and(|l| l != lead) {
                    continue;
                }
                for o in 0..ev.options.len() {
                    let mut r = grown(class, leader);
                    if !r.event_can(id, o) {
                        continue;
                    }
                    let money = r.money;
                    let out = r.event_choose(id, o);
                    assert!(r.seen.contains(&ev.key), "{}: taken, not remembered", ev.key);
                    assert!(r.stopped, "{}: an event is a stop", ev.key);
                    assert!(r.army.iter().any(|m| r.is_leader(m)), "{}: the leader is never lost", ev.key);
                    let fx = &ev.options[o];
                    // what can be said of it for sure, chance aside
                    for e in fx {
                        match e {
                            Effect::Artifact | Effect::Cursed | Effect::Relic(_) => assert!(!out.got.is_empty(), "{} {o}: no artifact", ev.key),
                            Effect::Fight => {
                                let f = out.fight.as_ref().expect("an ambush to fight");
                                assert_eq!(f.kind, Kind::Ambush);
                                assert!(!f.enemy.is_empty());
                            }
                            Effect::Find | Effect::Grow => assert!(!out.rewards.is_empty() || r.money > money, "{} {o}: nothing to choose", ev.key),
                            Effect::Feed => assert!(r.fed),
                            Effect::Flag(f) => assert!(r.flags.iter().any(|(x, _)| x == f)),
                            _ => {}
                        }
                    }
                    if fx.iter().any(|e| matches!(e, Effect::Chance(..))) {
                        assert!(out.lucky.is_some(), "{} {o}: a chance with no luck told", ev.key);
                    }
                }
            }
        }
    }
}

#[test]
fn a_chain_comes_back_three_battles_later() {
    let mut r = Run::new(Class::Foundry, 0, 9);
    let knight = data::events().iter().position(|e| e.key == "knight").unwrap();
    let debt = data::events().iter().position(|e| e.key == "knight_debt").unwrap();
    r.fight = 2;
    r.money = 20;
    assert!(!r.events_fit().iter().any(|&(i, _)| i == debt), "not before the knight is spared");
    r.event_choose(knight, 0);
    assert!(!r.events_fit().iter().any(|&(i, _)| i == debt), "not in the same act");
    r.fight = 5;
    let fit = r.events_fit();
    let w = fit.iter().find(|&&(i, _)| i == debt).map(|&(_, w)| w);
    assert_eq!(w, Some(3), "three battles on, the knight comes back, likelier than the rest");
    // the swarm's knight is another story
    let mut s = Run::new(Class::Swarm, 0, 9);
    s.flags.push(("knight".into(), 1));
    s.fight = 5;
    assert!(!s.events_fit().iter().any(|&(i, _)| i == debt));
    let brood = data::events().iter().position(|e| e.key == "knight_brood").unwrap();
    assert!(s.events_fit().iter().any(|&(i, _)| i == brood));
}

#[test]
fn events_come_once_and_for_their_own() {
    let mut r = Run::new(Class::Swarm, 1, 4);
    r.fight = 6;
    let faction = r.faction().key.clone();
    for (i, _) in r.events_fit() {
        let e = &data::events()[i];
        assert!(e.class.is_none_or(|c| c == Class::Swarm));
        assert!(e.leader.as_deref().is_none_or(|l| l == "razum"));
        assert!(e.faction.as_deref().is_none_or(|f| f == faction));
    }
    let (first, _) = r.events_fit()[0];
    r.event_choose(first, r.event(first).unwrap().options.len() - 1);
    assert!(!r.events_fit().iter().any(|&(i, _)| i == first), "an event taken does not come again");
}

#[test]
fn an_ambush_lost_does_not_end_the_run() {
    let mut r = Run::new(Class::Foundry, 1, 21);
    let convoy = data::events().iter().position(|e| e.key == "convoy").unwrap();
    let out = r.event_choose(convoy, 0);
    let amb = out.fight.expect("the convoy's guards");
    let (_, idx) = r.fighters();
    // every fighter fell, the enemy stands
    let res = run::BattleResult { won: false, dead: (0..idx.len()).collect(), ..Default::default() };
    let fight = r.fight;
    let rewards = r.after_battle(&amb, &res);
    assert!(r.over.is_none(), "the run goes on");
    assert_eq!(r.fight, fight);
    assert!(rewards.iter().all(|x| matches!(x, Reward::Awoke(_))));
    assert!(r.broken() > 0, "the fallen stay fallen");
    assert!(r.stopped, "the stop is still taken");
    // won: an elite's spoils, still not one of the run's battles
    let mut r = Run::new(Class::Foundry, 1, 21);
    let amb = r.event_choose(convoy, 0).fight.unwrap();
    let res = run::BattleResult { won: true, ..Default::default() };
    let rewards = r.after_battle(&amb, &res);
    assert_eq!(r.fight, 0);
    assert!(rewards.iter().any(|x| matches!(x, Reward::Artifact(_))), "an elite's artifact");
    assert!(rewards.iter().any(|x| matches!(x, Reward::Find(_))));
}

#[test]
fn the_trader_draws_anew_buys_back_whets_and_digests() {
    let mut r = Run::new(Class::Foundry, 1, 8);
    r.money = 100;
    let mut shop = r.shop();
    let p0 = r.reroll_price(&shop);
    assert!(r.reroll(&mut shop));
    assert!(r.reroll_price(&shop) > p0, "dearer each time");
    assert_eq!(r.money, 100 - p0);
    // an artifact bought back
    r.take(&Reward::Artifact(Artifact::Chasy));
    let m = r.money;
    assert!(r.sell_artifact(Artifact::Chasy));
    assert!(!r.artifacts.contains(&Artifact::Chasy));
    assert_eq!(r.money, m + run::SELL.0);
    // the whetting: a golem's module a level up, once
    let i = (0..r.army.len()).find(|&i| !r.army[i].mods.is_empty() || r.fits(i, "flail")).unwrap();
    if r.army[i].mods.is_empty() {
        let o = run::Offer { key: "flail".into(), units: vec![], price: 0, find: Find::Module("flail".into()) };
        assert!(r.take_find(&o, Some(&Target::Member(i))));
    }
    let o = r.whet_offer();
    assert!(r.targets(&o).contains(&Target::Member(i)));
    assert!(r.buy_whet(&mut shop, i));
    assert_eq!(r.army[i].level(0), 2);
    assert!(!r.buy_whet(&mut shop, i), "once a visit");
    // the swarm digests a mutation: gone whole, its biomass back
    let mut s = Run::new(Class::Swarm, 0, 8);
    let k = s.mutations_open()[0].key.clone();
    s.mutate(&k);
    s.mutate(&k);
    let mut shop = s.shop();
    let m = s.money;
    assert!(s.digest(&mut shop, &k));
    assert_eq!(s.mutation_level(&k), 0);
    assert_eq!(s.money, m + 2 * run::DIGEST);
}

#[test]
fn heat_puts_its_burdens_on() {
    let lvl = |b: Burden| HEAT.iter().position(|&x| x == b).unwrap() as u8 + 1;
    // greed: a quarter less pay
    let mut r = Run::start(Class::Foundry, 1, 5, lvl(Burden::Greed), vec![]);
    let node = r.path.iter().find(|n| n.kind.is_battle()).unwrap().clone();
    let got = r.after_battle(&node, &run::BattleResult { won: true, ..Default::default() });
    assert!(matches!(got[0], Reward::Money(n) if n == node.reward * 3 / 4));
    // dear: the trader half again
    let cheap = Run::new(Class::Swarm, 0, 5).shop();
    let dear = Run::start(Class::Swarm, 0, 5, lvl(Burden::Dear), vec![]).shop();
    assert_eq!(dear.service, (cheap.service * 3 + 1) / 2);
    // lean: less leadership, a smaller limit
    assert_eq!(Run::start(Class::Foundry, 1, 5, 8, vec![]).lead_cap() + 2, Run::new(Class::Foundry, 1, 5).lead_cap());
    assert_eq!(Run::start(Class::Swarm, 1, 5, 8, vec![]).limit() + 10, Run::new(Class::Swarm, 1, 5).limit());
    // storms: weather from the first battle; twins: elites with two faces; tyrants: a boss with one
    let (mut storm, mut twins, mut tyrant) = (false, false, false);
    for seed in 0..40 {
        let mut r = Run::start(Class::Foundry, 1, seed, 8, vec![]);
        storm |= r.path.iter().any(|n| n.weather != Weather::Clear);
        for _ in 0..5 {
            for n in &r.path {
                if n.kind == Kind::Elite {
                    assert_ne!(n.affix2, Affix::None, "an elite with two affixes");
                    assert_ne!(n.affix, n.affix2);
                    twins = true;
                }
                if n.kind == Kind::Boss {
                    assert_ne!(n.affix, Affix::None, "a tyrant has a face");
                    tyrant = true;
                }
            }
            r.fight += 1;
            r.stopped = true;
            r.fork();
        }
    }
    assert!(storm && twins && tyrant);
    // scarce: two finds
    let mut r = Run::start(Class::Foundry, 1, 5, 8, vec![]);
    let node = r.path.iter().find(|n| n.kind.is_battle()).unwrap().clone();
    let got = r.after_battle(&node, &run::BattleResult { won: true, ..Default::default() });
    assert!(got.iter().any(|x| matches!(x, Reward::Find(f) if f.len() == 2)));
}

#[test]
fn a_curse_weighs_and_can_be_lifted() {
    let mut r = Run::new(Class::Foundry, 1, 6);
    r.curses.push(Burden::Frail);
    let lead = r.army.iter().find(|m| r.is_leader(m)).unwrap().clone();
    assert!(r.body(&lead).hp < lead.t.hp, "frail: a tenth less health");
    let cross = data::events().iter().position(|e| e.key == "crossroads").unwrap();
    r.money = 20;
    r.fight = 4;
    assert!(r.event_can(cross, 0));
    let out = r.event_choose(cross, 0);
    assert_eq!(out.cured, Some(Burden::Frail));
    assert!(r.curses.is_empty());
    assert!(!r.event_can(cross, 0), "nothing left to lift");
}

#[test]
fn what_is_shut_is_never_offered() {
    let shut = data::unlocks().locked(0);
    assert!(!shut.is_empty());
    for class in [Class::Foundry, Class::Swarm] {
        for leader in 0..2 {
            let mut r = Run::start(class, leader, 12, 0, shut.clone());
            r.money = 500;
            for _ in 0..30 {
                for o in r.find(3, true) {
                    match &o.find {
                        Find::Module(k) | Find::Mutation(k) => assert!(!shut.contains(k), "{k} is shut"),
                        _ => {}
                    }
                }
                let shop = r.shop();
                for (a, _, _) in &shop.artifacts {
                    assert!(!shut.iter().any(|k| k == a.key()), "{} is shut", a.key());
                }
                r.fight = (r.fight + 1) % 14;
            }
            for (i, _) in r.events_fit() {
                assert!(!shut.contains(&data::events()[i].key));
            }
        }
    }
    // the experience opens it all, step by step
    let last = data::unlocks().tiers.last().unwrap().xp;
    assert!(data::unlocks().locked(last).is_empty());
    assert!(data::unlocks().next(last).is_none());
}
