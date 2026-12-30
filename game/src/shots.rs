//! Every screen to a PNG, no window needed (`--screens dir`): a run of each class set up and walked to each screen,
//! the mouse put on one of its controls so its hover shows, the picture put together as the window would at
//! 1920×1080 (or at the size asked: `--screens dir 2560x1440`, to see the canvas grown). For a look at the screens
//! from the cloud.

use crate::camera::{self, Frame};
use crate::game::{CampStage, Ending, EventDone, From, Game, Overlay, Profile, Screen, Targeting};
use crate::gfx::Image;
use crate::render::{H, W};
use crate::Demo;
use sim::run::{Artifact, Class, Kind, Reward, Run};
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering};

/// The size of the pictures (the window's).
static OUT_W: AtomicI32 = AtomicI32::new(1920);
static OUT_H: AtomicI32 = AtomicI32::new(1080);

fn out() -> (i32, i32) {
    (OUT_W.load(Ordering::Relaxed), OUT_H.load(Ordering::Relaxed))
}

/// The pictures at w×h instead of 1920×1080.
pub fn size(w: i32, h: i32) {
    OUT_W.store(w, Ordering::Relaxed);
    OUT_H.store(h, Ordering::Relaxed);
}

/// The output put together into a picture.
fn picture(field: &Image, hud: &Image, cam: camera::Cam, light: f32, fr: &Frame) -> Image {
    let mut buf = vec![0u8; (fr.w * fr.h * 3) as usize];
    camera::compose(field, hud, cam, light, &mut buf, fr, 3);
    let mut img = Image::new(fr.w, fr.h);
    for (i, p) in img.px.iter_mut().enumerate() {
        *p = [buf[i * 3], buf[i * 3 + 1], buf[i * 3 + 2], 255];
    }
    img
}

fn snap(g: &mut Game, dir: &str, name: &str, mouse: (i32, i32)) {
    snap_n(g, dir, name, mouse, 12)
}

fn snap_n(g: &mut Game, dir: &str, name: &str, mouse: (i32, i32), frames: usize) {
    let (ow, oh) = out();
    let fr = Frame::fit(ow, oh);
    // the mouse given on the 960×540 layout, which stands in the middle of a bigger canvas
    g.ui.mouse_at(mouse.0 + (fr.cw - W) / 2, mouse.1 + (fr.ch - H) / 2);
    let mut field = Image::new(fr.cw, fr.ch);
    let mut hud = Image::clear(fr.cw, fr.ch);
    // a few frames, so a hover has eased in and the fade is gone
    for _ in 0..frames {
        field = Image::new(fr.cw, fr.ch);
        hud = Image::clear(fr.cw, fr.ch);
        g.step_fade(0.05);
        g.draw_bg(&mut field);
        g.draw_ui(&mut hud);
        g.ui.end(0.05);
    }
    picture(&field, &hud, camera::whole(&fr), g.light(), &fr).save(&Path::new(dir).join(format!("{name}.png"))).expect("save");
    println!("{dir}/{name}.png");
}

/// A battle on the field: `rec` at frame `f`, the camera at `level` (0 — the whole field).
fn snap_battle(g: &mut Game, dir: &str, name: &str, rec: crate::playback::Record, f: f32, level: u8) {
    use crate::render::{self, FH, FW};
    g.demo.load(rec);
    g.demo.view.frame = f;
    let (ow, oh) = out();
    let fr = Frame::fit(ow, oh).over(FW, FH);
    let mut field = Image::new(fr.fw, fr.fh);
    render::draw_field(&mut field, &g.demo.assets, &g.demo.rec, &g.demo.sparks, &g.demo.view);
    let mut hud = Image::clear(fr.cw, fr.ch);
    render::draw_hud(&mut hud, &g.demo.assets, &g.demo.rec, &g.demo.view);
    let cam = camera::at_level(&g.demo.rec, f, &fr, level, &crate::game::ZOOMS);
    picture(&field, &hud, cam, 1.0, &fr).save(&Path::new(dir).join(format!("{name}.png"))).expect("save");
    println!("{dir}/{name}.png");
}

fn set(g: &mut Game, s: Screen) {
    g.screen = s;
    g.overlays.clear();
    g.next = None;
}

