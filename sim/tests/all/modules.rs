//! The Foundry's modules that change how the battle moves (Якорь, Магнит, Отбойник, Гусеницы; the Inventor's augments,
//! the Maniac's saw legs), the Forge's weakness (Гаснет) and the Architect's construction modules (развёртывание) — each
//! does what its words say.

use sim::battle::{Battle, Cast, Event, W};
use sim::data::*;
use sim::model::{Ability, Build, Dmg, Template, Trait};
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

fn cast(bt: &Battle, u: usize, kind: Cast) -> Option<usize> {
    log(bt).iter().find_map(|e| match e {
        Event::Cast { u: x, kind: k, t } if *x == u && *k == kind => Some(*t),
        _ => None,
    })
}

fn casts(bt: &Battle, kind: Cast) -> usize {
    log(bt).iter().filter(|e| matches!(e, Event::Cast { kind: k, .. } if *k == kind)).count()
}

fn built(b: Build, t: Template) -> Template {
    with(t, Trait::Build { b })
}

// ---------------------------------------------------------------- Якорь

/// Якорь: rooted, it walks no more and nothing moves it; an enemy on foot that steps beside it stands there the round.
#[test]
fn the_anchor_roots_and_holds() {
    // it walks up to the front
    let mut bt = Battle::new(1).with_log();
    let g = bt.place(0, with(strazh(), Trait::Anchor), 10, 10);
    bt.place(1, still(unit("pikiner")), 25, 11);
    bt.step();
    assert_ne!((bt.units[g].x, bt.units[g].y), (10, 10), "the anchored Guard did not walk up");
    // an enemy beside it roots it for good: that one beaten, it does not go after the next
    let mut bt = Battle::new(1).with_log();
    let g = bt.place(0, with(strazh(), Trait::Anchor), 10, 10);
    let mut weak = still(unit("pikiner"));
    weak.hp = 1;
    let near = bt.place(1, weak, 13, 10);
    let far = bt.place(1, still(unit("pikiner")), 25, 11);
    for _ in 0..4 {
        bt.step();
    }
    assert!(!bt.units[near].alive, "the Guard did not beat the one beside it");
    assert!(bt.units[g].rooted);
    assert_eq!((bt.units[g].x, bt.units[g].y), (10, 10), "the rooted Guard walked on");
    assert!(bt.units[far].alive);
    // a pile-drive does not knock it back
    let mut bt = Battle::new(2).with_log();
    let g = bt.place(0, still(with(strazh(), Trait::Anchor)), 10, 10);
    let mut hammer = armed(still(strazh()), Ability::Piledriver { every: 1 });
    hammer.die = 1;
    bt.place(1, hammer, 13, 10);
    bt.step();
    assert_eq!((bt.units[g].x, bt.units[g].y), (10, 10), "the pile-drive moved the anchored Guard");
    // the wolf that comes beside it is held for the round
    let mut bt = Battle::new(3).with_log();
    let g = bt.place(0, still(with(strazh(), Trait::Anchor)), 10, 10);
    let wolf = bt.place(1, unit("volk"), 15, 11);
    bt.step();
    assert!(log(&bt).iter().any(|e| matches!(e, Event::Move { u, x: 13, .. } if *u == wolf)), "the wolf did not come up");
    assert!(bt.units[wolf].stuck_until >= bt.round, "the anchor did not hold the wolf beside it");
    assert!(bt.dist(g, wolf) <= 2);
}

// ---------------------------------------------------------------- Магнит

/// Магнит: the enemies within 3 cells pulled up to it; one in the air comes down, stunned.
#[test]
fn the_magnet_pulls_and_grounds() {
    let mut bt = Battle::new(4).with_log();
    let g = bt.place(0, armed(still(gorn()), Ability::Magnet { every: 1, repel: false }), 10, 10);
    let p = bt.place(1, still(unit("pikiner")), 14, 10);
    let crow = bt.place(1, still(unit("voronyo")), 13, 13);
    bt.step();
    assert!(cast(&bt, g, Cast::Magnet).is_some(), "the magnet did nothing");
    assert_eq!(bt.dist(g, p), 1, "the pikeman was not pulled up");
    assert!(log(&bt).iter().any(|e| matches!(e, Event::Stun { t } if *t == crow)), "the crow did not come down");
}

