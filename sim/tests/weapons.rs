//! The Foundry's weapons (finds.ron: limb mounts that fire besides the blow, guns, melee weapons) and the swarm's
//! grafts (привои: each grows on a mutation and gives it a new trick) — each does what its words say.

use sim::battle::{Battle, Cast, Event};
use sim::data::*;
use sim::model::{Ability, Dmg, Template, Trait};
use sim::run::{Class, Member, Run};

fn still(mut t: Template) -> Template {
    t.speed = 0;
    t
}

fn with(mut t: Template, x: Trait) -> Template {
    t.traits.push(x);
    t
}

fn armed(mut t: Template, a: Ability) -> Template {
    t.abilities.push(a);
    t
}

fn log(bt: &Battle) -> &Vec<Event> {
    bt.log.as_ref().unwrap()
}

fn hits_by(bt: &Battle, a: usize) -> usize {
    log(bt).iter().filter(|e| matches!(e, Event::Hit { a: x, .. } if *x == a)).count()
}

fn cast(bt: &Battle, u: usize, kind: Cast) -> Option<usize> {
    log(bt).iter().find_map(|e| match e {
        Event::Cast { u: x, kind: k, t } if *x == u && *k == kind => Some(*t),
        _ => None,
    })
}

/// Плечевая турель: its shot goes off before anyone strikes in the round, and the golem still strikes with its own
/// weapon.
#[test]
fn the_turret_fires_first_and_besides_the_blow() {
    let mut bt = Battle::new(1).with_log();
    let g = bt.place(0, armed(still(strazh()), Ability::Turret { die: 4, range: 4 }), 10, 10);
    let p = bt.place(1, still(unit("pikiner")), 13, 10);
    bt.step();
    let ev = log(&bt);
    let shot = ev.iter().position(|e| matches!(e, Event::Cast { u, kind: Cast::Turret, .. } if *u == g)).expect("the turret did not fire");
    let first_blow = ev.iter().position(|e| matches!(e, Event::Hit { a, .. } if *a == p || *a == g));
    assert!(first_blow.is_none_or(|b| b > shot), "someone struck before the turret");
    assert!(hits_by(&bt, g) >= 2 || !bt.units[p].alive, "the turret's shot took the place of the golem's blow");
}

/// Клешня: it grabs the one beside it that strikes hardest (if smaller) and holds it till the next grab — while held,
/// that one strikes no blow and walks nowhere.
#[test]
fn the_claw_holds_the_one_that_strikes_hardest() {
    let mut bt = Battle::new(2).with_log();
    let mut gd = armed(still(strazh()), Ability::Claw { every: 3 });
    gd.die = 1; // a feeble blow: the held ones live on
    gd.bonus = -9;
    let g = bt.place(0, gd, 10, 10);
    let tough = |mut t: Template| {
        t.hp = 900;
        still(t)
    };
    let weak = bt.place(1, tough(unit("shchitonosets")), 13, 10);
    let strong = bt.place(1, tough(unit("pikiner")), 13, 12);
    for _ in 0..3 {
        bt.step();
    }
    assert_eq!(cast(&bt, g, Cast::Claw), Some(strong), "the claw took the weaker one");
    let struck = hits_by(&bt, strong);
    for _ in 0..2 {
        bt.step(); // rounds 4–5: held, not grabbed anew
    }
    assert_eq!(hits_by(&bt, strong), struck, "the held one struck from the claw");
    assert!(hits_by(&bt, weak) > 0);
    assert!(bt.units[strong].stuck_until >= 5, "the held one can walk");
}