pub fn run(demo: Demo, dir: &str) {
    std::fs::create_dir_all(dir).expect("dir");
    let mut g = Game::new(demo);
    // the first-time hints only where asked for (27_), not over every screen
    g.settings.hints = false;
    set(&mut g, Screen::Menu);
    snap(&mut g, dir, "01_menu", (150, 484));
    set(&mut g, Screen::Class);
    snap(&mut g, dir, "02_class", (240, 200));
    set(&mut g, Screen::Leaders { class: Class::Foundry, chosen: 1 });
    snap(&mut g, dir, "03_leaders_foundry", (600, 300));
    set(&mut g, Screen::Leaders { class: Class::Swarm, chosen: 2 });
    snap(&mut g, dir, "04_leaders_swarm", (300, 300));
    // the map of the frontiers: all but the last held; then a player who holds the first alone
    let all_held = g.profile.clone();
    g.profile = Profile::all_open();
    g.front = "pereval".into();
    // the Inventor's archive: two blueprints, the second taken
    let plain: Vec<String> = sim::data::finds().modules.iter().filter(|f| !f.core && f.leader.is_none()).take(2).map(|f| f.key.clone()).collect();
    g.profile.legacy.insert("izobretatel".into(), plain.clone());
    g.legacy = plain.get(1).cloned();
    // the Inventor's first way taken
    g.way = Some("w_current".into());
    set(&mut g, Screen::Map { class: Class::Foundry, leader: 1 });
    snap(&mut g, dir, "04c_map_foundry", (210, 320));
    let start = sim::data::frontiers().start.clone();
    g.profile.fronts = [(start.clone(), crate::game::Front { best: 15, held: true }), ("brod".to_string(), crate::game::Front { best: 9, held: false })].into_iter().collect();
    g.front = "brod".into();
    let strain = sim::data::pool("matka").find(|m| m.on.is_none()).map(|m| m.key.clone()).unwrap_or_default();
    g.profile.legacy.insert("matka".into(), vec![strain]);
    g.legacy = None;
    // the Mother's second way still shut: its trial under the mouse
    g.profile.ways = vec!["w_nomad".into()];
    g.way = None;
    set(&mut g, Screen::Map { class: Class::Swarm, leader: 0 });
    snap(&mut g, dir, "04d_map_swarm", (733, 410));
    g.way = None;
    g.profile = all_held;
    g.front = start;
    // a profile partway: two leaders still shut, the first level of Heat open for the Foundry, what is open and shut
    let all = g.profile.clone();
    g.profile = Profile { xp: 18, heat_open: [2, 0], heat: [1, 0], runs: 4, wins: 1, best: [crate::game::Best { score: 21, waves: 19, heat: 1 }, Default::default()], fronts: Default::default(), legacy: Default::default(), ways: vec![] };
    set(&mut g, Screen::Leaders { class: Class::Foundry, chosen: 0 });
    snap(&mut g, dir, "04b_leaders_locked", (480, 498));
    set(&mut g, Screen::Menu);
    g.overlays.push(Overlay::Unlocks);
    g.ui.opened = g.ui.t;
    snap(&mut g, dir, "05_unlocks", (300, 200));
    g.profile = all;
    for (cls, leader, tag) in [(Class::Foundry, 1, "f"), (Class::Swarm, 0, "s")] {
        let mut run = Run::new(cls, leader, 21);
        run.artifacts = vec![Artifact::Znamya, Artifact::Grani];
        // something already put on: a module on the first golem that takes one, a mutation on the first breed
        for _ in 0..3 {
            if let Some(o) = run.find(3, false).into_iter().find(|o| o.find != sim::run::Find::Units) {
                let to = run.targets(&o).into_iter().next();
                run.take_find(&o, to.as_ref());
            }
        }
        run.money = 37;
        run.fight = 3;
        run.fork();
        // a fork with a stop on it
        let mut guard = 0;
        while !run.path.iter().any(|n| !n.kind.is_battle()) && guard < 20 {
            run.stopped = false;
            run.fork();
            guard += 1;
        }
        g.run = Some(run.clone());
        set(&mut g, Screen::Fork);
        snap(&mut g, dir, &format!("10_{tag}_fork"), (480, 300));
        // a battle's spoils, a find open
        let mut r2 = run.clone();
        let node = r2.path.iter().find(|n| n.kind.is_battle()).cloned().unwrap();
        let mut elite = node.clone();
        elite.kind = Kind::Elite;
        let rewards = r2.after_battle(&elite, &sim::run::BattleResult { won: true, dead: vec![0], kills: 9, foe_kills: vec![], eaten: vec![], ..Default::default() });
        g.run = Some(r2.clone());
        let list: Vec<(Reward, bool)> = rewards.into_iter().map(|r| (r, false)).collect();
        let find = list.iter().position(|(r, _)| matches!(r, Reward::Find(_))).unwrap_or(0);
        // the battle's summary beside the spoils: a best fighter, a loss
        let first = r2.army.iter().find(|m| !r2.is_leader(m)).map(|m| m.t.clone()).unwrap_or_else(|| r2.army[0].t.clone());
        g.summary = Some(crate::game::Summary { rounds: 11, kills: 9, lost: vec![(first.clone(), 2, cls == Class::Foundry)], best: Some((first, 4)) });
        set(&mut g, Screen::Rewards { list: list.clone(), pick: None });
        snap(&mut g, dir, &format!("11_{tag}_rewards"), (480, 200));
        set(&mut g, Screen::Rewards { list: list.clone(), pick: Some(find) });
        snap(&mut g, dir, &format!("12_{tag}_find"), (480, 280));
        // the artifacts: the bell awoken and its pair made (the anvil), the trap on its way and its pair known (the
        // boots offered); among the spoils the bell's awakening and the boots — the tips over the bar
        let mut r6 = run.clone();
        r6.artifacts = vec![Artifact::Znamya, Artifact::Kolokol, Artifact::Nakovalnya, Artifact::Kapkan];
        r6.wake = vec![0; Artifact::ALL.len()];
        r6.wake[Artifact::Kolokol.idx()] = r6.wake_need(Artifact::Kolokol);
        r6.wake[Artifact::Kapkan.idx()] = 2;
        r6.meet(Artifact::Sapogi);
        g.run = Some(r6);
        let list6 = vec![(Reward::Money(30), false), (Reward::Awoke(Artifact::Kolokol), false), (Reward::Artifact(Artifact::Sapogi), false)];
        set(&mut g, Screen::Rewards { list: list6.clone(), pick: None });
        snap(&mut g, dir, &format!("11c_{tag}_artifacts_trap"), (930, 20));
        set(&mut g, Screen::Rewards { list: list6, pick: None });
        snap(&mut g, dir, &format!("11d_{tag}_artifacts_bell"), (866, 20));
        // a module of the find being given its place (a swarm's mutation is taken at once: there is nowhere to choose)
        if let Some((Reward::Find(offers), _)) = list.get(find) {
            if let Some(o) = offers.iter().find(|o| matches!(o.find, sim::run::Find::Module(_))) {
                set(&mut g, Screen::Rewards { list: list.clone(), pick: None });
                g.targeting = Some(Targeting { offer: o.clone(), from: From::Reward(find) });
                g.ui.opened = g.ui.t;
                snap(&mut g, dir, &format!("12b_{tag}_target"), (180, 200));
                g.targeting = None;
            }
        }
        // a boss beaten: the leader's growth among the spoils, its two cards open
        let mut r5 = run.clone();
        r5.fight = 4;
        let mut boss = node.clone();
        boss.kind = Kind::Boss;
        let spoils = r5.after_battle(&boss, &sim::run::BattleResult { won: true, dead: vec![], kills: 30, foe_kills: vec![], eaten: vec![], ..Default::default() });
        if let Some(gi) = spoils.iter().position(|r| matches!(r, Reward::Growth(_))) {
            g.run = Some(r5);
            let list: Vec<(Reward, bool)> = spoils.into_iter().map(|r| (r, false)).collect();
            set(&mut g, Screen::Rewards { list: list.clone(), pick: None });
            snap(&mut g, dir, &format!("11b_{tag}_boss_rewards"), (480, 200));
            set(&mut g, Screen::Rewards { list, pick: Some(gi) });
            g.ui.opened = g.ui.t;
            snap(&mut g, dir, &format!("12c_{tag}_growth"), (340, 300));
        }
        // the trader
        let mut r3 = run.clone();
        let shop = r3.shop();
        g.run = Some(r3);
        set(&mut g, Screen::Shop(shop));
        snap(&mut g, dir, &format!("13_{tag}_shop"), (370, 200));
        if cls == Class::Swarm {
            // the Devourer's trader: his own pool's mutations on the table
            let mut r = Run::new(Class::Swarm, 2, 7);
            r.money = 37;
            let shop = r.shop();
            g.run = Some(r);
            set(&mut g, Screen::Shop(shop));
            snap(&mut g, dir, "13b_s_shop_devourer", (370, 200));
        }
        // the trader's other side: what it buys back
        let mut r3 = run.clone();
        let shop = r3.shop();
        g.run = Some(r3);
        set(&mut g, Screen::Shop(shop));
        g.shop_sell = true;
        snap(&mut g, dir, &format!("13c_{tag}_shop_sell"), (300, 200));
        g.shop_sell = false;
        // an event of the class, a shared one, then one with what it came to said — under Heat and a curse
        let evs = sim::data::events();
        let ev = evs.iter().position(|e| e.class == Some(cls) && e.leader.is_none() && e.needs.is_none()).unwrap_or(0);
        let mut hot = run.clone();
        hot.heat = 2;
        hot.curses = vec![sim::run::Burden::Greed];
        g.run = Some(hot.clone());
        set(&mut g, Screen::Event { id: ev, done: None });
        snap(&mut g, dir, &format!("14_{tag}_event"), (600, 330));
        // the road's own: an event of each land of the world, one of the leader's
        let keys: &[&str] = if cls == Class::Foundry { &["knight", "wailer", "bear", "heart"] } else { &["convoy", "barrow", "den", "giant"] };
        for key in keys {
            if let Some(id) = evs.iter().position(|e| e.key == *key) {
                set(&mut g, Screen::Event { id, done: None });
                snap(&mut g, dir, &format!("14b_{tag}_event_{key}"), (40, 20));
            }
        }
        let shadow = evs.iter().position(|e| e.key == "shadow").unwrap_or(0);
        set(&mut g, Screen::Event { id: shadow, done: None });
        snap(&mut g, dir, &format!("15_{tag}_event_shadow"), (600, 400));
        let chest = evs.iter().position(|e| e.key == "cursed_chest").unwrap_or(0);
        let mut re = hot.clone();
        let out = re.event_choose(chest, 0);
        let said = crate::screens::event_said(&re, chest, 0, &out);
        g.run = Some(re);
        set(&mut g, Screen::Event { id: chest, done: Some(EventDone { said, rewards: out.rewards, fight: out.fight }) });
        snap(&mut g, dir, &format!("15b_{tag}_event_done"), (40, 20));
        // the camp
        set(&mut g, Screen::Camp { stage: CampStage::Choose, said: String::new() });
        snap(&mut g, dir, &format!("16_{tag}_camp"), (660, 250));
        set(&mut g, Screen::Camp { stage: CampStage::Pick, said: String::new() });
        // the swarm's Hive: its three mutations, as choosing «Мутация» draws them
        if cls == Class::Swarm {
            g.hive = g.run.as_mut().unwrap().camp_mutations();
        }
        snap(&mut g, dir, &format!("17_{tag}_camp_pick"), (480, 260));
        g.hive.clear();
        // the Foundry's workshop: the cells, then a module held over the crucible's rules
        if cls == Class::Foundry {
            let mut r6 = run.clone();
            r6.money = 20;
            g.run = Some(r6.clone());
            set(&mut g, Screen::Camp { stage: CampStage::Workshop { held: None }, said: String::new() });
            g.ui.opened = g.ui.t;
            snap(&mut g, dir, &format!("17b_{tag}_workshop"), (124, 164));
            if let Some(m) = r6.army.iter().position(|m| !m.mods.is_empty()) {
                set(&mut g, Screen::Camp { stage: CampStage::Workshop { held: Some((m, 0)) }, said: String::new() });
                snap(&mut g, dir, &format!("17c_{tag}_workshop_held"), (560, 330));
            }
        }
        // the end
        let mut r4 = run.clone();
        r4.stats.won = 15;
        r4.stats.kills = 214;
        r4.stats.earned = 188;
        r4.stats.lost = 9;
        g.run = Some(r4);
        g.ending = Some(Ending { xp: if tag == "f" { 31 } else { 9 }, opened: vec!["tower".into(), "counter".into(), "mirror".into()], heat_up: if tag == "f" { Some(1) } else { None }, record: None, front: None, legacy: None, ways: vec![] });
        set(&mut g, Screen::End { victory: tag == "f" });
        snap(&mut g, dir, &format!("18_{tag}_end"), (700, 500));
        g.ending = None;
        // the overlays over the fork
        g.run = Some(run.clone());
        set(&mut g, Screen::Fork);
        g.overlays.push(Overlay::Pause);
        snap(&mut g, dir, &format!("20_{tag}_pause"), (420, 290));
        g.overlays.push(Overlay::Settings);
        snap(&mut g, dir, &format!("21_{tag}_settings"), (600, 200));
        g.overlays.clear();
        g.overlays.push(Overlay::Army);
        snap(&mut g, dir, &format!("22_{tag}_army"), (200, 200));
        // a road's enemy looked at closer; «Сдаться?»
        g.overlays.clear();
        if let Some(node) = run.path.iter().find(|n| n.kind.is_battle()) {
            g.open_inspect(crate::text::t("inspect.enemy"), crate::screens::grouped(&node.enemy, true), 0);
            snap(&mut g, dir, &format!("23_{tag}_enemy"), (200, 200));
        }
        g.overlays.clear();
        g.overlays.push(Overlay::Confirm(crate::game::Ask::Surrender));
        snap(&mut g, dir, &format!("24_{tag}_confirm"), (330, 330));
        g.overlays.clear();
        // the help (its keys, its icons), a first-time hint, Alt's names
        g.overlays.push(Overlay::Help);
        g.help_tab = 0;
        snap(&mut g, dir, &format!("25_{tag}_help_keys"), (0, 0));
        g.help_tab = 3;
        snap(&mut g, dir, &format!("26_{tag}_help_icons"), (0, 0));
        g.overlays.clear();
        g.overlays.push(Overlay::Hint(1));
        g.ui.opened = g.ui.t;
        snap(&mut g, dir, &format!("27_{tag}_hint"), (0, 0));
        g.overlays.clear();
        g.ui.alt = true;
        snap(&mut g, dir, &format!("28_{tag}_alt"), (0, 0));
        g.ui.alt = false;
    }
    // crowded: a workshop of twelve golems
    {
        use sim::data;
        use sim::run::{Find, Offer};
        let mut run = Run::new(Class::Foundry, 3, 5);
        let golems = vec![data::strazh(), data::orudie(), data::mudrets(), data::gorn(), data::mekhanik(), data::strazh(), data::orudie(), data::kamenshchik()];
        run.recruit(&Offer { key: "strazh".into(), units: golems, price: 0, find: Find::Units });
        run.money = 30;
        g.run = Some(run);
        set(&mut g, Screen::Camp { stage: CampStage::Workshop { held: None }, said: String::new() });
        g.ui.opened = g.ui.t;
        snap(&mut g, dir, "40_f_workshop_full", (0, 0));
    }
    set(&mut g, Screen::Menu);
    g.overlays.push(Overlay::About);
    snap(&mut g, dir, "05_about", (0, 0));
    // the shutters half shut between two screens, and the fork's cards coming up
    let run = Run::new(Class::Foundry, 0, 3);
    g.run = Some(run);
    set(&mut g, Screen::Fork);
    snap(&mut g, dir, "30_shutters_from", (0, 0));
    let shop = g.run.as_mut().unwrap().shop();
    g.go(Screen::Shop(shop));
    snap_n(&mut g, dir, "31_shutters", (0, 0), 3);
    g.next = None;
    g.fade = 0.0;
    g.ui.entered = g.ui.t;
    snap_n(&mut g, dir, "32_rising", (0, 0), 2);
    // the battlefield: a start army against the world's enemies (CONCEPT.md, «Враги») as the camera follows it — the
    // Father of the Colossus against the Order; the Mother's swarm against the Graveyard, whole; and a battle of hundreds
    // — 600 bugs against the Thicket — whole
    use sim::data;
    let many = |k: &str, n: usize| (0..n).map(|_| data::unit(k)).collect::<Vec<_>>();
    let order = [many("shchitonosets", 4), many("pikiner", 6), many("arbaletchik", 4), many("kapellan", 2)].concat();
    let graveyard = [many("skelet", 18), many("upyr", 6), many("plakalshchitsa", 4), many("kurgannik", 2)].concat();
    let thicket = [many("volk", 60), many("vepr", 20), many("medved", 8), many("voronyo", 30)].concat();
    let rec = crate::playback::record_of(184, &data::start_otets(), &order);
    snap_battle(&mut g, dir, "50_battle", rec, 200.0, 2);
    let rec = crate::playback::record_of(184, &data::start_matka(), &graveyard);
    snap_battle(&mut g, dir, "51_battle_whole", rec, 200.0, 0);
    let mut swarm = vec![];
    for k in 0..600 {
        let form = data::FORMS[k % data::FORMS.len()];
        swarm.push(data::swarm(if k % 6 == 5 { data::Caste::Soldier } else { data::Caste::Worker }, form));
    }
    let rec = crate::playback::record_of(7, &swarm, &thicket);
    snap_battle(&mut g, dir, "52_battle_hundreds", rec, 60.0, 0);
    // the factions' bosses with their escorts (run.ron) on a boss's ground, close: the Master of the Order against the
    // Father of the Colossus, the Necromancer against the Mother's swarm, the Master of the Thicket against forges
    let bosses = [
        ("64_boss_order", ["magistr", "shchitonosets", "shchitonosets", "kapellan"], data::start_otets()),
        ("65_boss_graveyard", ["nekromant", "kurgannik", "skelet", "skelet"], data::start_matka()),
        ("66_boss_thicket", ["khozyain", "volk", "volk", "medved"], (0..6).map(|_| data::gorn()).collect::<Vec<_>>()),
    ];
    for (name, keys, own) in bosses {
        let foe: Vec<_> = keys.iter().map(|k| data::unit(k)).collect();
        let mut rec = crate::playback::record_of(31, &own, &foe);
        rec.ground = 2;
        snap_battle(&mut g, dir, name, rec, 0.4 * crate::playback::FR as f32, 1);
    }
    // the Mother's swarm on the field: weavers (her first form) with the live-born's and the foundling's organs on them —
    // webs, larvae out of the fallen and behind the enemy's lines
    let mut r = Run::new(Class::Swarm, 0, 5);
    for k in ["m_spinner", "m_vivi", "m_nest"] {
        r.mutate(k);
    }
    let foe = Run::new(Class::Swarm, 0, 513).enemy_of(Kind::Fight, 150.0).0;
    let rec = crate::playback::record_of(11, &foe, &r.fighters().0);
    snap_battle(&mut g, dir, "53_battle_doctrines", rec, 6.0 * crate::playback::FR as f32 + 22.0, 2);
    // the Hive Mind's mirage (ghost twins) and the Plague's puppets (fallen golems worked by larvae)
    let mut r = Run::new(Class::Swarm, 1, 5);
    r.mutate("m_mirage");
    let rec = crate::playback::record_of(11, &foe, &r.fighters().0);
    snap_battle(&mut g, dir, "54_battle_mirage", rec, crate::playback::FR as f32 + 8.0, 1);
    let mut r = Run::new(Class::Swarm, 3, 5);
    r.mutate("m_puppet");
    let rec = crate::playback::record_of(11, &foe, &r.fighters().0);
    let rise = rec.rounds.iter().position(|rd| rd.events.iter().any(|e| matches!(e, sim::Event::Summon { u } if rec.units[*u].puppet))).unwrap_or(5);
    snap_battle(&mut g, dir, "55_battle_puppet", rec, (rise as f32 + 1.0) * crate::playback::FR as f32 + 22.0, 2);
    // what is on the bodies: the Plague's swarm with spores, rot and carriers against forges — fire on the burning, the
    // glyphs of the infected, the webbed, the blinded, the marked over their heads; the round with the most kinds
    let mut r = Run::new(Class::Swarm, 3, 5);
    for k in ["m_spores", "m_blister", "m_call"] {
        r.mutate(k);
    }
    let forges: Vec<_> = (0..10).map(|k| [data::gorn(), data::gorn(), data::strazh(), data::mudrets(), data::orudie()][k % 5].clone()).collect();
    let mut rec = crate::playback::record_of(17, &forges, &r.fighters().0);
    rec.ground = 1; // on an elite's ground
    let kinds = |k: usize| rec.rounds[k].after.iter().filter(|s| s.alive).fold(0u16, |m, s| m | s.flags).count_ones() * 100
        + rec.rounds[k].after.iter().filter(|s| s.alive && s.flags != 0).count() as u32;
    let busy = (0..rec.rounds.len()).max_by_key(|&k| kinds(k)).unwrap_or(0);
    snap_battle(&mut g, dir, "56_battle_states", rec, busy as f32 * crate::playback::FR as f32 + 20.0, 2);
    // fire against the swarm: the Mother's swarm meets six forges; the round with the most of it burning
    let gorns: Vec<_> = (0..6).map(|_| data::gorn()).collect();
    let mut rec = crate::playback::record_of(23, &gorns, &data::start_matka());
    rec.ground = 2; // on a boss's ground
    let lit = |k: usize| rec.rounds[k].after.iter().filter(|s| s.alive && s.flags & crate::playback::S_BURN != 0).count();
    let busy = (0..rec.rounds.len()).max_by_key(|&k| lit(k)).unwrap_or(0);
    snap_battle(&mut g, dir, "57_battle_fire", rec, busy as f32 * crate::playback::FR as f32 + 30.0, 2);
    // what goes off: the Colossus shakes the ground, the Sage's fireball flies, the Gun's grapeshot, the forges'
    // flame; the swarm's spitters' gobs and fireflies' flashes — each at the first moment it goes off
    use sim::model::Ability;
    let mut sage = data::mudrets();
    sage.abilities.push(Ability::Fireball { every: 2, die: 6, bonus: 2, range: 5 });
    let mut gun = data::orudie();
    gun.abilities.push(Ability::PointBlank);
    let mut colossus = data::otets_kolossa();
    colossus.abilities.retain(|a| !matches!(a, Ability::Quake { .. }));
    colossus.abilities.push(Ability::Quake { every: 2, die: 8, bonus: 2, radius: 1 }); // grown: every second round
    let foundry = vec![colossus, sage.clone(), sage, gun.clone(), gun, data::gorn(), data::gorn(), data::strazh()];
    let mut bugs = vec![];
    for k in 0..48 {
        let form = [data::Form::Ant, data::Form::Spitter, data::Form::Firefly, data::Form::Ant][k % 4];
        bugs.push(data::swarm(data::Caste::Worker, form));
    }
    let rec = crate::playback::record_of(29, &foundry, &bugs);
    let first = |want: sim::Cast| {
        (0..rec.rounds.len()).flat_map(|r| rec.moments(r)).find(|m| matches!(m.ev, sim::Event::Cast { kind, .. } if kind == want)).map(|m| m.frame)
    };
    // the workshop's work seen in battle: golems with their modules on them, as the battle begins
    let mut kit = vec![];
    for (mut t, mods) in [
        (data::mudrets(), vec![("fireball", 3), ("overload", 1)]),
        (data::orudie(), vec![("mortar", 2), ("long", 1)]),
        (data::orudie(), vec![("canister", 3)]),
        (data::mekhanik(), vec![("repair", 2)]),
        (data::strazh(), vec![("plates", 2), ("counter", 1)]),
        (data::strazh(), vec![("tower", 3)]),
    ] {
        t.mods = mods.into_iter().map(|(k, l)| (k.to_string(), l)).collect();
        kit.push(t);
    }
    let rec = crate::playback::record_of(31, &kit, &bugs);
    snap_battle(&mut g, dir, "62_battle_modules", rec, 4.0, 2);
    // the same golems on the right, as the swarm's player meets them: mirrored, their modules with them
    let rec = crate::playback::record_of(31, &bugs, &kit);
    snap_battle(&mut g, dir, "63_battle_modules_right", rec, 4.0, 2);
    for (name, want, after) in [("58_battle_fireball", sim::Cast::Fireball, 5), ("59_battle_quake", sim::Cast::Quake, 6), ("60_battle_spit", sim::Cast::Spit, 9),
                                ("61_battle_grapeshot", sim::Cast::PointBlank, 4)] {
        if let Some(f) = first(want) {
            let rec = crate::playback::record_of(29, &foundry, &bugs);
            snap_battle(&mut g, dir, name, rec, (f + after) as f32, 2);
        }
    }

}