/// Отталкивание (the magnet's third level): three or more beside it — all thrown back.
#[test]
fn the_magnet_repels_when_surrounded() {
    let mut bt = Battle::new(5).with_log();
    let mut gr = armed(still(gorn()), Ability::Magnet { every: 9, repel: true });
    gr.die = 1;
    let g = bt.place(0, gr, 10, 10);
    let mut wolves = vec![];
    for (x, y) in [(12, 10), (12, 11), (10, 12)] {
        let mut w = still(unit("volk"));
        w.hp = 99;
        wolves.push(bt.place(1, w, x, y));
    }
    bt.step();
    assert!(cast(&bt, g, Cast::Repel).is_some(), "it did not repel");
    let off = wolves.iter().filter(|&&w| bt.dist(g, w) >= 2).count();
    assert!(off >= 2, "only {off} wolves thrown back");
    let lv = |n: u32| (1..n).fold(Ability::Magnet { every: 3, repel: false }, |a, _| a.level_up());
    assert_eq!(lv(2), Ability::Magnet { every: 2, repel: false });
    assert_eq!(lv(3), Ability::Magnet { every: 2, repel: true });
}

// ---------------------------------------------------------------- Отбойник

/// Отбойник: the shot knocks the struck one back; at the field's edge there is no room — the blow is double.
#[test]
fn the_breaker_knocks_back_or_crushes() {
    let mut gun = with(still(orudie()), Trait::Breaker);
    gun.die = 1;
    gun.bonus = 1;
    let mut bt = Battle::new(6).with_log();
    bt.place(0, gun.clone(), 10, 10);
    let mut p = still(unit("pikiner"));
    p.hp = 99;
    let p = bt.place(1, p, 14, 10);
    bt.step();
    assert!(log(&bt).iter().any(|e| matches!(e, Event::Knockback { t } if *t == p)), "the shot did not knock it back");
    assert_eq!(bt.units[p].x, 15);
    // against the edge
    let mut bt = Battle::new(7).with_log();
    let g = bt.place(0, gun, W - 5, 10);
    let mut q = still(unit("pikiner"));
    q.hp = 99;
    let q = bt.place(1, q, W - 1, 10);
    bt.step();
    assert_eq!(cast(&bt, g, Cast::Breaker), Some(q), "no crush against the edge");
    assert_eq!(bt.units[q].x, W - 1);
}

// ---------------------------------------------------------------- Гусеницы

/// Гусеницы: it rolls over enemies two sizes smaller in its way and crushes them; a big one stops it.
#[test]
fn the_tracks_roll_over_the_small() {
    let mut bt = Battle::new(8).with_log();
    let mut gd = with(strazh(), Trait::Tracks);
    gd.die = 1;
    let g = bt.place(0, gd, 10, 10);
    let small: Vec<usize> = (10..13).map(|y| bt.place(1, still(unit("pikiner")), 13, y)).collect();
    bt.place(1, still(unit("pikiner")), 20, 11);
    bt.step();
    assert!(cast(&bt, g, Cast::Crush).is_some(), "it did not roll over them");
    assert_eq!(bt.units[g].x, 11, "it did not roll on");
    let crushed = small.iter().filter(|&&k| !bt.units[k].alive || log(&bt).iter().any(|e| matches!(e, Event::Hit { a, t, .. } if *a == g && *t == k))).count();
    assert!(crushed >= 2, "only {crushed} crushed");
    // a Guard in its way — not crushed
    let mut bt = Battle::new(9).with_log();
    let g = bt.place(0, with(strazh(), Trait::Tracks), 10, 10);
    bt.place(1, still(strazh()), 13, 10);
    bt.step();
    assert!(cast(&bt, g, Cast::Crush).is_none(), "it crushed a Guard");
}

// ---------------------------------------------------------------- the Inventor's augments, the Maniac's saws

/// Отражатель: an enemy's first blow comes back at it, the golem takes nothing; the second lands.
#[test]
fn the_reflector_turns_the_first_blow() {
    let mut bt = Battle::new(10).with_log();
    let mut gd = with(still(strazh()), Trait::Reflector);
    gd.die = 1;
    gd.bonus = 0;
    let g = bt.place(0, gd, 10, 10);
    let mut p = still(unit("pikiner"));
    p.hp = 99;
    p.die = 10;
    p.bonus = 10;
    let p = bt.place(1, p, 13, 10);
    bt.step();
    assert_eq!(cast(&bt, g, Cast::Reflect), Some(p), "no reflection");
    assert!(log(&bt).iter().any(|e| matches!(e, Event::Hit { a, t, dmg } if *a == g && *t == p && *dmg > 1)), "the blow did not come back");
    assert_eq!(bt.units[g].hp, bt.units[g].t.hp, "the golem took the first blow");
    bt.step();
    assert!(bt.units[g].hp < bt.units[g].t.hp, "the second blow went back too");
}

