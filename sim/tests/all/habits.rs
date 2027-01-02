//! Not numbers but habits (CONCEPT.md, «Повадки вместо цифр»): what used to be +armor, +health, +damage is now a way
//! of fighting — and each one changes the battle.

use sim::battle::{Battle, Event};
use sim::data::*;
use sim::model::{Template, Trait};

fn still(mut t: Template) -> Template {
    t.speed = 0;
    t
}

fn with(mut t: Template, x: Trait) -> Template {
    t.traits.push(x);
    t
}

/// Every habit, given to one side, changes how a battle goes (its log is not the same as without it).
#[test]
fn every_habit_does_something() {
    use Trait::*;
    // the Foundry's (on golems against a swarm) and the swarm's (on bugs against golems)
    let foundry = [
        TowerShield,
        Pierce,
        Sparks,
        Torch,
        Banner,
        Chalice,
        Crush,
        Bell,
        LoadedDice,
        Hourglass,
        Flare,
        ShedPlates,
        Chain,
        Whirl,
        Rubble,
        Lob,
        Shockwave,
        Regen,
    ];
    // (Отрыжка: its own test below — the Devourer seldom digests a whole meal in a battle of starts)
    // (Носители: their own test below — with the Plague standing, the infection runs anyway)
    let swarm_ = [
        Reach, Splash, Ricochet, Bulwark, Escort, Rally, MindWard, AcidBlood, PlagueBlood, Cocoon, Ambush, Ripen, Heirs, Foundlings, DeathCry,
        Muddle, PsiWard, Tribute, Sacrifice, Stomach, Pack, Rot, Rust, Spores, Undying, Leech, Bodyguard,
    ];
    let golems = || {
        let mut a = start_zodchiy();
        a.extend([strazh(), mudrets(), orudie(), gorn(), otets_kolossa(), izobretatel(), manyak()]);
        a
    };
    let bugs = || {
        // a mixed swarm (the Mother's old start: forms side by side, so a habit of one meets the others)
        let mut b = vec![matka()];
        for (c, f, n) in [
            (Caste::Worker, Form::Ant, 40),
            (Caste::Worker, Form::Wasp, 11),
            (Caste::Worker, Form::Scorpion, 10),
            (Caste::Soldier, Form::Ant, 6),
            (Caste::Soldier, Form::Beetle, 3),
            (Caste::Soldier, Form::Isopod, 4),
        ] {
            b.extend((0..n).map(|_| swarm(c, f)));
        }
        b.extend([pozhiratel(), razum(), kukushka()]);
        b.extend((0..6).map(|_| swarm(Caste::Soldier, Form::Beetle)));
        b.extend((0..6).map(|_| swarm(Caste::Worker, Form::Scorpion)));
        b.extend((0..12).map(|_| swarm(Caste::Worker, Form::Barrel)));
        b.extend((0..6).map(|_| swarm(Caste::Worker, Form::Spitter)));
        b.extend((0..6).map(|_| swarm(Caste::Soldier, Form::Isopod)));
        b
    };
    let log = |a: &[Template], b: &[Template], seed: u64| {
        let mut bt = Battle::new(seed).with_log();
        bt.add_armies(a, b);
        bt.run();
        format!("{:?}", bt.log.unwrap())
    };
    for x in foundry {
        let plain = golems();
        let given: Vec<Template> = plain.iter().cloned().map(|t| with(t, x)).collect();
        let changed = (0..8).any(|seed| log(&plain, &bugs(), seed) != log(&given, &bugs(), seed));
        assert!(changed, "{x:?} on the golems changed nothing");
    }
    for x in swarm_ {
        let plain = bugs();
        let given: Vec<Template> = plain.iter().cloned().map(|t| with(t, x)).collect();
        let changed = (0..8).any(|seed| log(&golems(), &plain, seed) != log(&golems(), &given, seed));
        assert!(changed, "{x:?} on the swarm changed nothing");
    }
}

#[test]
fn a_tower_shield_covers_the_one_behind_it() {
    let mut bt = Battle::new(1);
    let mut gun = still(orudie());
    gun.range = 30;
    bt.place(1, gun, 30, 10);
    let guard = bt.place(0, with(still(strazh()), Trait::TowerShield), 10, 9);
    let sage = bt.place(0, still(mudrets()), 8, 10);
    bt.units[guard].hp = 999;
    bt.units[sage].hp = 999;
    for _ in 0..4 {
        bt.step();
    }
    assert_eq!(bt.units[sage].hp, 999, "the Gun shot the Sage behind the tower shield");
    assert!(bt.units[guard].hp < 999, "the Gun shot no one");
}