/// Each leader's own thing in a battle, at the moment it happens (`--leaders dir`): the Colossus's hurl in the air,
/// the Inventor's net crackling, the Maniac's trophy, the Architect's walls, the Mother's larva turning, the Hive Mind's
/// swap, the Devourer swallowing, the Plague's infection passing on.
pub fn leaders(demo: Demo, dir: &str) {
    use crate::playback::{record_of, FR};
    use sim::battle::{Cast, Event};
    use sim::data::{army, start_izobretatel, start_manyak, start_otets, start_zodchiy};
    std::fs::create_dir_all(dir).expect("dir");
    let mut g = Game::new(demo);
    type Pick = fn(&Event) -> bool;
    type Case = (&'static str, fn() -> Vec<sim::model::Template>, &'static str, Pick, f32);
    let cases: [Case; 8] = [
        ("64_hurl", start_otets, "start_matka", |e| matches!(e, Event::Thrown { .. }), 4.0),
        ("65_tesla", start_izobretatel, "start_matka", |e| matches!(e, Event::Arc { .. }), 2.0),
        ("66_trophy", start_manyak, "start_matka", |e| matches!(e, Event::Cast { kind: Cast::Trophy, .. }), 3.0),
        ("67_walls", start_zodchiy, "start_matka", |e| matches!(e, Event::Cast { kind: Cast::Lay, .. }), 40.0),
        ("68_metamorph", start_zodchiy, "start_matka", |e| matches!(e, Event::Morph { .. }), 4.0),
        ("69_swap", start_zodchiy, "start_razum", |e| matches!(e, Event::Swap { .. }), 3.0),
        ("70_swallow", start_izobretatel, "start_pozhiratel", |e| matches!(e, Event::Swallow { .. }), 3.0),
        ("71_contagion", start_otets, "start_kukushka", |e| matches!(e, Event::Cast { kind: Cast::Contagion, .. }), 3.0),
    ];
    for (name, a, b, pick, after) in cases {
        let mut found = None;
        for seed in 0..40 {
            let rec = record_of(seed, &a(), &army(b));
            let hit = (0..rec.rounds.len()).find_map(|r| rec.moments(r).into_iter().find(|m| pick(&m.ev)).map(|m| m.frame));
            if let Some(f) = hit {
                found = Some((rec, f));
                break;
            }
        }
        match found {
            Some((rec, f)) => snap_battle(&mut g, dir, name, rec, f as f32 + after, 2),
            None => println!("{name}: not seen in 40 battles"),
        }
    }
    let _ = FR;
    field(&mut g, dir);
}

