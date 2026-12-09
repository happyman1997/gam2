//! The rare modules and the cores (CONCEPT.md, «Редкие модули», «Ядро»): each does what its words say, a core takes
//! the old one's place and costs a quarter of the health, and a rare module is offered less often.

use sim::battle::{Battle, Cast, Event, W};
use sim::data::*;
use sim::model::{Template, Trait};
use sim::run::{Class, Find, Offer, Run, Target};

fn still(mut t: Template) -> Template {
    t.speed = 0;
    t
}

fn with(mut t: Template, x: Trait) -> Template {
    t.traits.push(x);
    t
}

fn log(bt: &Battle) -> &Vec<Event> {
    bt.log.as_ref().unwrap()
}

fn casts(bt: &Battle, kind: Cast) -> usize {
    log(bt).iter().filter(|e| matches!(e, Event::Cast { kind: k, .. } if *k == kind)).count()
}

fn struck(bt: &Battle, a: usize, t: usize) -> bool {
    log(bt).iter().any(|e| matches!(e, Event::Hit { a: x, t: y, .. } if *x == a && *y == t))
}

fn burnt(bt: &Battle, t: usize) -> bool {
    bt.units[t].burn > 0 || log(bt).iter().any(|e| matches!(e, Event::Burn { t: x, .. } if *x == t))
}

/// A sturdy enemy that stands where it is put and strikes no one.
fn dummy() -> Template {
    let mut t = still(unit("pikiner"));
    t.hp = 200;
    t.die = 1;
    t.bonus = -9;
    t.morale = 99;
    t
}

// ---------------------------------------------------------------- the rare modules

/// Сопла: once a battle, a dash of up to 4 cells at an enemy far off; behind it the cells burn, and the next round it
/// stands.
#[test]
fn the_nozzles_dash_once() {
    let mut bt = Battle::new(1).with_log();
    let g = bt.place(0, with(strazh(), Trait::Nozzles), 4, 10);
    bt.place(1, dummy(), 16, 10);
    bt.step();
    assert_eq!(casts(&bt, Cast::Nozzles), 1, "no dash");
    let x1 = bt.units[g].x;
    assert_eq!(x1, 8, "the dash went {} cells", x1 - 4);
    assert!((4..8).any(|x| bt.flames()[(10 * W + x) as usize] > 0), "nothing burns behind it");
    bt.step();
    assert_eq!(bt.units[g].x, x1, "it walked on the round after its dash");
    for _ in 0..4 {
        bt.step();
    }
    assert_eq!(casts(&bt, Cast::Nozzles), 1, "it dashed twice");
}

/// Скачущее ядро: the ball bounces on from the one it hit to three more, each struck and set alight; one far off not.
#[test]
fn the_bouncing_ball_bounces_three_times() {
    let mut bt = Battle::new(1).with_log();
    let o = bt.place(0, still(with(orudie(), Trait::Bounce)), 5, 10);
    let line: Vec<usize> = [(9, 10), (9, 12), (10, 14), (12, 14)].iter().map(|&(x, y)| bt.place(1, dummy(), x, y)).collect();
    let far = bt.place(1, dummy(), 22, 3);
    bt.step();
    assert_eq!(casts(&bt, Cast::Bounce), 3, "bounces");
    for &v in &line {
        assert!(struck(&bt, o, v) && burnt(&bt, v), "{v} not struck and alight");
    }
    assert!(!struck(&bt, o, far), "the ball bounced across the field");
}

/// Огненный смерч: three fires beside it merge into a firestorm that roams at the enemy and burns it; once a battle.
#[test]
fn the_firestorm_roams_at_the_enemy() {
    let mut bt = Battle::new(1).with_log();
    let f = bt.place(0, still(with(gorn(), Trait::Firestorm)), 8, 10);
    for y in 9..12 {
        bt.set_fire(11, y);
    }
    let e = bt.place(1, dummy(), 15, 10);
    for _ in 0..6 {
        bt.step();
    }
    assert_eq!(casts(&bt, Cast::Storm), 1, "storms raised");
    let roams = log(&bt).iter().filter(|x| matches!(x, Event::Storm { .. })).count();
    assert_eq!(roams, 3, "the storm roamed {roams} rounds");
    assert!(struck(&bt, f, e) && burnt(&bt, e), "the storm never reached the enemy");
}

