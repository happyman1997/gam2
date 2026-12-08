//! Whole runs played by a simple bot (the first road, every spoil taken, the first find, an evolution when it can,
//! what it can afford at the trader, the first event option it can take, rest at camp): a run goes from the first battle to its end for every
//! leader of both classes; the forks are quick enough to build between screens.

use sim::run::{self, Class, Kind, Reward, Run};
use std::time::Instant;

/// The spoils: the first find that can go somewhere (bodies join, a part onto its first target), the leader's first
/// growth, the rest as it comes.
fn spoils(r: &mut Run, rewards: &[Reward]) {
    for rw in rewards {
        match rw {
            Reward::Find(offers) => {
                // up to three to choose from (fewer when little is left: the swarm's pool late in a run, a Father of
                // the Colossus with two modules that fit)
                assert!((1..=3).contains(&offers.len()), "{} finds", offers.len());
                for o in offers {
                    let to = r.targets(o).into_iter().next();
                    if (o.find == run::Find::Units || to.is_some()) && r.take_find(o, to.as_ref()) {
                        break;
                    }
                }
            }
            Reward::Growth(keys) => {
                assert!(!keys.is_empty() && keys.len() <= 2);
                r.grow(&keys[0]);
            }
            other => {
                if r.can_take(other) {
                    r.take(other)
                }
            }
        }
    }
}

fn play_run(class: Class, leader: usize, seed: u64) -> (Run, f64) {
    let mut r = Run::new(class, leader, seed);
    let mut fork_secs = 0.0f64;
    let mut steps = 0;
    while r.over.is_none() {
        steps += 1;
        assert!(steps < 200, "a run that does not end");
        assert!(!r.path.is_empty(), "a fork with no road");
        let node = r.path[0].clone();
        match node.kind {
            k if k.is_battle() => {
                assert!(!node.enemy.is_empty(), "a battle with no enemy");
                let (me, _) = r.fighters();
                let seed = r.battle_seed();
                let res = run::play_in(&me, &node.enemy, seed, node.weather);
                let rewards = r.after_battle(&node, &res);
                if rewards.iter().any(|x| matches!(x, Reward::Growth(_))) {
                    assert!(node.kind == Kind::Boss, "a leader grows after a boss only");
                }
                spoils(&mut r, &rewards);
                let t = Instant::now();
                r.fork();
                fork_secs = fork_secs.max(t.elapsed().as_secs_f64());
            }
            Kind::Merchant => {
                let mut shop = r.shop();
                for i in 0..shop.offers.len() {
                    let to = r.targets(&shop.offers[i].0).into_iter().next();
                    r.buy_offer(&mut shop, i, to.as_ref());
                }
                r.buy_service(&mut shop);
                r.left_stop();
            }
            Kind::Event => {
                let opt = r.bot_option(node.event);
                assert!(r.event_can(node.event, opt), "the bot's option can be taken");
                let out = r.event_choose(node.event, opt);
                spoils(&mut r, &out.rewards);
                if let Some(amb) = out.fight {
                    assert_eq!(amb.kind, Kind::Ambush);
                    let (me, _) = r.fighters();
                    let seed = r.battle_seed();
                    let res = run::play_in(&me, &amb.enemy, seed, amb.weather);
                    let fight = r.fight;
                    let rewards = r.after_battle(&amb, &res);
                    assert_eq!(r.fight, fight, "an ambush is not one of the run's battles");
                    assert!(r.over.is_none(), "an ambush does not end the run");
                    spoils(&mut r, &rewards);
                }
                r.left_stop();
            }
            Kind::Camp => {
                r.camp_rest();
                r.left_stop();
            }
            _ => unreachable!(),
        }
    }
    (r, fork_secs)
}