/// Ракетный короб: the rocket goes into the thickest of the enemy and burns all round where it lands.
#[test]
fn the_rockets_go_into_the_thickest() {
    let mut bt = Battle::new(3).with_log();
    let g = bt.place(0, armed(still(strazh()), Ability::Rockets { every: 1, die: 6, bonus: 0, range: 6 }), 4, 10);
    bt.place(1, still(unit("pikiner")), 9, 4);
    let crowd = [bt.place(1, still(unit("pikiner")), 10, 13), bt.place(1, still(unit("pikiner")), 11, 13), bt.place(1, still(unit("pikiner")), 10, 14)];
    bt.step();
    let t = cast(&bt, g, Cast::Rockets).expect("no rocket");
    assert!(crowd.contains(&t), "the rocket went at the lone one");
    let burnt = crowd.iter().filter(|&&c| log(&bt).iter().any(|e| matches!(e, Event::Hit { a, t, .. } if *a == g && *t == c))).count();
    assert!(burnt >= 2, "the rocket hit {burnt} of the crowd");
}

/// A limb mount works besides the blow whatever else the golem does: a throw that takes the blow's place (Отец
/// колосса's) does not take the rocket's round too.
#[test]
fn a_mount_fires_beside_a_throw() {
    let mut bt = Battle::new(3).with_log();
    let mut father = still(strazh());
    father.abilities = vec![Ability::Hurl { every: 1, range: 6 }, Ability::Rockets { every: 1, die: 6, bonus: 0, range: 6 }];
    let g = bt.place(0, father, 4, 10);
    for (x, y) in [(10, 13), (11, 13), (10, 14)] {
        bt.place(1, still(unit("pikiner")), x, y);
    }
    bt.place(1, still(unit("pikiner")), 5, 13);
    bt.step();
    assert!(cast(&bt, g, Cast::Hurl).is_some(), "no throw: the test shows nothing");
    assert!(cast(&bt, g, Cast::Rockets).is_some(), "the throw took the rocket's round");
}

/// Многоствольник: one shot in its first round of fire, two in the second, three from the third on.
#[test]
fn the_gatling_spins_up() {
    let mut bt = Battle::new(4).with_log();
    let o = bt.place(0, with(still(orudie()), Trait::Gatling), 10, 10);
    bt.place(1, still(strazh()), 14, 10);
    let mut per_round = vec![];
    for _ in 0..4 {
        let before = hits_by(&bt, o);
        bt.step();
        per_round.push(hits_by(&bt, o) - before);
    }
    assert_eq!(per_round, vec![1, 2, 3, 3]);
}

/// Гарпун: it drags onto itself the one within reach that strikes hardest, not the nearest, and strikes it there.
#[test]
fn the_harpoon_drags_the_hardest_hitter() {
    let mut bt = Battle::new(5).with_log();
    let g = bt.place(0, armed(still(strazh()), Ability::Harpoon { every: 1, range: 5 }), 10, 10);
    bt.place(1, still(unit("shchitonosets")), 13, 10);
    let near = bt.place(1, still(unit("pikiner")), 13, 14);
    let bow = bt.place(1, still(unit("arbaletchik")), 16, 11);
    bt.step();
    assert_eq!(cast(&bt, g, Cast::Harpoon), Some(bow), "the harpoon went at the nearest, not the hardest hitter");
    assert_eq!(bt.dist(g, bow), 1, "the crossbowman is not at the Guard's side");
    assert!(bt.dist(g, near) > 1);
    assert!(log(&bt).iter().any(|e| matches!(e, Event::Hit { a, t, .. } if *a == g && *t == bow)), "dragged, not struck");
}

/// Пневмомолот: what the fallen one did not need goes on into the enemy behind it.
#[test]
fn the_piledriver_goes_through() {
    let mut bt = Battle::new(7).with_log();
    let mut gd = armed(still(strazh()), Ability::Piledriver { every: 1 });
    gd.bonus = 30; // the first one falls with plenty to spare
    let g = bt.place(0, gd, 10, 10);
    let front = bt.place(1, still(unit("volk")), 13, 10);
    let behind = bt.place(1, still(unit("volk")), 14, 10);
    bt.step();
    assert_eq!(cast(&bt, g, Cast::Piledriver), Some(front));
    assert!(log(&bt).iter().any(|e| matches!(e, Event::Hit { a, t, .. } if *a == g && *t == behind)), "the blow stopped at the first");
}

