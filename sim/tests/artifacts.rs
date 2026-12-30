//! Artifacts (CONCEPT.md, «Артефакты»): sixteen, each with a hidden pair and an awakening — what it did in the
//! run's battles, counted, wakes it stronger.

use sim::battle::{Battle, Cast, Event, OIL};
use sim::data::*;
use sim::model::{Artifact, Pair, Template, Trait};
use sim::run::{BattleResult, Class, Reward, Run};

fn still(mut t: Template) -> Template {
    t.speed = 0;
    t
}

fn with(mut t: Template, x: Trait) -> Template {
    t.traits.push(x);
    t
}

fn relic(bt: &Battle, a: Artifact) -> bool {
    bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Cast { kind: Cast::Relic { a: x }, .. } if *x == a))
}

/// The sixteen fall into eight pairs, each artifact into exactly one.
#[test]
fn every_artifact_has_one_pair() {
    let mut seen = vec![];
    for p in Pair::ALL {
        let (a, b) = p.parts();
        assert_ne!(a, b);
        seen.push(a);
        seen.push(b);
    }
    for a in Artifact::ALL {
        assert_eq!(seen.iter().filter(|&&x| x == a).count(), 1, "{a:?} is not in exactly one pair");
        assert_eq!(a.partner().partner(), a);
        assert!(sim::data::rules().wake.contains_key(a.key()), "{a:?} has no awakening in run.ron");
    }
}

/// What it does in battle is counted; enough of it and it wakes — shown among the spoils, and on the bodies.
#[test]
fn an_artifact_wakes_from_what_it_did() {
    let mut r = Run::new(Class::Foundry, 1, 5);
    r.artifacts.push(Artifact::Kolokol);
    let need = r.wake_need(Artifact::Kolokol);
    assert!(need > 1);
    let node = r.path[0].clone();
    let mut marks = vec![0; Artifact::ALL.len()];
    marks[Artifact::Kolokol.idx()] = need - 1;
    let spoils = r.after_battle(&node, &BattleResult { won: true, marks: marks.clone(), ..Default::default() });
    assert!(!r.awake(Artifact::Kolokol), "awoke short of its count");
    assert!(!spoils.iter().any(|x| matches!(x, Reward::Awoke(_))));
    r.fork();
    let node = r.path[0].clone();
    marks[Artifact::Kolokol.idx()] = 1;
    let spoils = r.after_battle(&node, &BattleResult { won: true, marks, ..Default::default() });
    assert!(r.awake(Artifact::Kolokol), "did not wake at its count");
    assert!(spoils.iter().any(|x| matches!(x, Reward::Awoke(Artifact::Kolokol))), "its awakening not among the spoils");
    let lead = r.army.iter().find(|m| r.is_leader(m)).unwrap();
    assert!(r.body(lead).has(Trait::Awake { a: Artifact::Kolokol }), "the leader's bell not awoken");
    // an artifact not carried counts nothing
    assert_eq!(r.wake_have(Artifact::Grani), 0);
}

/// Awoken, the anvil no longer slows them; the lantern reaches a cell further.
#[test]
fn awoken_artifacts_change_their_habit() {
    let mut gun = orudie();
    let (init, range) = (gun.init, gun.range);
    Artifact::Nakovalnya.apply(&mut gun, false, false);
    assert_eq!(gun.init, 0);
    let mut gun = orudie();
    Artifact::Nakovalnya.apply(&mut gun, false, true);
    assert_eq!(gun.init, init, "the awoken anvil still slows");
    assert!(gun.has(Trait::Awake { a: Artifact::Nakovalnya }));
    let mut gun = orudie();
    Artifact::Fonar.apply(&mut gun, false, true);
    assert_eq!(gun.range, range + 1);
    // the spark: the die twice as big, the bonus less by half the old die
    let mut t = soldat();
    t.die = 6;
    t.bonus = 1;
    Artifact::Iskra.apply(&mut t, false, false);
    assert_eq!((t.die, t.bonus), (12, -2));
    // the leader's artifacts only on the leader
    let mut t = soldat();
    Artifact::Baraban.apply(&mut t, false, false);
    assert!(!t.has(Trait::Drum));
}

/// A pair is known once its halves meet (one carried, the other offered); carried both, every body has its effect.
#[test]
fn a_hidden_pair_is_met_and_made() {
    let mut r = Run::new(Class::Foundry, 0, 9);
    r.artifacts.push(Artifact::Nakovalnya);
    assert!(!r.knows(Pair::Nabat));
    r.meet(Artifact::Grani);
    assert!(!r.knows(Pair::Nabat), "an artifact of another pair revealed it");
    r.meet(Artifact::Kolokol);
    assert!(r.knows(Pair::Nabat), "the bell offered did not reveal the pair");
    assert!(r.pairs().is_empty());
    r.artifacts.push(Artifact::Kolokol);
    assert_eq!(r.pairs(), vec![Pair::Nabat]);
    for m in &r.army {
        assert!(r.body(m).has(Trait::Bond { p: Pair::Nabat }));
    }
}