#[test]
fn runs_end() {
    for class in [Class::Foundry, Class::Swarm] {
        for leader in 0..4 {
            let (r, fork) = play_run(class, leader, 11 + leader as u64);
            let mods: usize = r.army.iter().map(|m| m.mods.len()).sum();
            eprintln!("  modules on golems {mods}, swarm mutations {:?}, leader grown {:?}", r.mutations, r.growth);
            eprintln!(
                "{class:?} {}: {} after {} battles, army {}, money {}, artifacts {}, slowest fork {:.2} s",
                class.leaders()[leader],
                if r.over == Some(true) { "won" } else { "lost" },
                r.stats.won,
                r.army.len(),
                r.money,
                r.artifacts.len(),
                fork
            );
            assert!(r.army.iter().any(|m| r.is_leader(m)), "the leader is never lost");
            // past the first boss, the leader has grown
            if r.stats.won >= 5 {
                assert!(!r.growth.is_empty(), "a boss beaten and the leader the same");
            }
            // every module sits on a golem it fits, within its cells
            for m in &r.army {
                assert!(m.mods.len() <= r.cells(m), "{} carries more modules than it has cells", m.t.name);
            }
        }
    }
}

#[test]
fn saves_and_loads() {
    let r = Run::new(Class::Swarm, 2, 5);
    let s = serde_json::to_string(&r).unwrap();
    let back: Run = serde_json::from_str(&s).unwrap();
    assert_eq!(back.army.len(), r.army.len());
    assert_eq!(back.path.len(), r.path.len());
}

/// A save from before the modules had levels and the leader grew: it still loads, every module at level I.
#[test]
fn an_older_save_loads() {
    use sim::run::{Find, Offer, Target};
    let mut r = Run::new(Class::Foundry, 1, 5);
    let i = r.army.iter().position(|m| m.t.golem).unwrap();
    assert!(r.take_find(&Offer { key: "flail".into(), units: vec![], price: 0, find: Find::Module("flail".into()) }, Some(&Target::Member(i))));
    let mut v: serde_json::Value = serde_json::to_value(&r).unwrap();
    v.as_object_mut().unwrap().remove("growth");
    for m in v["army"].as_array_mut().unwrap() {
        m.as_object_mut().unwrap().remove("levels");
    }
    let back: Run = serde_json::from_value(v).expect("an older save");
    assert!(back.growth.is_empty());
    assert_eq!(back.army[i].mods, vec!["flail".to_string()]);
    assert_eq!(back.army[i].level(0), 1);
}

/// Every way a leader can grow changes something: the leader's battle body, the rest of the army's, the cells, or the
/// army itself.
#[test]
fn every_growth_does_something() {
    for class in [Class::Foundry, Class::Swarm] {
        for leader in 0..4 {
            let base = Run::new(class, leader, 3);
            let key = base.leader_key();
            let list = sim::data::growth(key);
            assert!(list.len() >= 2, "{key}: fewer than two growths");
            let look = |r: &Run| {
                let bodies: Vec<String> = r.army.iter().map(|m| format!("{:?}", r.body(m))).collect();
                let cells: Vec<usize> = r.army.iter().map(|m| r.cells(m)).collect();
                (bodies, cells, r.army.len())
            };
            for g in list {
                let mut r = base.clone();
                r.grow(&g.key);
                assert_eq!(r.growth, vec![g.key.clone()]);
                assert!(look(&r) != look(&base), "{key}: {} changes nothing", g.key);
                // taken once only
                r.grow(&g.key);
                assert_eq!(r.growth.len(), 1);
            }
            // all of them taken: each still there (a second of one kind adds to the first)
            let mut all = base.clone();
            for g in list {
                all.grow(&g.key);
            }
            for g in list {
                let mut one = base.clone();
                one.grow(&g.key);
                let leader = |r: &Run| r.body(r.army.iter().find(|m| r.is_leader(m)).unwrap());
                for a in &leader(&one).abilities {
                    let kept = leader(&all).abilities.iter().any(|b| std::mem::discriminant(a) == std::mem::discriminant(b) && a.every().unwrap_or(0) >= b.every().unwrap_or(0));
                    assert!(kept, "{key}: {} lost with the others taken", g.key);
                }
            }
            // two offered, both different, none taken already
            let mut r = base.clone();
            let first = r.growth_offer();
            assert_eq!(first.len(), 2);
            r.grow(&first[0]);
            let second = r.growth_offer();
            assert!(!second.contains(&first[0]));
        }
    }
}