/// Пружинный рывок: as the battle begins it springs to the nearest enemy within 6 cells.
#[test]
fn the_spring_leaps_to_the_nearest() {
    let mut bt = Battle::new(11).with_log();
    let g = bt.place(0, with(strazh(), Trait::Spring), 4, 10);
    let near = bt.place(1, still(unit("pikiner")), 11, 11);
    bt.place(1, still(unit("pikiner")), 12, 20);
    bt.step();
    assert_eq!(bt.dist(g, near), 1, "it did not spring");
}

/// Ноги-пилы: rolling on, it cuts the enemies it comes beside.
#[test]
fn the_saw_legs_cut_on_the_way() {
    let mut bt = Battle::new(12).with_log();
    let g = bt.place(0, with(strazh(), Trait::SawLegs), 11, 10);
    let p = bt.place(1, still(unit("pikiner")), 15, 10);
    bt.step();
    assert_eq!(cast(&bt, g, Cast::SawCut), Some(p), "the saws cut nothing");
}

/// The augments are the Inventor's, the saw legs the Maniac's, the construction modules the Architect's: offered only
/// to the army that leader leads.
#[test]
fn the_leaders_modules_go_to_their_armies() {
    for (leader, key, other) in [(1, "a_mirror", 2), (1, "a_spring", 3), (2, "c_saw", 1), (3, "w_wall", 0)] {
        // a fresh Guard (the Architect's own carries his wall from the start: it is not offered twice)
        let mut run = Run::new(Class::Foundry, leader, 1);
        run.army.push(Member { id: 900, t: strazh(), broken: false, mods: vec![], levels: vec![], core: String::new() });
        let g = run.army.iter().position(|m| m.id == 900).unwrap();
        assert!(run.fits(g, key), "{key} not offered to its own leader");
        if key == "w_wall" {
            let own = run.army.iter().position(|m| &*m.t.name == "Страж" && m.id != 900).unwrap();
            assert!(!run.fits(own, key), "the wall offered again to the Guard that carries it from the start");
        }
        let mut alien = Run::new(Class::Foundry, other, 1);
        alien.army.push(Member { id: 901, t: strazh(), broken: false, mods: vec![], levels: vec![], core: String::new() });
        let g = alien.army.iter().position(|m| &*m.t.name == "Страж").unwrap();
        assert!(!alien.fits(g, key), "{key} offered to another leader's army");
    }
}

// ---------------------------------------------------------------- Гаснет

/// Гаснет: cold puts the Forge's firebox out — no heat for the rounds it is out.
#[test]
fn cold_douses_the_forge() {
    let mut bt = Battle::new(13).with_log();
    let g = bt.place(0, still(gorn()), 10, 10);
    let mut m = still(unit("plakalshchitsa"));
    m.hp = 200;
    bt.place(1, m, 12, 10);
    bt.step();
    assert_eq!(cast(&bt, g, Cast::Douse), Some(g), "the cold did not douse it");
    assert!(cast(&bt, g, Cast::Kindle).is_none(), "the doused firebox still kindled");
    assert!(bt.units[g].doused_until > bt.round);
}

// ---------------------------------------------------------------- the Architect's construction modules

/// Развёртывание: a construction golem deploys as an enemy comes within 3 cells — not before (and does not strike till
/// then); the Architect's signal deploys them all on the 2nd round.
#[test]
fn construction_golems_deploy() {
    let mut bt = Battle::new(14).with_log();
    let g = bt.place(0, still(built(Build::Tower, mudrets())), 10, 10);
    bt.place(1, still(unit("pikiner")), 15, 10);
    bt.step();
    assert!(!bt.units[g].deployed, "deployed with the enemy 4 cells off");
    assert!(!log(&bt).iter().any(|e| matches!(e, Event::Hit { a, .. } if *a == g)), "it struck before it deployed");
    let mut bt = Battle::new(15).with_log();
    let g = bt.place(0, still(built(Build::Tower, mudrets())), 10, 10);
    bt.place(1, still(unit("pikiner")), 14, 10);
    bt.step();
    assert!(bt.units[g].deployed && cast(&bt, g, Cast::Deploy).is_some(), "it did not deploy with an enemy near");
    // the signal: with the Architect, all at once on the 2nd round, the enemy far
    let mut bt = Battle::new(16).with_log();
    let g = bt.place(0, still(built(Build::Press, strazh())), 4, 10);
    bt.place(0, still(unit("zodchiy")), 2, 20);
    bt.place(1, still(unit("pikiner")), 30, 10);
    bt.step();
    assert!(!bt.units[g].deployed);
    bt.step();
    assert!(bt.units[g].deployed, "the signal did not deploy it");
    // deployed, it does not move
    let at = (bt.units[g].x, bt.units[g].y);
    let mut free = bt.units[g].t.clone();
    free.speed = 1;
    bt.units[g].t = free;
    bt.step();
    assert_eq!((bt.units[g].x, bt.units[g].y), at, "a deployed golem walked");
}