/// Цепная пила: it bites from the first blow, 3 deeper with every blow in a row at the same one, up to 9.
#[test]
fn the_saw_bites_deeper() {
    let mut bt = Battle::new(6);
    let mut saw = with(still(strazh()), Trait::Saw);
    saw.dmg = Dmg::Slash;
    let g = bt.place(0, saw, 10, 10);
    bt.place(1, still(strazh()), 13, 10);
    let mut depth = vec![];
    for _ in 0..5 {
        bt.step();
        depth.push(bt.units[g].bite);
    }
    assert_eq!(depth, vec![3, 6, 9, 9, 9]);
}

/// Пневмомолот: the pile-drive strikes three times as hard, stuns and knocks the one struck back.
#[test]
fn the_piledriver_stuns_and_knocks_back() {
    let mut bt = Battle::new(7).with_log();
    let g = bt.place(0, armed(still(strazh()), Ability::Piledriver { every: 1 }), 10, 10);
    let k = bt.place(1, still(unit("kurgannik")), 13, 10);
    bt.step();
    assert_eq!(cast(&bt, g, Cast::Piledriver), Some(k));
    let knocked = log(&bt).iter().any(|e| matches!(e, Event::Knockback { t } if *t == k));
    assert!(knocked || !bt.units[k].alive, "the barrow-wight was not knocked back");
}

/// Коса-маятник: one swing in an arc — its target and the two beside it nearest the target, not the whole ring.
#[test]
fn the_scythe_sweeps_an_arc() {
    let mut bt = Battle::new(8).with_log();
    let mut sc = with(still(strazh()), Trait::Sweep);
    sc.init = 0;
    let g = bt.place(0, sc, 10, 10);
    for y in [9, 11, 13] {
        bt.place(1, still(unit("shchitonosets")), 13, y);
    }
    bt.step();
    assert!(hits_by(&bt, g) >= 3, "the scythe struck {} of three", hits_by(&bt, g));
    // a ring of five round it: one swing reaches three of them
    let mut bt = Battle::new(8).with_log();
    let mut sc = with(still(strazh()), Trait::Sweep);
    sc.init = 0;
    let g = bt.place(0, sc, 10, 10);
    for (x, y) in [(13, 9), (13, 11), (13, 13), (9, 13), (9, 8)] {
        bt.place(1, still(unit("shchitonosets")), x, y);
    }
    bt.step();
    let struck: std::collections::BTreeSet<usize> =
        log(&bt).iter().filter_map(|e| match e { Event::Hit { a, t, .. } if *a == g => Some(*t), _ => None }).collect();
    assert_eq!(struck.len(), 1 + sim::battle::SWEEP_ARC, "the scythe's arc struck {struck:?}");
}

/// The weapons are finds: on the frames they are made for, and with words to tell what they do.
#[test]
fn the_weapons_go_on_their_frames() {
    let mut run = Run::new(Class::Foundry, 0, 1);
    for (id, t) in [(900, orudie()), (901, strazh())] {
        run.army.push(Member { id, t, broken: false, mods: vec![], levels: vec![], core: String::new() });
    }
    let gun = run.army.iter().position(|m| &*m.t.name == "Орудие").unwrap();
    let guard = run.army.iter().position(|m| &*m.t.name == "Страж").unwrap();
    assert!(run.fits(gun, "gatling") && !run.fits(guard, "gatling"));
    assert!(run.fits(guard, "chainsaw") && !run.fits(gun, "chainsaw"));
    assert!(run.fits(gun, "turret") && run.fits(guard, "turret"), "a limb mount goes on any frame");
    let mut m = run.army[guard].clone();
    m.mods = vec!["scythe".into()];
    let body = run.body(&m);
    assert!(body.has(Trait::Sweep) && body.dmg == Dmg::Slash && body.init == 0);
}

// ---------------------------------------------------------------- the grafts