/// The workshop: a module taken again is a level up (to III, then no more); a module moves between golems where it
/// fits, its level with it; melted into another of the same frame, it raises that one for its metal.
#[test]
fn modules_level_move_and_melt() {
    use sim::run::{Find, Offer, Target, MAX_LEVEL, MELT};
    // the Inventor's army: Мудрец, Орудие, Механик — small frames with two cells each
    let mut r = Run::new(Class::Foundry, 1, 9);
    let mech = r.army.iter().position(|m| m.t.name == "Механик").unwrap();
    let gun = r.army.iter().position(|m| m.t.name == "Орудие").unwrap();
    let flail = Offer { key: "flail".into(), units: vec![], price: 0, find: Find::Module("flail".into()) };
    let base = r.body(&r.army[mech]).bonus;
    assert!(r.take_find(&flail, Some(&Target::Member(mech))));
    assert_eq!(r.army[mech].level(0), 1);
    // the same again on it: level II, then III; then no more room for it there
    assert!(r.targets(&flail).contains(&Target::Member(mech)));
    assert!(r.take_find(&flail, Some(&Target::Member(mech))));
    assert!(r.take_find(&flail, Some(&Target::Member(mech))));
    assert_eq!(r.army[mech].level(0), MAX_LEVEL);
    assert_eq!(r.army[mech].mods.len(), 1);
    assert!(!r.raises(mech, "flail"));
    // a flail has no numbers to raise: each level is a harder blow
    assert_eq!(r.body(&r.army[mech]).bonus, base + 2);
    // a rocket box levelled: a round sooner, a die bigger (the gun's own mortar is not taken again: it carries one)
    let rockets = Offer { key: "rockets".into(), units: vec![], price: 0, find: Find::Module("rockets".into()) };
    assert!(r.take_find(&rockets, Some(&Target::Member(gun))));
    let at1 = r.body(&r.army[gun]).abilities.clone();
    assert!(r.take_find(&rockets, Some(&Target::Member(gun))));
    let at2 = r.body(&r.army[gun]).abilities.clone();
    assert_ne!(at1, at2, "a rocket box at level II the same as at I");
    // moved to the gun (any frame takes a flail), its level with it
    assert!(r.move_module(mech, 0, gun));
    assert!(r.army[mech].mods.is_empty());
    let j = r.army[gun].mods.iter().position(|k| k == "flail").unwrap();
    assert_eq!(r.army[gun].level(j), MAX_LEVEL);
    // the gun's cells are full now: nothing more moves onto it
    assert!(r.take_find(&flail, Some(&Target::Member(mech))));
    assert!(!r.move_module(mech, 0, gun));
    // melting needs one frame: the mechanic's flail can't go into the gun's rocket box
    let m = r.army[gun].mods.iter().position(|k| k == "rockets").unwrap();
    r.money = 10;
    assert!(!r.can_melt(mech, 0, gun, m));
    // on one golem it can: the gun's flail into its rocket box (II → III), the flail gone, the metal paid
    let f = r.army[gun].mods.iter().position(|k| k == "flail").unwrap();
    assert!(r.melt(gun, f, gun, m));
    assert_eq!(r.money, 10 - MELT);
    assert_eq!(r.army[gun].mods, vec!["rockets".to_string()]);
    assert_eq!(r.army[gun].level(0), MAX_LEVEL);
    // with no metal there is no melting
    r.money = 0;
    assert!(!r.can_melt(mech, 0, mech, 0));
}