/// Щит-стена: a wall segment on either side of it, in line with its front.
#[test]
fn the_shield_wall_raises_walls() {
    let mut bt = Battle::new(17).with_log();
    let g = bt.place(0, still(built(Build::ShieldWall, strazh())), 10, 10);
    bt.place(1, still(unit("pikiner")), 15, 11);
    bt.step();
    let walls: Vec<usize> = (0..bt.units.len()).filter(|&k| bt.units[k].t.has(Trait::Wall)).collect();
    assert_eq!(walls.len(), 2, "not two walls");
    for w in walls {
        assert_eq!(bt.units[w].x, 12, "a wall out of the front's line");
        assert_eq!(bt.dist(g, w), 1);
    }
}

/// Створки: deployed, its own walk through it, the enemy does not.
#[test]
fn the_gates_let_their_own_through() {
    let mut bt = Battle::new(18).with_log();
    let g = bt.place(0, still(built(Build::Gates, strazh())), 10, 10);
    bt.place(1, still(unit("pikiner")), 14, 11);
    bt.step();
    assert!(bt.units[g].deployed);
    assert!(bt.fits(0, 3, 11, 11), "its own cannot step in");
    assert!(!bt.fits(1, 3, 11, 11), "the enemy can step in");
}

/// Пресс: the first enemy beside it is crushed — once.
#[test]
fn the_press_crushes_once() {
    let mut bt = Battle::new(19).with_log();
    let g = bt.place(0, still(built(Build::Press, strazh())), 10, 10);
    let mut p = still(unit("pikiner"));
    p.hp = 200;
    bt.place(1, p, 13, 10);
    for _ in 0..3 {
        bt.step();
    }
    assert_eq!(casts(&bt, Cast::Press), 1, "not one crush");
    assert!(cast(&bt, g, Cast::Press).is_some());
}

/// Громовая вышка: every 2nd round lightning at the nearest enemy within 4 cells.
#[test]
fn the_tower_strikes() {
    let mut bt = Battle::new(20).with_log();
    let g = bt.place(0, still(built(Build::Tower, mudrets())), 10, 10);
    let mut p = still(unit("pikiner"));
    p.hp = 200;
    let p = bt.place(1, p, 14, 10);
    bt.step();
    bt.step();
    assert_eq!(cast(&bt, g, Cast::Tower), Some(p), "the tower did not strike");
}

/// Смоляной котёл: tar on the cells before it — the enemies there held fast, oil on the ground.
#[test]
fn the_cauldron_pours_tar() {
    let mut bt = Battle::new(21).with_log();
    let g = bt.place(0, still(built(Build::Cauldron, gorn())), 10, 10);
    let mut p = still(unit("pikiner"));
    p.hp = 200;
    let p = bt.place(1, p, 12, 10);
    for _ in 0..3 {
        bt.step();
    }
    assert!(cast(&bt, g, Cast::Cauldron).is_some(), "no tar");
    assert!(bt.units[p].stuck_until > bt.round, "the tar did not hold it");
    assert!(bt.ground()[(10 * W + 12) as usize] == sim::battle::OIL, "no tar on the ground");
}

/// Подъёмная стрела: a worn golem of its own beside it with an enemy at it, lifted out of the fight.
#[test]
fn the_crane_lifts_the_worn_out() {
    let mut bt = Battle::new(22).with_log();
    let c = bt.place(0, still(built(Build::Crane, mekhanik())), 10, 14);
    let mut gd = still(strazh());
    gd.die = 1;
    let g = bt.place(0, gd, 10, 11);
    bt.units[g].hp = 20;
    let mut p = still(unit("pikiner"));
    p.die = 1;
    p.bonus = 0;
    p.hp = 200;
    let p = bt.place(1, p, 13, 11);
    let before = bt.dist(g, p);
    for _ in 0..3 {
        bt.step();
    }
    assert_eq!(cast(&bt, c, Cast::Crane), Some(g), "the crane lifted no one");
    assert!(bt.dist(g, p) > before, "not out of the fight");
}