/// The field as a party to the fight: lightning through the slime, oil burning, a storm, an earthquake's crack, the
/// night, bodies bowled over.
fn field(g: &mut Game, dir: &str) {
    use crate::playback::{record_in, Record, FR};
    use sim::battle::Event;
    use sim::data::{army, gorn, mudrets, orudie, start_izobretatel, start_manyak, start_otets, start_zodchiy, strazh};
    use sim::model::Weather;
    type Find = fn(&Record) -> Option<i32>;
    type Case = (&'static str, fn() -> Vec<sim::model::Template>, &'static str, Weather, Find);
    let cases: [Case; 6] = [
        ("72_slime_surge", start_izobretatel, "start_matka", Weather::Clear, |rec| {
            (0..rec.rounds.len()).find_map(|r| rec.moments(r).into_iter().find(|m| matches!(m.ev, Event::Surge { .. })).map(|m| m.frame + 2))
        }),
        ("73_oil_fire", || vec![gorn(), gorn(), gorn(), strazh(), mudrets(), orudie()], "start_matka", Weather::Clear, |rec| {
            (0..rec.rounds.len()).find(|&r| rec.rounds[r].flames.iter().filter(|&&f| f > 0).count() >= 3).map(|r| (r as i32 + 1) * FR - 2)
        }),
        ("74_storm", start_otets, "start_matka", Weather::Storm, |rec| {
            (0..rec.rounds.len()).find_map(|r| rec.moments(r).into_iter().find(|m| matches!(m.ev, Event::Strike { .. })).map(|m| m.frame + 1))
        }),
        ("75_quake", start_zodchiy, "start_matka", Weather::Quake, |rec| {
            (0..rec.rounds.len()).find_map(|r| rec.moments(r).into_iter().find(|m| matches!(m.ev, Event::Rift { .. })).map(|m| m.frame + 8))
        }),
        ("76_night", start_manyak, "start_matka", Weather::Night, |rec| Some((3 * FR + 18).min(rec.frames() - 1))),
        ("77_bowling", start_otets, "start_matka", Weather::Clear, |rec| {
            (0..rec.rounds.len()).find_map(|r| rec.moments(r).into_iter().find(|m| matches!(m.ev, Event::Bump { .. })).map(|m| m.frame + 1))
        }),
    ];
    for (name, a, b, weather, find) in cases {
        let mut found = None;
        for seed in 0..40 {
            let rec = record_in(seed, &a(), &army(b), weather);
            if let Some(f) = find(&rec) {
                found = Some((rec, f));
                break;
            }
        }
        match found {
            Some((rec, f)) => snap_battle(g, dir, name, rec, f as f32, 1),
            None => println!("{name}: not seen in 40 battles"),
        }
    }
}