#[test]
fn the_hourglass_turns_time_back_once() {
    let mut bt = Battle::new(2).with_log();
    // unstoppable: the crushing blow does not throw it out of reach
    let a = bt.place(1, with(with(still(soldat()), Trait::Hourglass), Trait::Unstoppable), 14, 10);
    let mut heavy = still(strazh());
    heavy.die = 80;
    heavy.dmg = sim::model::Dmg::Blunt;
    bt.place(0, heavy, 11, 9);
    bt.step();
    assert!(bt.units[a].alive, "the hourglass did not turn its time back");
    assert!(bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Rewind { .. })));
    bt.step();
    bt.step();
    assert!(!bt.units[a].alive, "it turned its time back twice");
}

#[test]
fn the_banner_rises_when_half_the_army_is_down() {
    let mut risen = false;
    for seed in 0..6 {
        let mut a = start_zodchiy();
        let lead = a.iter().position(|t| t.has(Trait::Leader)).unwrap();
        a[lead].traits.push(Trait::Banner);
        let mut bt = Battle::new(seed).with_log();
        bt.add_armies(&a, &army("start_matka"));
        bt.run();
        risen |= bt.log.unwrap().iter().any(|e| matches!(e, Event::Banner { .. }));
    }
    assert!(risen, "the banner never rose");
}

#[test]
fn the_bell_stuns_the_enemies_round_it() {
    let mut bt = Battle::new(3).with_log();
    let b = bt.place(0, with(still(izobretatel()), Trait::Bell), 10, 10);
    bt.units[b].hp = 999;
    for k in 0..3 {
        let a = bt.place(1, still(soldat()), 12, 9 + k);
        bt.units[a].hp = 999;
    }
    for _ in 0..4 {
        bt.step();
    }
    assert!(bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Bell { .. })), "the bell never rang");
}

#[test]
fn the_mother_is_shielded_by_her_own() {
    let mut bt = Battle::new(4);
    let m = bt.place(1, with(still(matka()), Trait::Escort), 20, 10);
    let guardling = bt.place(1, still(soldat()), 19, 13);
    bt.units[guardling].hp = 999;
    bt.units[guardling].t.hp = 999;
    bt.place(0, still(strazh()), 17, 10);
    let full = bt.units[m].hp;
    for _ in 0..3 {
        bt.step();
    }
    assert_eq!(bt.units[m].hp, full, "a blow got through to the Mother past her living shield");
    assert!(bt.units[guardling].hp < 999, "the body beside her took nothing");
}

#[test]
fn the_devourer_belches_acid_over_them() {
    let mut bt = Battle::new(5).with_log();
    let d = bt.place(1, with(still(pozhiratel()), Trait::Belch), 10, 10);
    bt.units[d].hp = 999;
    let mason = bt.place(0, still(kamenshchik()), 9, 10);
    bt.units[mason].hp = 999;
    // two cells off: out of his bite, in the belch's reach
    let g = bt.place(0, still(strazh()), 13, 12);
    bt.units[g].hp = 999;
    for _ in 0..4 {
        bt.step();
        if bt.units[mason].inside.is_some() {
            bt.units[mason].hp = 1; // as good as digested
            break;
        }
    }
    for _ in 0..2 {
        bt.step();
    }
    assert!(bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Hit { a, t, .. } if *a == d && *t == g)), "no belch reached the Guard");
}

#[test]
fn the_plague_s_carriers_spread_it_without_her() {
    // an infected golem among golems, no Plague: without carriers it stays one
    let spread = |carriers: bool| {
        let mut n = 0;
        for seed in 0..10 {
            let mut bt = Battle::new(seed);
            let mut bug = still(osob());
            if carriers {
                bug.traits.push(Trait::Carriers);
            }
            bt.place(1, bug, 30, 2);
            let mut first = None;
            for y in [8, 10, 12, 14] {
                let g = bt.place(0, still(strazh()), 8, y);
                bt.units[g].hp = 999;
                first.get_or_insert(g);
            }
            bt.units[first.unwrap()].infected = Some(1);
            for _ in 0..6 {
                bt.step();
            }
            n += bt.units.iter().filter(|u| u.side == 0 && u.infected == Some(1)).count();
        }
        n
    };
    assert!(spread(true) > spread(false), "the carriers spread nothing: {} with, {} without", spread(true), spread(false));
}