/// Колёса-жернова: it rolls over a small enemy in its way and cannot stop beside it — it rolls on past.
#[test]
fn the_millstones_roll_on_past() {
    let mut bt = Battle::new(1).with_log();
    let g = bt.place(0, with(strazh(), Trait::Mill), 3, 10);
    let mut small = osob();
    small.hp = 300;
    small.morale = 99;
    small.speed = 0;
    bt.place(1, small, 9, 10);
    // a broad body: the small one, thrown a cell aside, is in its way till thrown clear
    for _ in 0..14 {
        bt.step();
    }
    assert!(casts(&bt, Cast::Crush) > 0, "it rolled over no one");
    let far = log(&bt).iter().filter_map(|e| if let Event::Move { u, x, .. } = e { (*u == g).then_some(*x) } else { None }).max().unwrap();
    assert!(far >= 12, "it stopped by the enemy (got to {far})");
}

/// Щит-купол: the shots at it and its own beside it break on the dome; without it, they get through.
#[test]
fn the_dome_breaks_the_shots() {
    for dome in [false, true] {
        let mut bt = Battle::new(1).with_log();
        let guard = if dome { with(still(strazh()), Trait::Dome) } else { still(strazh()) };
        let g = bt.place(0, guard, 8, 10);
        let ally = bt.place(0, still(mudrets()), 8, 12);
        let mut shooter = still(unit("arbaletchik"));
        shooter.morale = 99;
        let a = bt.place(1, shooter, 13, 11);
        for _ in 0..8 {
            bt.step();
        }
        let hits = log(&bt).iter().filter(|e| matches!(e, Event::Hit { a: x, t, .. } if *x == a && (*t == g || *t == ally))).count();
        if dome {
            assert!(hits == 0 && casts(&bt, Cast::Dome) > 0, "under the dome: {hits} hits, {} broken", casts(&bt, Cast::Dome));
        } else {
            assert!(hits > 0, "no shot got through without a dome");
        }
    }
}

/// Кочерга: the blow flings the enemy into the burning cell near it; with nothing burning, its own cell catches.
#[test]
fn the_poker_flings_into_the_fire() {
    let mut bt = Battle::new(1).with_log();
    let g = bt.place(0, still(with(strazh(), Trait::Poker)), 10, 10);
    let e = bt.place(1, dummy(), 12, 10);
    bt.set_fire(13, 12);
    bt.step();
    assert!(casts(&bt, Cast::Poker) > 0 && struck(&bt, g, e));
    assert_eq!((bt.units[e].x, bt.units[e].y), (13, 12), "not flung into the fire");
    assert!(burnt(&bt, e));
    let mut bt = Battle::new(1).with_log();
    bt.place(0, still(with(strazh(), Trait::Poker)), 10, 10);
    let e = bt.place(1, dummy(), 12, 10);
    bt.step();
    assert_eq!((bt.units[e].x, bt.units[e].y), (12, 10), "flung with no fire about");
    assert!(bt.flames()[(10 * W + 12) as usize] > 0, "the coals under it did not catch");
}

// ---------------------------------------------------------------- the cores

/// Огненное ядро: its blows set alight; the cast one's do not.
#[test]
fn the_fire_core_sets_alight() {
    for core in [false, true] {
        let mut bt = Battle::new(1).with_log();
        let g = if core { with(still(strazh()), Trait::FireCore) } else { still(strazh()) };
        let g = bt.place(0, g, 10, 10);
        let e = bt.place(1, dummy(), 12, 10);
        bt.step();
        assert!(struck(&bt, g, e));
        assert_eq!(burnt(&bt, e), core, "core {core}");
    }
}

/// Грозовое ядро: the blow leaps to the enemy beside the struck one; one in metal stunned now and then.
#[test]
fn the_storm_core_leaps_and_stuns() {
    let mut bt = Battle::new(1).with_log();
    let g = bt.place(0, with(still(strazh()), Trait::VoltCore), 10, 10);
    let e = bt.place(1, dummy(), 12, 10);
    let next = bt.place(1, dummy(), 13, 11);
    for _ in 0..8 {
        bt.step();
    }
    assert!(struck(&bt, g, e) && struck(&bt, g, next), "no leap to the one beside");
    assert!(log(&bt).iter().any(|x| matches!(x, Event::Arc { .. })));
    assert!(log(&bt).iter().any(|x| matches!(x, Event::Stun { t } if *t == e || *t == next)), "no one in metal stunned in 8 rounds");
}