/// A graft is offered only once the swarm has its mutation, one graft to a mutation; digesting the mutation takes
/// its graft too.
#[test]
fn a_graft_grows_only_on_its_mutation() {
    let mut run = Run::new(Class::Swarm, 0, 3);
    let open = |r: &Run| r.mutations_open().iter().map(|m| m.key.clone()).collect::<Vec<_>>();
    assert!(!open(&run).contains(&"g_silk".to_string()));
    assert!(!run.mutate("g_silk"), "a graft took without its mutation");
    assert!(run.mutate("m_spinner"));
    assert!(open(&run).contains(&"g_silk".to_string()));
    assert!(run.mutate("g_silk"));
    assert!(!open(&run).contains(&"g_silk".to_string()), "the graft is offered again");
    assert_eq!(run.graft_on("m_spinner").map(|g| g.key.as_str()), Some("g_silk"));
    let mut shop = run.shop();
    let before = run.money;
    assert!(run.digest(&mut shop, "m_spinner"));
    assert_eq!(run.mutation_level("g_silk"), 0, "the graft stayed without its mutation");
    assert_eq!(run.money - before, 2 * sim::run::DIGEST);
}

/// Ядовитый шёлк: an enemy caught in the swarm's web is poisoned.
#[test]
fn venom_silk_poisons_the_caught() {
    let mut bt = Battle::new(9).with_log();
    let mut spinner = with(with(still(osob()), Trait::Spinner), Trait::VenomSilk);
    spinner.hp = 99;
    bt.place(0, spinner, 10, 10);
    let p = bt.place(1, still(unit("pikiner")), 11, 10);
    bt.step(); // the spinner webs the pikeman in round 1; the poison comes at the round's end
    assert!(bt.units[p].poison > 0, "the caught one is not poisoned");
}

/// Немота: the psi bolt goes at the one within reach that strikes hardest, not the nearest, and silences it.
#[test]
fn hush_silences_the_hardest_hitter() {
    let mut bt = Battle::new(10).with_log();
    let mut b = still(osob());
    b.abilities.push(Ability::Bolt { every: 1, die: 3, bonus: 0, dmg: Dmg::Shock, range: 3 });
    b.traits.extend([Trait::PsiBolt, Trait::Hush]);
    b.hp = 99;
    let me = bt.place(0, b, 10, 10);
    bt.place(1, still(unit("shchitonosets")), 12, 10);
    let pike = bt.place(1, still(unit("pikiner")), 11, 13);
    bt.step();
    assert_eq!(cast(&bt, me, Cast::Bolt), Some(pike), "the thought went at the nearest, not the hardest hitter");
    assert!(bt.units[pike].silenced_until >= 2 || !bt.units[pike].alive, "the pikeman is not silenced");
}

/// Лопающийся мираж: a ghost of the swarm's mirage struck bursts, stunning the enemies beside it — the ghosts the
/// battle makes from the bodies carry the graft.
#[test]
fn a_ghost_bursts() {
    let stuns = |keys: &[&str]| {
        let mut r = Run::new(Class::Swarm, 1, 1);
        for k in keys {
            assert!(r.mutate(k));
        }
        let me = r.fighters().0;
        let enemy = Run::new(Class::Swarm, 1, 500).enemy_of(sim::run::Kind::Fight, 100.0).0;
        (0..4)
            .map(|s| {
                let mut bt = Battle::new(9000 + s).with_log();
                bt.add_armies(&me, &enemy);
                bt.run();
                log(&bt).iter().filter(|e| matches!(e, Event::Stun { .. })).count()
            })
            .sum::<usize>()
    };
    let (plain, popping) = (stuns(&["m_mirage"]), stuns(&["m_mirage", "g_pop"]));
    assert!(popping > plain + 4, "the ghosts did not burst: {plain} stuns without the graft, {popping} with");
}

/// Месть выводка: the larva a fallen body lets out hatches beside its killer — here, among the crossbowmen.
#[test]
fn the_brood_avenges_at_the_killer() {
    let mut bt = Battle::new(12).with_log();
    let body = || {
        let mut b = with(with(still(osob()), Trait::Viviparous), Trait::Avenge);
        b.hp = 1;
        b
    };
    for y in [6, 10, 14] {
        bt.place(0, body(), 10, y);
    }
    bt.place(0, still(strazh()), 2, 25);
    let bows: Vec<usize> = [6, 10, 14].iter().map(|&y| bt.place(1, still(unit("arbaletchik")), 15, y)).collect();
    for _ in 0..3 {
        bt.step();
    }
    let larva = bt.units.iter().position(|u| &*u.t.name == "Личинка").expect("no larva");
    assert!(bows.iter().any(|&b| bt.dist(larva, b) <= 2), "the larva hatched where the body fell, not at its killer");
}