/// Полевая кузня: every 2nd round it mends the most worn golem within 2 cells.
#[test]
fn the_field_forge_mends() {
    let mut bt = Battle::new(23).with_log();
    let f = bt.place(0, still(built(Build::Forge, mekhanik())), 10, 10);
    let g = bt.place(0, still(strazh()), 12, 10);
    bt.units[g].hp = 40;
    bt.place(1, still(unit("pikiner")), 13, 12);
    bt.step();
    bt.step();
    assert_eq!(cast(&bt, f, Cast::Forge), Some(g), "the forge mended no one");
}

/// Камень к камню: with the Architect, deployed golems beside one another mend 1 a round.
#[test]
fn stone_to_stone_mends() {
    let mut bt = Battle::new(24).with_log();
    let a = bt.place(0, still(built(Build::Press, strazh())), 10, 10);
    let b = bt.place(0, still(built(Build::Press, strazh())), 10, 13);
    bt.place(0, still(unit("zodchiy")), 2, 25);
    bt.place(1, still(unit("pikiner")), 30, 10);
    bt.step();
    bt.step();
    bt.units[a].hp = 50;
    bt.units[b].hp = 50;
    bt.step();
    assert_eq!((bt.units[a].hp, bt.units[b].hp), (51, 51), "no mending stone to stone");
}

// ---------------------------------------------------------------- the Devourer's size

/// The Devourer grown to his second stage takes up 3×3 cells once there is room.
#[test]
fn the_grown_devourer_takes_more_ground() {
    let mut bt = Battle::new(25).with_log();
    let d = bt.place(0, still(unit("pozhiratel")), 10, 10);
    bt.place(1, still(unit("pikiner")), 30, 10);
    assert_eq!(bt.units[d].fp(), 2);
    bt.units[d].growth = 2;
    bt.step();
    assert_eq!(bt.units[d].fp(), 3, "he did not spread out");
    // hemmed in by his own, he waits for room
    let mut bt = Battle::new(26).with_log();
    let d = bt.place(0, still(unit("pozhiratel")), 10, 10);
    for (x, y) in [(9, 9), (10, 9), (11, 9), (12, 9), (9, 10), (9, 11), (9, 12), (10, 12), (11, 12), (12, 12), (12, 10), (12, 11)] {
        bt.place(0, still(unit("soldat")), x, y);
    }
    bt.place(1, still(unit("pikiner")), 30, 10);
    bt.units[d].growth = 2;
    bt.step();
    assert_eq!(bt.units[d].fp(), 2, "he grew into his own");
}

// ---------------------------------------------------------------- Обложен
/// Обложен: the Warden's screen pulls them all on itself — two close cost it nothing, every one more a point of armor.
#[test]
fn the_warden_beset_from_every_side_loses_armor() {
    let mut bt = Battle::new(1);
    let w = bt.place(0, still(unit("strazh")), 10, 10);
    let mut taken = vec![bt.calc(w, 10, Dmg::Blunt, false)];
    // close to its corner whether it stands on one cell or four
    for (x, y) in [(9, 9), (9, 10), (10, 9), (11, 9), (9, 11)] {
        let e = bt.place(1, still(unit("skelet")), x, y);
        assert!(bt.dist(e, w) <= 1, "({x}, {y}) is not close");
        taken.push(bt.calc(w, 10, Dmg::Blunt, false));
    }
    assert_eq!(taken[2], taken[0], "two close already cost it armor: {taken:?}");
    assert_eq!(taken[3], taken[0] + 1, "the third took no armor: {taken:?}");
    assert_eq!(taken[5], taken[0] + 3, "five close: {taken:?}");
    // a golem without the weakness stands as it did
    let mut bt = Battle::new(1);
    let g = bt.place(0, still(unit("gorn")), 10, 10);
    let alone = bt.calc(g, 10, Dmg::Blunt, false);
    for (x, y) in [(9, 9), (9, 10), (10, 9), (11, 9), (9, 11)] {
        bt.place(1, still(unit("skelet")), x, y);
    }
    assert_eq!(bt.calc(g, 10, Dmg::Blunt, false), alone);
}