/// Котёл-бомба: broken, the golem blows up — the enemies beside it struck with fire and thrown back.
#[test]
fn the_boiler_bomb_blows_up() {
    let mut bt = Battle::new(1).with_log();
    let mut g = with(still(strazh()), Trait::BombCore);
    g.hp = 1;
    g.armor = 0;
    let g = bt.place(0, g, 10, 10);
    let mut killer = still(unit("pikiner"));
    killer.morale = 99;
    killer.die = 20;
    killer.bonus = 20;
    let k = bt.place(1, killer, 12, 10);
    let side = bt.place(1, dummy(), 10, 12);
    for _ in 0..3 {
        bt.step();
        if !bt.units[g].alive {
            break;
        }
    }
    assert!(!bt.units[g].alive, "it did not break");
    assert_eq!(casts(&bt, Cast::CoreBlast), 1);
    assert!(struck(&bt, g, k) && struck(&bt, g, side), "the blast missed those beside it");
    assert!(burnt(&bt, side));
    assert_ne!((bt.units[side].x, bt.units[side].y), (10, 12), "not thrown back");
}

/// A core goes in the old one's place, not in a cell: any but the cast one costs a quarter of the health, and the cast
/// one back gives it back; two golems swap theirs.
#[test]
fn a_core_takes_the_old_ones_place() {
    let mut r = Run::new(Class::Foundry, 0, 9);
    let golems: Vec<usize> = (0..r.army.len()).filter(|&i| r.army[i].t.golem).collect();
    let (a, b) = (golems[0], golems[1]);
    let core = |k: &str| Offer { key: k.into(), units: vec![], price: 0, find: Find::Module(k.into()) };
    let hp = r.body(&r.army[a]).hp;
    let cells = r.army[a].mods.len();
    assert!(!r.fits(a, "cast"), "the cast core offered on a cast core");
    assert!(r.take_find(&core("fire"), Some(&Target::Member(a))));
    let t = r.body(&r.army[a]);
    assert!(t.has(Trait::FireCore));
    assert_eq!(t.hp, hp - hp / 4);
    assert_eq!(r.army[a].mods.len(), cells, "the core took a cell");
    assert!(t.mods.iter().any(|(k, _)| k == "fire"), "the core is not drawn");
    assert!(!r.fits(a, "fire") && r.fits(a, "volt") && r.fits(a, "cast"));
    // a new one in its place: the old one is gone
    assert!(r.take_find(&core("volt"), Some(&Target::Member(a))));
    let t = r.body(&r.army[a]);
    assert!(t.has(Trait::VoltCore) && !t.has(Trait::FireCore));
    // swapped with the cast one of another
    assert!(r.swap_cores(a, b));
    assert_eq!(r.body(&r.army[a]).hp, hp);
    assert!(r.body(&r.army[b]).has(Trait::VoltCore));
    assert!(!r.swap_cores(a, a));
    // the cast one back
    assert!(r.take_find(&core("cast"), Some(&Target::Member(b))));
    assert!(r.army[b].core.is_empty());
}

/// A rare module comes a third as often as a common one: of the modules offered, the rare ones' share is well under
/// their share of the keys that fit the army (most rare ones fit any golem, most others one frame).
#[test]
fn rare_modules_come_seldom() {
    let finds = finds();
    let (mut seen_rare, mut seen, mut fit_share, mut calls) = (0, 0, 0.0f32, 0);
    for seed in 0..60 {
        let mut r = Run::new(Class::Foundry, 0, seed);
        for _ in 0..10 {
            let fit: Vec<bool> = finds
                .modules
                .iter()
                .filter(|f| !r.is_locked(&f.key) && (0..r.army.len()).any(|i| r.fits(i, &f.key) || r.raises(i, &f.key)))
                .map(|f| f.rare)
                .collect();
            fit_share += fit.iter().filter(|&&x| x).count() as f32 / fit.len().max(1) as f32;
            calls += 1;
            for o in r.find(3, false) {
                if let Find::Module(k) = &o.find {
                    seen += 1;
                    seen_rare += usize::from(finds.modules.iter().any(|f| &f.key == k && f.rare));
                }
            }
        }
    }
    let share = seen_rare as f32 / seen as f32;
    let keys = fit_share / calls as f32;
    assert!(seen > 300 && share < keys * 0.6, "rare {share:.2} of offers, {keys:.2} of the keys that fit");
}