/// The defense on the screen (`--defense dir`): a base of each class raised by the sim's bot over a few waves, then
/// seen in battle with a building's card under the mouse, a building being placed, one picked, a wave's account, the
/// trader's stall, the growth, the lull after the boss (its deeds, the sortie, the scouting, the workshop or the molt,
/// the building shift on the field), the end.
pub fn defense(demo: Demo, dir: &str) {
    use crate::defense::Panel;
    std::fs::create_dir_all(dir).expect("dir");
    let mut g = Game::new(demo);
    g.settings.hints = false;
    // on frontiers with land: the ford's river, the pass's rock
    g.profile = crate::game::Profile::all_open();
    for (cls, leader, tag, front) in [(Class::Foundry, 0, "foundry", "brod"), (Class::Swarm, 0, "swarm", "pereval")] {
        g.front = front.into();
        g.new_defense(cls, leader);
        g.pending_def = Some((cls, leader, 11));
        for _ in 0..12 {
            g.step_fade(0.05);
        }
        g.demo.view.speed = 4;
        let (mut told, mut trader, mut growth, mut lulled) = (false, false, false, false);
        let (mut ticks, mut seen) = (0, 0);
        while ticks < 30_000 {
            ticks += 1;
            g.tick();
            if !matches!(g.screen, Screen::Defense) {
                break;
            }
            let l = g.live.as_deref_mut().unwrap();
            if !g.demo.view.paused {
                // the bot acts in the battle too, a round in eight (it casts, mends, builds as the sim's bot does)
                let shown = l.d.bt.round;
                if shown >= seen + 8 {
                    seen = shown;
                    l.d_mut().bot();
                }
                continue;
            }
            // a wave broken: the bot builds; the first account, trader and growth seen
            if !told && l.d.broken >= 2 {
                told = true;
                g.ui.t += 0.5;
                def_snap(&mut g, dir, &format!("81_def_{tag}_told"), (480, 300), None);
            }
            let l = g.live.as_deref_mut().unwrap();
            if !growth && l.panel == Panel::Growth {
                growth = true;
                def_snap(&mut g, dir, &format!("85_def_{tag}_growth"), (480, 250), None);
            }
            let l = g.live.as_deref_mut().unwrap();
            if !trader && l.d.shop.is_some() {
                trader = true;
                l.panel = Panel::Trader;
                def_snap(&mut g, dir, &format!("84_def_{tag}_trader"), (300, 200), None);
            }
            let l = g.live.as_deref_mut().unwrap();
            if !l.d.growth.is_empty() {
                let k = l.d.growth[0].clone();
                l.d_mut().order(sim::defense::Order::Grow { key: k });
            }
            if !lulled && l.d.lull.is_some() {
                lulled = true;
                lull_snaps(&mut g, dir, tag);
            }
            let l = g.live.as_deref_mut().unwrap();
            l.panel = Panel::None;
            l.told = None;
            l.d_mut().bot();
            l.field = false;
            g.demo.view.paused = false;
            if lulled && l.d.lull.is_none() && l.d.wave > l.d.broken {
                break;
            }
        }
        // a moment of battle: a wave on the field, the first building's card under the mouse
        for _ in 0..150 {
            g.tick();
            if g.demo.view.paused {
                break;
            }
        }
        g.demo.view.paused = true;
        // the hero's trials under the top bar: no way of his open yet
        let ways = std::mem::take(&mut g.profile.ways);
        def_snap(&mut g, dir, &format!("80_def_{tag}_battle"), (48, 490), None);
        def_snap(&mut g, dir, &format!("80b_def_{tag}_trial"), (60, 56), None);
        // the first defense's lessons: the buildings at the bottom, the hero's trials, the army (its target framed)
        // (the Father casts nothing: his army's lesson never comes)
        let lessons = [(crate::game::hint::BUILD, "build"), (crate::game::hint::TRIALS, "trials"), (crate::game::hint::ARMY, "army")];
        for (h, name) in lessons.into_iter().filter(|&(h, _)| h != crate::game::hint::ARMY || cls == Class::Swarm) {
            g.overlays.push(crate::game::Overlay::Hint(h));
            g.ui.opened = g.ui.t - 1.0;
            def_snap(&mut g, dir, &format!("80c_def_{tag}_lesson_{name}"), (900, 30), None);
            g.overlays.clear();
        }
        g.profile.ways = ways;
        // a building being placed by the core
        let l = g.live.as_deref_mut().unwrap();
        let key = l.d.buildable().into_iter().find(|b| !b.core && !b.mine && b.leader.is_none()).map(|b| b.key.clone()).unwrap();
        l.d_mut().run.money += 200;
        let core = l.d.bt.units[l.d.core()].clone();
        let f = sim::battle::footprint(sim::data::building(&key).body.size);
        let (cx, cy) = (core.x + core.fp(), core.y);
        let (x, y) = (0..12).flat_map(|dx| (-4..6).map(move |dy| (cx + dx, cy + dy))).find(|&(x, y)| l.d.can_build(&key, x, y)).unwrap_or((cx + 1, cy));
        let spot = crate::playback::Record::spot(x, y, f);
        l.placing = Some(key);
        def_snap(&mut g, dir, &format!("82_def_{tag}_place"), (300, 250), Some(spot));
        // a building picked: its panel, the mouse on its button
        let l = g.live.as_deref_mut().unwrap();
        l.placing = None;
        // a clutch (its store of eggs) or the store (the longest words): else the last built
        let long = l.d.buildings.iter().position(|b| (b.key == "kladka" || b.key == "sklad") && !b.ruined);
        l.picked = Some(long.unwrap_or(l.d.buildings.len().saturating_sub(1).max(1).min(l.d.buildings.len() - 1)));
        def_snap(&mut g, dir, &format!("83_def_{tag}_picked"), (870, 420), None);
        // a building at I: its two forks to choose from, the second's words under the mouse
        let l = g.live.as_deref_mut().unwrap();
        if let Some(b) = (1..l.d.buildings.len()).find(|&b| l.d.buildings[b].level == 1 && !l.d.buildings[b].ruined && !sim::data::building(&l.d.buildings[b].key).forks.is_empty()) {
            l.picked = Some(b);
            def_snap(&mut g, dir, &format!("83b_def_{tag}_fork"), (870, 400), None);
        }
        // the help's pages over the defense: the keys, the battle, the defense
        for k in 0..3 {
            g.overlays.push(Overlay::Help);
            g.help_tab = k;
            def_snap(&mut g, dir, &format!("85_def_{tag}_help_{k}"), (0, 0), None);
            g.overlays.clear();
        }
        // put away and being taken up again: the screen that waits
        let (tx, got) = std::sync::mpsc::channel();
        g.resuming = Some(crate::game::Resuming { got, done: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(40)), to: 100 });
        let live = g.live.take();
        def_snap(&mut g, dir, &format!("87_def_{tag}_resuming"), (480, 400), None);
        g.resuming = None;
        drop(tx);
        g.live = live;
        // the end: given up
        let l = g.live.as_deref_mut().unwrap();
        l.picked = None;
        let saved = l.saved();
        g.surrender();
        for _ in 0..12 {
            g.step_fade(0.05);
        }
        snap(&mut g, dir, &format!("86_def_{tag}_end"), (700, 490));
        set(&mut g, Screen::Menu);
        g.live = None;
        // the menu with a defense put away
        g.def_save = Some(saved);
        snap(&mut g, dir, &format!("88_def_{tag}_menu"), (400, 470));
        g.def_save = None;
    }
}

