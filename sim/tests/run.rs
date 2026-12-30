//! The run the defense carries: the leader's growth, the modules' levels, moves and melts, leadership and the limit,
//! the reference armies, what the leaders take from the waves they fight.

use sim::run::{self, Class, Run};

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
    let gun = KNOWN.iter().position(|k| *k == "arbaletchik").unwrap() as u8;
    r.after_wave(&won(vec![(0, 2), (gun, 7)], vec![]));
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
    assert!(!lead(&r).has(Trait::Zaslon));
    r.after_wave(&won(vec![], vec![0; DIET_STEP as usize]));
    assert!(lead(&r).has(Trait::Zaslon));
    // the Plague: past a few battles won the enemy comes infected
    let mut r = Run::new(Class::Swarm, 3, 5);
    assert!(!lead(&r).has_ability(|a| matches!(a, Ability::Pandemic { .. })));
    r.stats.won = PANDEMIC_EVERY * 2;
    assert!(lead(&r).has_ability(|a| *a == Ability::Pandemic { n: 2 }));
}