/// The swarm has no shooters: it is never offered the lantern or the spyglass.
#[test]
fn the_swarm_is_not_offered_shooters_things() {
    let r = Run::new(Class::Swarm, 0, 3);
    let pool = r.artifact_pool();
    assert!(!pool.contains(&Artifact::Fonar) && !pool.contains(&Artifact::Truba));
    assert_eq!(pool.len(), 14);
    assert_eq!(Run::new(Class::Foundry, 0, 3).artifact_pool().len(), 16);
}

/// The drum: an enemy that runs comes over, with the health it had.
#[test]
fn the_drum_turns_the_ones_who_run() {
    let mut bt = Battle::new(4).with_log();
    let mut lead = with(with(still(izobretatel()), Trait::Drum), Trait::Fear { die: 99, radius: 3 });
    lead.hp = 999;
    bt.place(0, lead, 10, 10);
    let wolf = bt.place(1, still(unit("volk")), 12, 10);
    bt.step();
    assert!(!bt.units[wolf].on_field, "the wolf did not run");
    assert!(relic(&bt, Artifact::Baraban), "the drum did not turn it");
    assert!(bt.units.iter().any(|u| u.side == 0 && u.alive && u.t.name == bt.units[wolf].t.name), "no wolf on the drum's side");
    assert!(bt.marks[0][Artifact::Baraban.idx()] > 0);
    // till the battle is over: the defense's wave broken, it walks off (kept, the late waves' turncoats piled up into
    // an army past any limit)
    let turned = bt.units.iter().position(|u| u.side == 0 && u.alive && u.t.name == bt.units[wolf].t.name).unwrap();
    assert!(bt.units[turned].t.has(Trait::Thrall), "the turncoat not marked");
    bt.melt_ghosts();
    assert!(!bt.units[turned].present(), "the turncoat stays past its battle");
}

/// The chain: whoever kills one of the army is chained where it stands.
#[test]
fn the_chain_holds_the_killer() {
    let mut bt = Battle::new(5).with_log();
    let mut weak = with(still(soldat()), Trait::Shackle);
    weak.hp = 1;
    bt.place(0, weak, 10, 10);
    let mut killer = still(strazh());
    killer.die = 40;
    let k = bt.place(1, killer, 11, 10);
    bt.step();
    assert!(relic(&bt, Artifact::Tsep), "the killer not chained");
    assert!(bt.units[k].stuck_until >= 2);
    assert_eq!(bt.marks[0][Artifact::Tsep.idx()], 1);
}

/// The trap: the first enemy to come beside one of the army is caught.
#[test]
fn the_trap_catches_the_first_to_come() {
    let mut bt = Battle::new(6).with_log();
    let lead = bt.place(0, with(still(izobretatel()), Trait::Trap), 6, 10);
    bt.units[lead].hp = 999;
    let guard = bt.place(0, still(strazh()), 14, 10);
    bt.units[guard].hp = 999;
    let wolf = bt.place(1, unit("volk"), 20, 10);
    bt.units[wolf].hp = 999;
    for _ in 0..6 {
        bt.step();
    }
    assert!(relic(&bt, Artifact::Kapkan), "the trap caught no one");
    assert_eq!(bt.marks[0][Artifact::Kapkan.idx()], 1, "a trap not awoken caught twice");
}

/// The tar: the enemy's front stands in it, held fast its first round.
#[test]
fn the_tar_holds_the_front() {
    let mut a = start_izobretatel();
    let lead = a.iter().position(|t| t.has(Trait::Leader)).unwrap();
    a[lead].traits.push(Trait::Tar);
    let mut bt = Battle::new(7).with_log();
    bt.add_armies(&a, &army("start_matka"));
    bt.step();
    assert!(relic(&bt, Artifact::Smola));
    assert!(bt.marks[0][Artifact::Smola.idx()] > 0, "no one held in the tar");
    assert!(bt.ground().contains(&OIL), "no tar poured");
}

/// The censer: the enemy's shots at the army are softened in the first rounds.
#[test]
fn the_censer_softens_the_shots() {
    let mut bt = Battle::new(8);
    let lead = bt.place(0, with(still(izobretatel()), Trait::Censer), 10, 10);
    bt.units[lead].hp = 999;
    let mut gun = still(orudie());
    gun.range = 30;
    bt.place(1, gun, 30, 10);
    for _ in 0..3 {
        bt.step();
    }
    assert!(bt.marks[0][Artifact::Kadilo.idx()] > 0, "no shot softened");
}

/// The mirror: one with none of its own beside it strikes double; the glint (the mirror and the spyglass) blinds
/// the enemy's shooters as the battle begins.
#[test]
fn the_mirror_and_the_glint() {
    let mut bt = Battle::new(9).with_log();
    let lone = bt.place(0, with(still(strazh()), Trait::Lone), 10, 10);
    bt.units[lone].hp = 999;
    let foe = bt.place(1, still(strazh()), 11, 10);
    bt.units[foe].hp = 999;
    bt.step();
    assert!(bt.marks[0][Artifact::Zerkalo.idx()] > 0, "the lone one did not strike double");
    let mut bt = Battle::new(9).with_log();
    bt.place(0, with(still(strazh()), Trait::Bond { p: Pair::Blik }), 10, 10);
    let mut gun = still(orudie());
    gun.range = 30;
    let g = bt.place(1, gun, 30, 10);
    bt.step();
    assert!(bt.units[g].blind_until >= 2, "the enemy's gun not blinded");
}