/// The swarm (CONCEPT.md, «Рой — масса и мутации»): one kind of body; after every battle won, three mutations of its
/// leader's own pool — no other leader's, no common pool; one taken again goes a level up, to its highest and no more;
/// every body of the swarm carries them, the first form-mutation gives it that form's look.
#[test]
fn the_swarm_mutates_after_every_battle() {
    use sim::run::{Find, Offer, Target, SWARM};
    for leader in 0..4 {
        let mut r = Run::new(Class::Swarm, leader, 4);
        let own = r.leader_key().to_string();
        let names: Vec<String> = r.army.iter().filter(|m| !r.is_leader(m)).map(|m| r.body(m).name.to_string()).collect();
        assert!(names.iter().all(|n| n == "Особь"), "{own}: the swarm starts as bodies of one kind: {names:?}");
        // what its finds offer, over many: its own pool only, three at a time, all of them in time
        let mut keys = vec![];
        for _ in 0..100 {
            let f = r.find(3, false);
            assert_eq!(f.len(), 3, "{own}: not three mutations to choose from");
            for o in f {
                let Find::Mutation(k) = o.find else { panic!("{own}: bodies among the swarm's finds") };
                assert_eq!(sim::data::mutation(&k).unwrap().leader, own, "{k}: another leader's mutation with {own}");
                keys.push(k);
            }
        }
        keys.sort();
        keys.dedup();
        // a graft (привой) waits for its mutation: none is taken yet, so none is offered
        assert!(keys.iter().all(|k| sim::data::mutation(k).unwrap().on.is_none()), "{own}: a graft offered before its mutation");
        assert_eq!(keys.len(), sim::data::pool(&own).filter(|m| m.on.is_none()).count(), "{own}: some of its pool never offered");
        // taken again — the next level, up to the highest; then it is offered no more
        let k = sim::data::pool(&own).find(|m| m.max() == 3 && !m.personal).unwrap().key.clone();
        let o = Offer { key: k.clone(), units: vec![], price: 0, find: Find::Mutation(k.clone()) };
        let to = Target::Form(SWARM.to_string());
        for lv in 1..=3 {
            assert!(r.take_find(&o, Some(&to)), "{k}: level {lv} not taken");
            assert_eq!(r.mutation_level(&k), lv);
        }
        assert!(!r.take_find(&o, Some(&to)), "{k}: a fourth level");
        for _ in 0..30 {
            assert!(r.find(3, false).iter().all(|o| o.key != k), "{k}: offered at its highest level");
        }
        // every body carries it
        let body = r.army.iter().find(|m| !r.is_leader(m)).unwrap();
        let mut want = sim::data::osob();
        sim::data::mutation(&k).unwrap().apply(&mut want, 3);
        assert_eq!(r.body(body).traits, want.traits, "{k}: the body does not carry its three levels");
        // another leader's mutation: not taken
        let other = sim::data::finds().mutations.iter().find(|m| m.leader != own).unwrap().key.clone();
        assert!(!r.mutate(&other), "{other}: another leader's mutation taken by {own}");
    }
    // a mutation is a mutation — the body stays «Особь»; in the picture it reshapes the bug (the first) and grows its
    // organ on it (the next ones): the body carries them, in the order taken
    let mut r = Run::new(Class::Swarm, 1, 4);
    let body = |r: &Run| r.body(r.army.iter().find(|m| !r.is_leader(m)).unwrap());
    assert!(r.mutate("m_psi_echo"));
    assert!(body(&r).has_ability(|a| matches!(a, sim::model::Ability::Bolt { .. })));
    assert!(r.mutate("wings"));
    assert!(r.mutate("m_psi_echo"));
    assert_eq!(&*body(&r).name, "Особь", "a mutation renamed the body");
    assert_eq!(body(&r).mods, vec![("m_psi_echo".to_string(), 1), ("wings".to_string(), 1)], "the looks not in the order taken");
    assert!(body(&r).has(sim::model::Trait::Flyer));
    // a battle won: three mutations among the spoils, and the swarm refilled to its limit
    let mut r = Run::new(Class::Swarm, 0, 4);
    let node = r.path[0].clone();
    let res = sim::run::BattleResult { won: true, dead: vec![1, 2, 3], kills: 5, foe_kills: vec![], eaten: vec![], ..Default::default() };
    let spoils = r.after_battle(&node, &res);
    assert!(spoils.iter().any(|x| matches!(x, Reward::Find(f) if f.len() == 3 && f.iter().all(|o| matches!(o.find, Find::Mutation(_))))), "no mutation to choose after a battle won");
    for x in &spoils {
        r.take(x);
    }
    assert_eq!(r.points_used(), r.limit(), "the swarm not refilled to its limit");
}

