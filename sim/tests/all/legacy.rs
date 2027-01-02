//! Наследие (docs/DEFENSE.md): what a defense leaves to the next of its leader — the swarm's strain, the Foundry's
//! blueprint — and the next begun with it.

use sim::data;
use sim::defense::Defense;
use sim::run::Class;

/// The swarm leaves the mutation it took first (never a graft); the next defense of its leader is born with it, at the
/// first level; another leader's mutation does not go on.
#[test]
fn the_swarm_leaves_a_strain() {
    let mut d = Defense::start_on(Class::Swarm, 0, 3, 0, "");
    assert_eq!(d.legacy(), None, "a legacy with no mutation taken");
    let key = d.run.leader_key().to_string();
    let pool: Vec<_> = data::pool(&key).filter(|m| m.on.is_none()).collect();
    assert!(pool.len() >= 2);
    assert!(d.run.mutate(&pool[0].key) && d.run.mutate(&pool[1].key) && d.run.mutate(&pool[1].key));
    assert_eq!(d.legacy().as_deref(), Some(pool[0].key.as_str()), "not the first mutation taken");
    let mut next = Defense::start_on(Class::Swarm, 0, 4, 0, "");
    assert!(next.inherit(&pool[0].key));
    assert_eq!(next.run.mutations, vec![(pool[0].key.clone(), 1)]);
    // the Hive Mind's own pool: not the Brood Mother's
    let other = data::pool(Class::Swarm.leader_keys()[1]).find(|m| m.leader != key && m.on.is_none()).expect("another pool");
    let mut third = Defense::start_on(Class::Swarm, 0, 5, 0, "");
    assert!(!third.inherit(&other.key) && third.run.mutations.is_empty(), "another leader's strain went on");
}

/// The Foundry leaves the blueprint of its best module (the highest level), never a core or a leader's own; the next
/// defense's leader golem carries it at the first level.
#[test]
fn the_foundry_leaves_a_blueprint() {
    let mut d = Defense::start_on(Class::Foundry, 0, 3, 0, "");
    let plain: Vec<_> = data::finds().modules.iter().filter(|f| !f.core && f.leader.is_none()).collect();
    let golem = (0..d.run.army.len()).find(|&i| d.run.army[i].t.golem && d.run.is_leader(&d.run.army[i])).expect("a leader golem");
    let fits: Vec<_> = plain.iter().filter(|f| d.run.fits(golem, &f.key)).take(2).collect();
    assert_eq!(fits.len(), 2, "two modules fit the leader");
    d.run.put_find(golem, &fits[0].key, 1);
    d.run.put_find(golem, &fits[1].key, 2);
    assert_eq!(d.legacy().as_deref(), Some(fits[1].key.as_str()), "not the best module");
    let mut next = Defense::start_on(Class::Foundry, 0, 4, 0, "");
    let before = next.run.army[golem].mods.len();
    assert!(next.inherit(&fits[1].key));
    let m = &next.run.army[golem];
    assert_eq!(m.mods.len(), before + 1);
    let j = m.mods.iter().position(|k| k == &fits[1].key).expect("the blueprint not on the leader");
    assert_eq!(m.level(j), 1);
}
