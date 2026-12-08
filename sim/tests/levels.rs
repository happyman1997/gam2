//! Each level of a swarm mutation is a new trick, not a bigger number (CONCEPT.md, «Рой — масса и мутации»): taken
//! again, a mutation changes how the battle goes, not only by how much.

use sim::battle::Battle;
use sim::data::*;
use sim::model::Template;

/// A swarm of a leader with one mutation at `lv`.
fn swarm_with(key: &str, lv: u8) -> Vec<Template> {
    let m = mutation(key).unwrap();
    let mut body = osob();
    m.apply(&mut body, lv);
    let mut army = vec![unit(&m.leader)];
    army.extend((0..90).map(|_| body.clone()));
    army
}

/// The enemies: lines of every kind of fighter — shields, shooters, casters, a mender, the big ones; a crowd of men; the
/// Maniac's start, whose Sage and Gun carry casts of their own (a puppet keeps them only at Своё оружие).
fn enemies() -> Vec<Vec<Template>> {
    let mut a = start_zodchiy();
    a.extend([strazh(), mudrets(), orudie(), orudie(), gorn(), mekhanik(), otets_kolossa()]);
    let b = vec![strazh(), strazh(), gorn(), gorn(), orudie(), mudrets(), mekhanik()];
    vec![a, b, many(voin(), 16), start_manyak()]
}

fn log(a: &[Template], b: &[Template], seed: u64) -> String {
    let mut bt = Battle::new(seed).with_log();
    bt.add_armies(a, b);
    bt.run();
    format!("{:?}", bt.log.unwrap())
}

#[test]
fn every_level_of_every_mutation_changes_the_battle() {
    for m in &finds().mutations {
        for lv in 2..=m.max() {
            let (before, after) = (swarm_with(&m.key, lv - 1), swarm_with(&m.key, lv));
            let changed = enemies().iter().any(|e| (0..6).any(|seed| log(e, &before, seed) != log(e, &after, seed)));
            assert!(changed, "{} at level {lv} changes nothing", m.key);
        }
    }
}