/// «Ещё ячейка» of the Father of the Colossus is his alone; «Ещё аугмент» of the Inventor is every golem's.
#[test]
fn growth_cells_go_where_they_say() {
    use sim::run::{Find, Offer};
    let mut r = Run::new(Class::Foundry, 0, 3);
    r.recruit(&Offer { key: "strazh".into(), units: vec![sim::data::strazh()], price: 0, find: Find::Units });
    let lead = r.army.iter().position(|m| r.is_leader(m)).unwrap();
    let other = r.army.iter().position(|m| !r.is_leader(m) && m.t.golem).unwrap();
    let (l0, o0) = (r.cells(&r.army[lead]), r.cells(&r.army[other]));
    r.grow("colossus_cell");
    assert_eq!(r.cells(&r.army[lead]), l0 + 1);
    assert_eq!(r.cells(&r.army[other]), o0, "the colossus's cell went to another golem");
    let mut r = Run::new(Class::Foundry, 1, 3);
    let before: Vec<usize> = r.army.iter().filter(|m| m.t.golem).map(|m| r.cells(m)).collect();
    r.grow("inventor_cells");
    let after: Vec<usize> = r.army.iter().filter(|m| m.t.golem).map(|m| r.cells(m)).collect();
    assert!(before.iter().zip(&after).all(|(b, a)| a == &(b + 1)));
}

/// The classes' rules: the Foundry's leadership holds the army to few golems — a body it cannot hold is refused, the
/// leadership grows with battles won and more with bosses; the swarm takes every body and eats what overflows its
/// limit (workers first, the commonest kind first), the eaten paid out as biomass. The numbers from run.ron.
#[test]
fn leadership_and_the_limit() {
    use sim::data;
    use sim::run::Offer;
    let rules = data::rules();
    // the Inventor: his start army inside his leadership, a Guard past what is left
    let mut r = Run::new(Class::Foundry, 1, 5);
    let start = rules.lead_start["izobretatel"];
    assert_eq!(r.lead_cap(), start);
    assert!(r.lead_used() <= start, "the start army past its own leadership");
    let guard = Offer { key: "strazh".into(), units: vec![data::unit("strazh")], price: 0, find: run::Find::Units };
    assert!(start - r.lead_used() < Run::lead_cost(&guard.units[0]), "the test needs a Guard that does not fit");
    assert!(!r.can_recruit(&guard.units));
    let n = r.army.len();
    assert!(!r.take_find(&guard, None), "a golem past the leadership joined");
    assert_eq!(r.army.len(), n);
    // battles won and a boss
    r.fight = 3;
    assert_eq!(r.lead_cap(), start + 3 * rules.lead_fight);
    r.fight = 5;
    assert_eq!(r.lead_cap(), start + 5 * rules.lead_fight + rules.lead_boss);
    // small frames are a point cheaper
    let small = data::unit("mudrets").smaller();
    assert_eq!(Run::lead_cost(&small) + 1, Run::lead_cost(&data::unit("mudrets")));
    // the swarm: its start army fills the start limit
    let mut s = Run::new(Class::Swarm, 0, 5);
    let start = rules.limit_start["matka"];
    assert_eq!(s.limit(), start);
    assert_eq!(s.points_used(), start, "the Brood Mother's start is not her limit");
    let money = s.money;
    // twelve bodies more: twelve eaten to make room (the youngest), paid as biomass
    let scorpions = Offer { key: "x".into(), units: (0..12).map(|_| data::swarm(data::Caste::Worker, data::Form::Scorpion)).collect(), price: 0, find: run::Find::Units };
    let ants = |r: &Run| r.army.iter().filter(|m| &*m.t.name == "Особь").count();
    let before = ants(&s);
    assert!(s.take_find(&scorpions, None));
    assert_eq!(s.points_used(), start);
    assert_eq!(ants(&s), before - 12, "not the ants eaten");
    assert_eq!(s.money, money + (12 / rules.eaten_per_biomass) as i32);
    // a battle won: the limit grows
    s.fight = 1;
    assert_eq!(s.limit(), start + rules.limit_fight);
}

/// The curve's measure: a class's reference army grows with its budget — Forges for the Foundry (a part of one by
/// health), points of ants for the swarm.
#[test]
fn reference_armies() {
    let f = Run::reference(Class::Foundry, 2.5);
    assert_eq!(f.len(), 3);
    assert!(f.iter().all(|t| &*t.name == "Горн"));
    assert!(f[2].hp < f[0].hp, "the half Forge as strong as a whole one");
    let s = Run::reference(Class::Swarm, 70.0);
    let pts: u32 = s.iter().map(Run::points).sum();
    assert!((70..=72).contains(&pts), "{pts} points for 70");
    assert!(s.iter().any(|t| t.size == 2), "no soldier among them");
}