/// Споровый ветер: the spores reach an enemy two cells off.
#[test]
fn the_spore_wind_carries() {
    let mut bt = Battle::new(13).with_log();
    let mut b = with(with(still(osob()), Trait::Spores), Trait::SporeWind);
    b.hp = 1;
    bt.place(0, b, 10, 10);
    bt.place(0, still(strazh()), 2, 25);
    bt.place(1, still(unit("pikiner")), 11, 10);
    let far = bt.place(1, still(unit("pikiner")), 8, 12);
    bt.step();
    assert_eq!(bt.units[far].infected, Some(0), "the spores did not reach two cells");
}

/// Чумной костяк: a body risen again infects whom it bites.
#[test]
fn the_risen_infect() {
    let mut bt = Battle::new(14).with_log();
    let mut b = with(with(still(osob()), Trait::Husk), Trait::PlagueMarrow);
    b.die = 10;
    b.bonus = 6;
    b.hp = 99;
    bt.place(0, b, 10, 10);
    let p = bt.place(1, still(unit("pikiner")), 11, 10);
    bt.step();
    assert_eq!(bt.units[p].infected, Some(0), "the risen one's bite did not infect");
}

/// Ненасытность: what the leeches bring the Devourer at full health makes him a meal.
#[test]
fn gluttony_makes_a_meal() {
    let mut bt = Battle::new(15).with_log();
    let dv = bt.place(0, still(pozhiratel()), 2, 2);
    let big = bt.place(1, still(unit("khozyain")), 14, 10);
    let leech = || {
        let mut b = with(with(osob(), Trait::Leech), Trait::Gluttony);
        b.die = 10;
        b.bonus = 6;
        b.hp = 99;
        b
    };
    for y in 8..14 {
        for x in [13, 18] {
            bt.place(0, leech(), x, y);
        }
    }
    for _ in 0..3 {
        bt.step();
    }
    assert!(bt.units[dv].meals >= 1, "the leeches' surplus fed him nothing");
    let _ = big;
}

/// Жвалы вожака: the graft goes onto the Devourer, not onto the swarm.
#[test]
fn the_leaders_jaws_are_his() {
    let mut run = Run::new(Class::Swarm, 2, 5);
    assert!(run.mutate("evo_formic") && run.mutate("g_jaws"));
    let lead = run.army.iter().find(|m| run.is_leader(m)).unwrap().clone();
    let body = run.army.iter().find(|m| !run.is_leader(m)).unwrap().clone();
    let (l, b) = (run.body(&lead), run.body(&body));
    assert!(l.dmg == Dmg::Acid && l.has(Trait::Splash), "the Devourer has not the jaws");
    assert!(!b.has(Trait::Splash), "the swarm has the leader's graft");
}

/// Раскалённая броня: the first to strike it close in a round catches fire — one a round, not every striker.
#[test]
fn hot_armor_sets_one_striker_a_round_alight() {
    let mut bt = Battle::new(3).with_log();
    let mut gd = with(still(strazh()), Trait::HotArmor);
    gd.die = 1;
    gd.bonus = -9; // a feeble blow: the strikers live on
    bt.place(0, gd, 10, 10);
    let mut foe = still(unit("pikiner"));
    foe.hp = 900;
    let a = bt.place(1, foe.clone(), 13, 10);
    let b = bt.place(1, foe, 13, 12);
    bt.step();
    assert!(hits_by(&bt, a) >= 1 && hits_by(&bt, b) >= 1, "both did not strike the golem");
    let burning = [a, b].iter().filter(|&&k| bt.units[k].burn > 0).count();
    assert_eq!(burning, 1, "the hot armor set {burning} strikers alight in one round");
}