/// The lull's pages: the deeds (the mouse on the sortie), the sortie and what came of it, the scouting, the workshop
/// (the molt), the building shift on the field with a building picked — each from the lull as it began.
fn lull_snaps(g: &mut Game, dir: &str, tag: &str) {
    use crate::defense::{Act, Page};
    use sim::defense::Shift;
    let keep = g.live.as_deref().unwrap().d.clone();
    let l = g.live.as_deref_mut().unwrap();
    l.told = None;
    l.open_lull();
    def_snap(g, dir, &format!("89_def_{tag}_lull"), (480, 220), None);
    g.defense_act(Act::Shift(Shift::Sortie));
    def_snap(g, dir, &format!("90_def_{tag}_sortie"), (640, 420), None);
    let n = {
        let l = g.live.as_deref().unwrap();
        l.d.sortie_options(&l.squad, l.brood).len()
    };
    g.defense_act(Act::Sortie(n.saturating_sub(1)));
    def_snap(g, dir, &format!("91_def_{tag}_sortie_done"), (480, 400), None);
    g.defense_act(Act::Page(Page::Deeds));
    g.defense_act(Act::Shift(Shift::Scout));
    def_snap(g, dir, &format!("92_def_{tag}_scout"), (300, 300), None);
    g.defense_act(Act::Page(Page::Deeds));
    g.defense_act(Act::Shift(Shift::Workshop));
    def_snap(g, dir, &format!("93_def_{tag}_workshop"), (200, 200), None);
    // again from the lull's beginning: the building shift, a building picked on the field
    let l = g.live.as_deref_mut().unwrap();
    *l.d_mut() = keep.clone();
    l.open_lull();
    g.defense_act(Act::Shift(Shift::Build));
    let l = g.live.as_deref_mut().unwrap();
    l.picked = (1..l.d.buildings.len()).rev().find(|&b| l.d.can_demolish(b) && !l.d.buildings[b].ruined).or_else(|| (1..l.d.buildings.len()).find(|&b| l.d.can_demolish(b)));
    def_snap(g, dir, &format!("94_def_{tag}_lull_build"), (820, 300), None);
    let l = g.live.as_deref_mut().unwrap();
    *l.d_mut() = keep;
    l.picked = None;
    l.field = false;
    l.open_lull();
}

