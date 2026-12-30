//! What the run carries into the defense (CONCEPT.md, «Жар», «Открытия»): the burdens of Heat; what is shut is
//! never offered.

use sim::data;
use sim::run::{Burden, Class, Find, Run, HEAT};

#[test]
fn heat_puts_its_burdens_on() {
    // dear: the trader a tenth dearer
    let dear = Run::start(Class::Swarm, 0, 5, HEAT.iter().position(|&x| x == Burden::Dear).unwrap() as u8 + 1, vec![]);
    assert_eq!(Run::new(Class::Swarm, 0, 5).price(20), 20);
    assert_eq!(dear.price(20), 20 * data::defense().heat.dear as i32 / 10);
    // lean: less leadership, a smaller limit
    assert_eq!(Run::start(Class::Foundry, 1, 5, 8, vec![]).lead_cap() + 2, Run::new(Class::Foundry, 1, 5).lead_cap());
    assert_eq!(Run::start(Class::Swarm, 1, 5, 8, vec![]).limit() + 10, Run::new(Class::Swarm, 1, 5).limit());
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