/// The swarm leaders' run rules: the Hive Mind remembers the kind that killed the most of the swarm and the swarm
/// goes for it first after; the Devourer becomes what it eats; the Plague's enemies come infected as the run goes on.
#[test]
fn leaders_carry_the_run_with_them() {
    use sim::model::{Ability, Trait, KNOWN};
    use sim::run::{BattleResult, DIET_STEP, PANDEMIC_EVERY};
    let won = |foe_kills: Vec<(u8, u32)>, eaten: Vec<u8>| BattleResult { won: true, dead: vec![], kills: 3, foe_kills, eaten, ..Default::default() };
    let lead = |r: &Run| {
        let m = r.army.iter().find(|m| r.is_leader(m)).unwrap();
        r.body(m)
    };
    // the Hive Mind: the crossbowmen killed the most — the swarm remembers the crossbowman
    let mut r = Run::new(Class::Swarm, 1, 5);
    let node = r.path[0].clone();
    let gun = KNOWN.iter().position(|k| *k == "arbaletchik").unwrap() as u8;
    r.after_battle(&node, &won(vec![(0, 2), (gun, 7)], vec![]));
    assert_eq!(r.memory, vec![gun]);
    assert!(lead(&r).has(Trait::Knows { k: gun }));
    // and goes for it first: a soldier with a pikeman and a crossbowman beside it strikes the crossbowman
    let first = |knows: bool| {
        let mut bt = sim::Battle::new(3);
        let mut mind = sim::data::razum();
        if knows {
            mind.traits.push(Trait::Knows { k: gun });
        }
        bt.place(1, mind, 30, 20);
        // the pikeman first: without the memory the soldier strikes whoever stands first
        let s = bt.place(0, sim::data::unit("pikiner"), 10, 12);
        let g = bt.place(0, sim::data::unit("arbaletchik"), 10, 10);
        for u in [g, s] {
            bt.units[u].t.speed = 0;
            bt.units[u].hp = 999;
        }
        let a = bt.place(1, sim::data::soldat(), 11, 11);
        bt.units[a].t.speed = 0;
        bt.step();
        bt.units[g].hp < 999
    };
    assert!(first(true), "the swarm did not go for the kind it remembers");
    assert!(!first(false), "the soldier struck the crossbowman without any memory");
    // the Devourer: five shieldmen eaten — their iron in him: those beside him must strike him first
    let mut r = Run::new(Class::Swarm, 2, 5);
    let node = r.path[0].clone();
    assert!(!lead(&r).has(Trait::Zaslon));
    r.after_battle(&node, &won(vec![], vec![0; DIET_STEP as usize]));
    assert!(lead(&r).has(Trait::Zaslon));
    // the Plague: past a few battles won the enemy comes infected
    let mut r = Run::new(Class::Swarm, 3, 5);
    assert!(!lead(&r).has_ability(|a| matches!(a, Ability::Pandemic { .. })));
    r.stats.won = PANDEMIC_EVERY * 2;
    assert!(lead(&r).has_ability(|a| *a == Ability::Pandemic { n: 2 }));
}

/// From the second battle on, a road in three or so has weather (a storm, an earthquake, the night), and its enemy is
/// fitted under it; the first battle is always under a clear sky.
#[test]
fn some_roads_have_weather() {
    use sim::model::Weather;
    let first = Run::new(Class::Foundry, 0, 3);
    assert!(first.path.iter().all(|n| n.weather == Weather::Clear), "weather on the first battle");
    let (mut with, mut all) = (0, 0);
    let mut kinds = vec![];
    for seed in 0..30 {
        let mut r = Run::new(Class::Swarm, (seed % 4) as usize, seed);
        r.fight = 3;
        r.fork();
        for n in r.path.iter().filter(|n| n.kind.is_battle()) {
            all += 1;
            if n.weather != Weather::Clear {
                with += 1;
                kinds.push(n.weather);
            }
        }
    }
    assert!(with * 5 >= all && with * 2 <= all, "{with} of {all} roads with weather");
    for w in [Weather::Storm, Weather::Quake, Weather::Night] {
        assert!(kinds.contains(&w), "no {w:?} in {with} roads with weather");
    }
}