/// The defense's screen as the window puts it together: the field under the whole-field camera, the bars and panels
/// over it; the mouse at `mouse` on the 960×540 layout, and over the field's point `field` if given.
fn def_snap(g: &mut Game, dir: &str, name: &str, mouse: (i32, i32), field: Option<(f32, f32)>) {
    use crate::render::{self, FH, FW};
    let (ow, oh) = out();
    let fr = Frame::fit(ow, oh).over(FW, FH);
    g.ui.mouse_at(mouse.0 + (fr.cw - W) / 2, mouse.1 + (fr.ch - H) / 2);
    let cam = camera::at_level(&g.demo.rec, g.demo.view.frame, &fr, 0, &crate::game::ZOOMS);
    g.field_mouse = field.or_else(|| {
        let (w, h) = (fr.w as f32, fr.h as f32);
        let (px, py) = ((mouse.0 + (fr.cw - W) / 2) as f32 * fr.hud_scale as f32 + fr.hud_x0 as f32, (mouse.1 + (fr.ch - H) / 2) as f32 * fr.hud_scale as f32 + fr.hud_y0 as f32);
        Some((cam.cx - fr.fx0 as f32 + (px - w / 2.0) / cam.z, cam.cy - fr.fy0 as f32 + (py - h / 2.0) / cam.z))
    });
    let mut field = Image::new(fr.fw, fr.fh);
    let mut hud = Image::clear(fr.cw, fr.ch);
    for _ in 0..12 {
        hud = Image::clear(fr.cw, fr.ch);
        g.step_fade(0.05);
        g.draw_ui(&mut hud);
        g.ui.end(0.05);
    }
    render::draw_field(&mut field, &g.demo.assets, &g.demo.rec, &g.demo.sparks, &g.demo.view);
    picture(&field, &hud, cam, 1.0, &fr).save(&Path::new(dir).join(format!("{name}.png"))).expect("save");
    println!("{dir}/{name}.png");
}