#[test]
fn the_mother_s_foundlings_hatch_behind_the_enemy() {
    // two larvae behind the enemy's lines; at the second level those beside them stunned, at the third adult bodies
    for lv in 1..=3 {
        let mut bt = Battle::new(3).with_log();
        let mut bug = still(osob());
        bug.traits.extend((0..lv).map(|_| Trait::Foundlings));
        bt.place(1, bug, 40, 10);
        for y in [6, 10, 14] {
            bt.place(0, still(strazh()), 4, y);
        }
        bt.place(0, still(orudie()), 7, 22);
        let before = bt.units.len();
        bt.step();
        let born: Vec<_> = bt.units[before..].iter().filter(|u| u.side == 1).collect();
        assert_eq!(born.len(), 2, "not two foundlings at level {lv}");
        assert!(born.iter().all(|u| u.x < 12), "a foundling not behind the enemy's lines");
        let stunned = bt.log.as_ref().unwrap().iter().any(|e| matches!(e, Event::Stun { .. }));
        assert_eq!(stunned, lv >= 2, "level {lv}: stunned {stunned}");
        let adult = born.iter().all(|u| &*u.t.name == "Особь");
        assert_eq!(adult, lv >= 3, "level {lv}: adult {adult}");
    }
}

#[test]
fn heirs_are_born_with_the_swarm_s_habits() {
    let mut bt = Battle::new(3);
    let mut bug = still(osob());
    bug.traits.extend([Trait::Foundlings, Trait::Heirs, Trait::Muddle]);
    bt.place(1, bug, 40, 10);
    bt.place(0, still(strazh()), 4, 10);
    bt.step();
    let larva = bt.units.iter().find(|u| &*u.t.name == "Личинка").expect("no larva");
    assert!(larva.t.has(Trait::Muddle), "the larva without the swarm's habits");
}

#[test]
fn a_muddled_golem_strikes_its_own() {
    let mut bt = Battle::new(5).with_log();
    let g = bt.place(0, still(strazh()), 10, 10);
    let h = bt.place(0, still(strazh()), 10, 12);
    for u in [g, h] {
        bt.units[u].hp = 999;
    }
    let mut bug = still(osob());
    bug.traits.extend([Trait::Muddle, Trait::Muddle, Trait::Muddle]);
    bug.die = 30;
    let b = bt.place(1, bug, 12, 10);
    bt.units[b].hp = 999;
    for _ in 0..4 {
        bt.step();
    }
    let log = bt.log.as_ref().unwrap();
    assert!(log.iter().any(|e| matches!(e, Event::Muddled { .. })), "no golem muddled");
    assert!(log.iter().any(|e| matches!(*e, Event::Hit { a, t, .. } if (a, t) == (g, h) || (a, t) == (h, g))), "a muddled golem did not strike its own");
}

#[test]
fn the_devourer_s_swarm_feeds_him() {
    // Желудок роя: his bodies fall, he mends
    let mut bt = Battle::new(2).with_log();
    let d = bt.place(1, still(pozhiratel()), 40, 10);
    bt.units[d].hp = 10;
    let mut bug = still(osob());
    bug.traits.push(Trait::Stomach);
    let b = bt.place(1, bug, 12, 10);
    bt.units[b].hp = 1;
    bt.place(0, still(strazh()), 10, 10);
    for _ in 0..3 {
        bt.step();
    }
    // (he starves between meals: the mend is what the log shows, not his health)
    let fed = |bt: &Battle| bt.log.as_ref().unwrap().iter().any(|e| matches!(*e, Event::Heal { t, .. } if t == d));
    assert!(fed(&bt), "the fallen body did not feed him");
    // Жертвенность: wounded, he eats one of his own beside him
    let mut bt = Battle::new(2).with_log();
    let d = bt.place(1, still(pozhiratel()), 20, 10);
    bt.units[d].hp = 20;
    let mut bug = still(osob());
    bug.traits.push(Trait::Sacrifice);
    let b = bt.place(1, bug, 19, 10);
    bt.place(0, still(strazh()), 2, 2);
    bt.step();
    assert!(!bt.units[b].alive, "he did not eat his own");
    assert!(bt.log.as_ref().unwrap().iter().any(|e| matches!(*e, Event::Heal { t, .. } if t == d)), "eating his own did not mend him");
}
