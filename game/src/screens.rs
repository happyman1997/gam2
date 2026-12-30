//! How each screen looks and what its controls do (the states are game.rs). The layouts follow the mockups
//! (docs/ART.md: the menu, the class, the leader, the camp, the trader…); the screens between battles take their
//! shape from the genre's way — the spoils a column of rows to take one by one, a find a choice of three cards with a
//! way to pass, the trader a counter of goods with their prices under them, an event a picture and a choice — but
//! are built of the game's own forge iron and brass (the Foundry) or chitin and acid (the swarm).
//!
//! A screen draws itself and answers its controls in one go (ui.rs); what a control does to the run is an `Act`,
//! applied when the frame is drawn.

use crate::assets::{Align, Assets};
use crate::game::{Ask, CampStage, From, Game, Overlay, Screen, Targeting};
use crate::gfx::Image;
use crate::text::{t, t_of, tf};
use crate::ui::{self, cell, At, heading, para, plate, text, Key, Rect, Ui, ACID, ACID2, BLUE, BRASS, EDGE, GOLD, INK, MUTED, PALE, RED, TITLE_F, TITLE_S, VIOLET};
use sim::model::{Ability, Dmg, Template};
use sim::run::{form_of, Artifact, Burden, Class, Effect, Find, Kind, Offer, Pair, Reward, Run, Target, FIGHTS};

pub enum Act {
    NewRun,
    /// A run of old saved taken up again (the tests walk its screens).
    #[cfg_attr(not(test), allow(dead_code))]
    Continue,
    /// The defense put away taken up again.
    ContinueDefense,
    Settings,
    /// What is open and what is shut (from the menu, the end of a run).
    Unlocks,
    /// The level of Heat on the leaders' screen a step up or down.
    Heat(i32),
    About,
    Quit,
    ToClass,
    ToLeaders(Class),
    ToMenu,
    /// A run of old begun (the tests walk its screens; stage 4 takes them up again for the lull and the sorties).
    #[cfg_attr(not(test), allow(dead_code))]
    StartRun(Class, usize),
    /// The defense begun for a class's leader on the frontier chosen (`Game::front`; the map starts it).
    StartDefense(Class, usize),
    /// The map of the frontiers for a class's leader; a frontier on it chosen; back to the leaders.
    ToMap(Class, usize),
    PickFront(String),
    /// The legacy the next defense takes (none: without).
    PickLegacy(Option<String>),
    /// The way the next defense goes by (none: without).
    PickWay(Option<String>),
    BackToLeaders(Class, usize),
    Road(usize),
    Take(usize),
    OpenFind(usize),
    /// The camp's workshop opened (the Foundry).
    Workshop,
    /// A roster opened to look at: its title, its rows, the row picked first.
    Inspect(String, Vec<SheetItem>, usize),
    /// The help opened; its page turned.
    Help,
    HelpTab(usize),
    /// A first-time hint read.
    HintDone(u8),
    /// «Are you sure?» asked; the answer yes.
    Ask(Ask),
    Confirmed(Ask),
    /// A body of the army picked to see its sheet (its row); the army's list scrolled (rows).
    ArmySel(usize),
    ArmyScroll(i32),
    /// The picked body's sheet scrolled (lines).
    SheetScroll(i32),
    /// A cell of a golem clicked in the workshop: (member, cell).
    Socket(usize, usize),
    Pick(usize, Option<usize>),
    LeaveRewards,
    BuyOffer(usize),
    BuyArtifact(usize),
    BuyService,
    LeaveStop,
    /// The trader: the goods drawn anew; the stall turned to selling and back; an artifact of the army sold (its
    /// index); a mutation digested (its index in `Run::mutations`); the whetting begun (a golem to pick).
    Reroll,
    SellMode,
    Sell(usize),
    Digest(usize),
    Whet,
    EventChoose(usize),
    /// The event's outcome read: on to its ambush, its spoils, or the next fork.
    LeaveEvent,
    CampRest,
    CampUp,
    CampPick(usize),
    CampBack,
    Place(Target),
    CancelTarget,
    CloseFind,
    Resume,
    Army,
    CloseOverlay,
    /// A slider of the loudness (0 — the whole game's, 1 — the battle's, 2 — the interface's) a notch up or down.
    Volume(u8, i32),
    Fullscreen,
    Camera,
    UiScale,
    Speed,
    /// The first-time hints off, or on again from the start.
    Hints,
    /// The next language there are words for.
    Lang,
}

/// A find that goes onto the whole swarm at once (a found mutation): no place to choose.
fn whole_swarm(run: &Run, o: &Offer) -> bool {
    matches!(o.find, Find::Mutation(_)) && matches!(run.targets(o).as_slice(), [sim::run::Target::Form(f)] if f == sim::run::SWARM)
}

fn cols(c: Class) -> ([u8; 3], [u8; 3]) {
    match c {
        Class::Foundry => TITLE_F,
        Class::Swarm => TITLE_S,
    }
}

fn ci(c: Class) -> usize {
    match c {
        Class::Foundry => 0,
        Class::Swarm => 1,
    }
}

fn currency_icon(c: Class) -> &'static str {
    match c {
        Class::Foundry => "glyph/металл",
        Class::Swarm => "glyph/биомасса",
    }
}

/// An artifact's icon (the kit's atlas, 16 px a cell) at k×.
pub(crate) fn artifact_icon(ui: &mut Ui, cv: &mut Image, a: &Assets, art: Artifact, x: i32, y: i32, k: i32) {
    let idx = Artifact::ALL.iter().position(|&x| x == art).unwrap_or(0) as i32;
    if ui.alt {
        ui.named.push((x + 8 * k, y + 16 * k, 16 * k, format!("art:{}", art.key())));
    }
    let Some(p) = a.ui.get("foundry/artifacts") else { return };
    if k == 1 {
        cv.blit_region(&p.img, idx * 16, 0, 16, 16, x, y, false, 1.0);
    } else {
        let key = format!("art:{idx}:{k}");
        let _ = key;
        let img = p.img.crop(idx * 16, 0, 16, 16).scaled(k);
        cv.blit(&img, x, y, false, 1.0);
    }
    let _ = ui;
}

/// What an artifact does, its numbers in.
fn art_line(art: Artifact) -> String {
    tf(&format!("art.{}.l", art.key()), &[("n", &sim::battle::SMOKE)])
}

/// An artifact's tip: what it does; its awakening — what it must do in the run's battles and how much of it is done,
/// or, awoken, what it does now; its pair — made, known (its other half named) or hidden.
pub(crate) fn artifact_tip(run: &Run, art: Artifact) -> Vec<(String, [u8; 3])> {
    let k = art.key();
    let name = t(&format!("art.{k}"));
    let woke = run.awake(art);
    let mut v = vec![(if woke { tf("art.tip.awoken", &[("name", &name)]) } else { name }, GOLD), (art_line(art), INK)];
    if woke {
        v.push((tf("art.tip.now", &[("w", &t(&format!("art.{k}.w")))]), ACID2));
    } else {
        let cond = t(&format!("art.{k}.c"));
        let need = run.wake_need(art);
        let line = if run.artifacts.contains(&art) {
            tf("art.tip.wake", &[("c", &cond), ("n", &run.wake_have(art).min(need)), ("need", &need)])
        } else {
            tf("art.tip.wake.new", &[("c", &cond), ("need", &need)])
        };
        v.push((line, MUTED));
        v.push((tf("art.tip.then", &[("w", &t(&format!("art.{k}.w")))]), MUTED));
    }
    let p = Pair::of(art);
    let pair = t(&format!("pair.{}", p.key()));
    if run.pairs().contains(&p) {
        v.push((tf("art.tip.pair.made", &[("pair", &pair), ("l", &t(&format!("pair.{}.l", p.key())))]), BLUE));
    } else if run.knows(p) {
        let other = t(&format!("art.{}", art.partner().key()));
        v.push((tf("art.tip.pair.known", &[("other", &other), ("pair", &pair), ("l", &t(&format!("pair.{}.l", p.key())))]), MUTED));
    } else {
        v.push((t("art.tip.pair.hidden"), PALE));
    }
    v
}

/// An artifact in a socket of the top: awoken — the awoken socket; not yet — a thin bar under it, how far it is.
fn artifact_socket(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, art: Artifact, x: i32, y: i32) {
    let cls = run.class;
    let woke = run.awake(art);
    let sock = match (cls, woke) {
        (Class::Foundry, false) => "foundry/artifact_socket_normal",
        (Class::Foundry, true) => "foundry/artifact_socket_awake",
        (Class::Swarm, false) => "swarm/artifact_cell_normal",
        (Class::Swarm, true) => "swarm/artifact_cell_awake",
    };
    ui.put(cv, a, sock, x, y, 1.0);
    artifact_icon(ui, cv, a, art, x + if cls == Class::Foundry { 6 } else { 8 }, y + 6, 1);
    if !woke {
        let need = run.wake_need(art).max(1);
        let w = (run.wake_have(art).min(need) * 20 / need) as i32;
        cv.fill(x + 4, y + 30, 20, 2, [16, 12, 16, 220]);
        if w > 0 {
            cv.fill(x + 4, y + 30, w, 2, [GOLD[0], GOLD[1], GOLD[2], 255]);
        }
    }
}

/// What an ability is called (a module's name, a trait's).
pub fn ability_name(ab: &Ability) -> String {
    let k = match ab {
        Ability::Volley { .. } => "ab.volley",
        Ability::Repair { .. } => "ab.repair",
        Ability::Bolt { dmg: Dmg::Shock, .. } => "ab.bolt_shock",
        Ability::Bolt { .. } => "ab.bolt_blunt",
        Ability::Flail => "ab.flail",
        Ability::Plates(_) => "ab.plates",
        Ability::PointBlank => "ab.pointblank",
        Ability::Intercept => "ab.intercept",
        Ability::Flash { .. } => "ab.flash",
        Ability::Spit { .. } => "ab.spit",
        Ability::Brood { .. } => "ab.brood",
        Ability::Mark { .. } => "ab.mark",
        Ability::Overload { .. } => "ab.overload",
        Ability::Fireball { .. } => "ab.fireball",
        Ability::Quake { .. } => "ab.quake",
        Ability::Augment => "ab.augment",
        Ability::Tinker { .. } => "ab.tinker",
        Ability::Hurl { .. } => "ab.hurl",
        Ability::Blueprint { .. } => "ab.blueprint",
        Ability::Lay { .. } => "ab.lay",
        Ability::Swap { .. } => "ab.swap",
        Ability::Capture { .. } => "ab.capture",
        Ability::Swallow { .. } => "ab.swallow",
        Ability::Pandemic { .. } => "ab.pandemic",
        Ability::Raise { .. } => "ab.raise",
        Ability::Call { .. } => "ab.call",
        Ability::Turret { .. } => "ab.turret",
        Ability::Claw { .. } => "ab.claw",
        Ability::Rockets { .. } => "ab.rockets",
        Ability::Harpoon { .. } => "ab.harpoon",
        Ability::Piledriver { .. } => "ab.piledriver",
        Ability::Magnet { .. } => "ab.magnet",
        Ability::Lightning { .. } => "ab.lightning",
        Ability::Discharge { .. } => "ab.discharge",
        Ability::Firewall { .. } => "ab.firewall",
        Ability::Blades { .. } => "ab.blades",
        Ability::Whistle { .. } => "ab.whistle",
        Ability::Breath { .. } => "ab.breath",
        Ability::Bomb { .. } => "ab.bomb",
        Ability::Grease { .. } => "ab.grease",
        Ability::Weld { .. } => "ab.weld",
        Ability::OilTank { .. } => "ab.oiltank",
        Ability::Hoist { .. } => "ab.hoist",
    };
    t(k)
}

/// The portrait of a body for a card: the larger one baked for cards, else its battle sprite twice as large.
#[allow(clippy::too_many_arguments)]
fn portrait(ui: &mut Ui, cv: &mut Image, a: &Assets, t: &Template, gx: i32, gy: i32, alpha: f32, flip: bool) {
    let base = &crate::render::look(&t.name, &t.mods);
    let key = format!("portrait/{base}");
    if a.sprites.contains_key(&key) {
        ui.sprite_k(cv, a, &key, gx, gy, 1, flip, alpha);
        return;
    }
    let tries = [format!("{base}_{}_idle", t.size), format!("{base}_0_idle"), format!("{base}_idle"), "Пожиратель_0_idle".to_string()];
    for k in tries {
        if a.sprites.contains_key(&k) {
            let big = a.sprites[&k].img.h > 60;
            let scale = if big { 1 } else { 2 };
            ui.sprite_k(cv, a, &k, gx, gy, scale, flip, alpha);
            organs(ui, cv, a, t, &k, gx, gy, scale, flip, alpha);
            return;
        }
    }
}

/// A swarm body's organs — its later mutations, each a layer (sprites/mod/…) — over its sprite `key` (…_idle).
#[allow(clippy::too_many_arguments)]
fn organs(ui: &mut Ui, cv: &mut Image, a: &Assets, t: &Template, key: &str, gx: i32, gy: i32, scale: i32, flip: bool, alpha: f32) {
    if t.golem || t.mods.is_empty() {
        return;
    }
    let Some(prefix) = key.strip_suffix("_idle") else { return };
    for (m, lvl) in crate::render::layered(&t.mods) {
        ui.sprite_k(cv, a, &format!("mod/{prefix}_{m}_{lvl}_idle"), gx, gy, scale, flip, alpha);
    }
}

/// How tall a body's small battle sprite stands over its feet.
fn small_height(a: &Assets, t: &Template) -> i32 {
    let n = &crate::render::look(&t.name, &t.mods);
    [format!("{n}_{}_idle", t.size), format!("{n}_1_idle"), format!("{n}_idle")].iter().find_map(|k| a.sprites.get(k)).map_or(0, |s| s.oy)
}

/// Where the j-th of n groups of an enemy army stands in a road card's scene (w × h): up to four in one row, more in two
/// rows set far enough apart that the tallest body (`tall` over its feet) of the back row does not stand over the front
/// one's heads, nor above the scene.
fn scene_spot(j: i32, n: i32, w: i32, h: i32, tall: i32) -> (i32, i32) {
    let cols_n = if n <= 4 { n.max(1) } else { (n + 1) / 2 };
    let rows_n = (n + cols_n - 1) / cols_n;
    let (col, row) = (j % cols_n, j / cols_n);
    let gx = (col * 2 + 1) * w / (cols_n * 2) + if row % 2 == 1 { w / (cols_n * 4) } else { 0 };
    let gy = if rows_n == 1 {
        (tall + 10).clamp(h * 3 / 4, h - 10)
    } else {
        let front = h - 12;
        let back = (front - (h - 12) / 2).max(tall.min(h / 2) + 4);
        if row == 0 { back } else { front }
    };
    (gx, gy)
}

/// A small battle sprite of a body (for a strip of the army, an enemy line-up).
pub(crate) fn small(cv: &mut Image, a: &Assets, t: &Template, gx: i32, gy: i32, flip: bool, dark: bool) {
    let n = &crate::render::look(&t.name, &t.mods);
    let tries = [format!("{n}_{}_idle", t.size), format!("{n}_1_idle"), format!("{n}_idle"), "Пожиратель_0_idle".to_string()];
    for k in tries {
        if let Some(s) = a.sprites.get(&k) {
            // in a little picture (a list's row) a body taller than it shows its head and chest, not its feet
            let gy = if cv.h < 64 && gy - s.oy < 1 { s.oy + 1 } else { gy };
            let ox = if flip { s.img.w - 1 - s.ox } else { s.ox };
            // a swarm body's organs over it, as in battle
            let layers: Vec<&crate::assets::Sprite> = match k.strip_suffix("_idle") {
                Some(prefix) if !t.golem => crate::render::layered(&t.mods).into_iter().filter_map(|(m, lvl)| a.sprites.get(&format!("mod/{prefix}_{m}_{lvl}_idle"))).collect(),
                _ => vec![],
            };
            for img in std::iter::once(s).chain(layers) {
                let ox = if flip { img.img.w - 1 - img.ox } else { img.ox };
                if dark {
                    cv.blit_shade(&img.img, gx - ox, gy - img.oy, flip, 0.45, 0.8);
                } else {
                    cv.blit(&img.img, gx - ox, gy - img.oy, flip, 1.0);
                }
            }
            let _ = ox;
            return;
        }
    }
}

/// Bodies grouped by name: (template, how many).
fn groups(ts: &[Template]) -> Vec<(Template, usize)> {
    let mut out: Vec<(Template, usize)> = vec![];
    for t in ts {
        if let Some(g) = out.iter_mut().find(|(x, _)| x.name == t.name && x.size == t.size) {
            g.1 += 1;
        } else {
            out.push((t.clone(), 1));
        }
    }
    out
}

fn hit_text(u: &Template) -> String {
    if u.die == 0 || u.has(sim::model::Trait::NoAttack) {
        return t("card.nohit");
    }
    let t = u;
    let b = if t.bonus > 0 {
        format!(" +{}", t.bonus)
    } else if t.bonus < 0 {
        format!(" −{}", -t.bonus)
    } else {
        String::new()
    };
    tf("card.hit", &[("d", &format!("1–{}", t.die)), ("b", &b)])
}

/// A body's card: its portrait on a dark pedestal, its name, how many, its numbers and what it carries.
#[allow(clippy::too_many_arguments)]
fn unit_card(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, id: &str, r: Rect, t: &Template, n: usize, state: &str, on: bool) -> (bool, bool) {
    let (over, k, hit) = ui.card(cv, a, cls, id, r, state, on);
    let lift = (k * 4.0).round() as i32;
    let r = r.shift(0, -lift);
    let pedestal = r.y + r.h / 2 + 4;
    cv.shadow(r.cx() as f32, pedestal as f32, (r.w as f32 * 0.55).min(110.0), 10.0);
    if k > 0.01 {
        let g = if cls == Class::Foundry { [255, 140, 60] } else { [140, 220, 70] };
        cv.glow(r.cx() as f32, (pedestal - 24) as f32, 50.0, g, 0.12 * k);
    }
    // the portrait cut to the card's inside (a tall one does not stand over its rim)
    let inner = r.inset(6);
    let mut pic = Image::clear(inner.w, pedestal - inner.y + 6);
    portrait(ui, &mut pic, a, t, r.cx() - inner.x, pedestal - inner.y, 1.0, false);
    cv.blit(&pic, inner.x, inner.y, false, if on { 1.0 } else { 0.5 });
    let name = t.name.as_ref();
    let font = &a.fonts["text16"];
    let title_col = if cls == Class::Foundry { [255, 214, 150] } else { ACID2 };
    let mut y = pedestal + 30;
    match name.split_once(" (") {
        // a name too wide for the card (a narrow one: the camp, the army): the form, and its caste under it
        Some((form, caste)) if font.width(name) > r.w - 10 => {
            font.draw(cv, form, r.cx(), pedestal + 8, if on { title_col } else { MUTED }, Some(EDGE), Align::Center, 1.0);
            font.draw(cv, caste.trim_end_matches(')'), r.cx(), pedestal + 26, if on { MUTED } else { PALE }, Some(EDGE), Align::Center, 1.0);
            y += 16;
        }
        _ => font.draw(cv, name, r.cx(), pedestal + 8, if on { title_col } else { MUTED }, Some(EDGE), Align::Center, 1.0),
    }
    if n > 1 {
        a.fonts["title16"].draw(cv, &tf("card.count", &[("n", &n)]), r.x + r.w - 14, r.y + 12, GOLD, Some(EDGE), Align::Right, 1.0);
    }
    let lines = [
        tf("card.hp", &[("n", &t.hp)]),
        hit_text(t),
        if t.armor != 0 { tf("card.armor", &[("n", &t.armor)]) } else { tf("card.size", &[("n", &t.size)]) },
    ];
    for l in lines {
        if y + 16 > r.y + r.h - 6 {
            break;
        }
        font.draw(cv, &l, r.cx(), y, if on { INK } else { PALE }, Some(EDGE), Align::Center, 1.0);
        y += 18;
    }
    let abil: Vec<String> = t.abilities.iter().map(ability_name).collect();
    if !abil.is_empty() && y + 16 <= r.y + r.h - 6 {
        let s = abil.join(" · ");
        let w = r.w - 16;
        for l in font.wrap(&s, w).into_iter().take(2) {
            if y + 16 > r.y + r.h - 6 {
                break;
            }
            font.draw(cv, &l, r.cx(), y, if on { BLUE } else { PALE }, Some(EDGE), Align::Center, 1.0);
            y += 18;
        }
    }
    (over, hit)
}

/// The finds' words and icons: a module's in the Foundry's atlas, a mutation's in the swarm's.
fn part_icon(o: &Offer) -> Option<(String, String)> {
    match &o.find {
        Find::Module(k) => Some((format!("module/{k}"), k.clone())),
        Find::Mutation(k) => Some((format!("swarm/{k}"), k.clone())),
        Find::Raise => Some(("glyph/рост".to_string(), "whet".to_string())),
        Find::Units => None,
    }
}

/// Who a module is for, in words: its frames' names, or any golem.
fn module_for(key: &str) -> String {
    let Some(f) = sim::data::finds().modules.iter().find(|f| f.key == key) else { return String::new() };
    if f.frames.is_empty() {
        return t("find.any");
    }
    let names: Vec<String> = f.frames.iter().map(|k| sim::data::unit(k).name.to_string()).collect();
    tf("find.for", &[("who", &names.join(", "))])
}

/// A find's card: bodies as a body's card, a module or a mutation as its icon large on a glowing disc, its name,
/// what kind of find it is, what it does — dimmed if the army has nowhere to put it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn offer_card(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, id: &str, r: Rect, o: &Offer, state: &str, on: bool) -> (bool, bool) {
    let cls = run.class;
    let Some((icon, key)) = part_icon(o) else {
        // bodies: the Foundry's leadership must hold them (the swarm takes all and eats the extra)
        let fits = run.can_recruit(&o.units);
        let res = unit_card(ui, cv, a, cls, id, r, &o.units[0], o.units.len(), state, on && fits);
        if on && !fits {
            let need: u32 = o.units.iter().map(Run::lead_cost).sum();
            let free = run.lead_cap().saturating_sub(run.lead_used());
            let note = tf("find.no_lead", &[("n", &need), ("free", &free)]);
            text(cv, a, &note, r.cx(), r.y + r.h - 26, [230, 120, 90], Align::Center);
        }
        return (res.0, res.1 && fits);
    };
    let room = !run.targets(o).is_empty();
    let on = on && room;
    let (over, k, hit) = ui.card(cv, a, cls, id, r, "rare", on);
    let r = r.shift(0, -(k * 4.0).round() as i32);
    let disc = (r.cx(), r.y + r.h / 3 + 4);
    let g = if cls == Class::Foundry { [255, 150, 60] } else { [150, 230, 70] };
    cv.glow(disc.0 as f32, disc.1 as f32, 56.0, g, 0.18 + 0.15 * k + 0.04 * (ui.t * 2.5).sin());
    let sock = if cls == Class::Foundry { "foundry/artifact_socket_normal" } else { "swarm/artifact_cell_normal" };
    if let Some(p) = a.ui.get(sock) {
        let big = p.img.scaled(3);
        cv.blit(&big, disc.0 - big.w / 2, disc.1 - big.h / 2, false, if on { 1.0 } else { 0.5 });
    }
    ui.icon(cv, a, &icon, disc.0 - 32, disc.1 - 32, 4, if on { 1.0 } else { 0.45 });
    let font = &a.fonts["text16"];
    let mut y = r.y + r.h / 2 + 38;
    // a mutation: the level it goes to («Крылья II»), what that level adds
    let (lv, max) = match &o.find {
        Find::Mutation(k) => (run.mutation_level(k) + 1, sim::data::mutation(k).map_or(1, |m| m.max())),
        _ => (1, 1),
    };
    let name = if max > 1 { format!("{} {}", t(&format!("find.{key}")), t(&format!("lvl.{}", lv.min(max)))) } else { t(&format!("find.{key}")) };
    let title_col = if cls == Class::Foundry { [255, 214, 150] } else { ACID2 };
    for l in font.wrap(&name, r.w - 16) {
        font.draw(cv, &l, r.cx(), y, if on { title_col } else { MUTED }, Some(EDGE), Align::Center, 1.0);
        y += 18;
    }
    // a mutation tells its level of how many
    let genome = tf("find.level", &[("n", &t(&format!("lvl.{}", lv.min(max)))), ("max", &t(&format!("lvl.{max}")))]);
    // its element and how near the set is: «огонь 2/3»
    let tag = match &o.find {
        Find::Module(k) => sim::data::finds().modules.iter().find(|m| &m.key == k).and_then(|m| m.tag),
        Find::Mutation(k) => sim::data::finds().mutations.iter().find(|m| &m.key == k).and_then(|m| m.tag),
        Find::Units | Find::Raise => None,
    };
    let set = tag.map(|e| format!(" · {} {}/{}", t(&format!("set.{}.tag", e.key())), run.set_count(e).min(sim::run::SET_NEED), sim::run::SET_NEED)).unwrap_or_default();
    let kind = match &o.find {
        Find::Module(k) => format!("{} · {}{set}", t("find.module"), module_for(k)),
        // a mutation: its level and its element, short — the card's room is for what it does (the leader's own says so)
        // a graft: the mutation it grows on (the leader's own graft says so too)
        Find::Mutation(k) if sim::data::mutation(k).is_some_and(|m| m.on.is_some()) => {
            let m = sim::data::mutation(k).unwrap();
            let base = tf("find.graft", &[("base", &t(&format!("find.{}", m.on.as_deref().unwrap_or(""))))]);
            if m.personal { format!("{base} · {}", t("find.personal")) } else { base }
        }
        Find::Mutation(k) if sim::data::finds().mutations.iter().any(|m| &m.key == k && m.personal) => format!("{} · {genome}", t("find.personal")),
        _ => format!("{genome}{set}"),
    };
    for l in font.wrap(&kind, r.w - 16).into_iter().take(2) {
        font.draw(cv, &l, r.cx(), y, if on { MUTED } else { PALE }, Some(EDGE), Align::Center, 1.0);
        y += 18;
    }
    y += 4;
    let line = match lv {
        _ if !room => t("target.none"),
        1 => t(&format!("find.{key}.l")),
        n => t(&format!("find.{key}.l{n}")),
    };
    for l in font.wrap(&line, r.w - 16).into_iter().take(3) {
        if y + 16 > r.y + r.h - 4 {
            break;
        }
        font.draw(cv, &l, r.cx(), y, if room { BLUE } else { RED }, Some(EDGE), Align::Center, 1.0);
        y += 18;
    }
    (over, hit)
}

/// A way for the leader to grow: the leader, what it becomes, the words of it. True when clicked.
pub(crate) fn growth_card(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, id: &str, r: Rect, key: &str) -> bool {
    let cls = run.class;
    let (_, k, hit) = ui.card(cv, a, cls, id, r, "rare", true);
    let r = r.shift(0, -(k * 4.0).round() as i32);
    let pedestal = r.y + 128;
    let g = if cls == Class::Foundry { [255, 170, 70] } else { [150, 230, 70] };
    cv.glow(r.cx() as f32, (pedestal - 40) as f32, 70.0, g, 0.16 + 0.14 * k + 0.04 * (ui.t * 2.5).sin());
    cv.shadow(r.cx() as f32, pedestal as f32, 90.0, 10.0);
    if let Some(m) = run.army.iter().find(|m| run.is_leader(m)) {
        let inner = r.inset(6);
        let mut pic = Image::clear(inner.w, pedestal - inner.y + 6);
        portrait(ui, &mut pic, a, &m.t, r.cx() - inner.x, pedestal - inner.y, 1.0, false);
        cv.blit(&pic, inner.x, inner.y, false, 1.0);
    }
    // what this growth gives, large in the picture's corner: the two cards no longer show one and the same
    if let Some(icon) = growth_icon(key) {
        if let Some((_, rr)) = a.icons.get(icon) {
            let k = if rr[2] <= 13 { 4 } else { 3 };
            let (w, h) = (rr[2] * k, rr[3] * k);
            let (x, y) = (r.x + r.w - w - 18, r.y + 16);
            cv.fill(x - 6, y - 6, w + 12, h + 12, [14, 10, 18, 230]);
            let rim = if cls == Class::Foundry { [200, 150, 70, 255] } else { [122, 176, 64, 255] };
            cv.fill(x - 6, y - 6, w + 12, 2, rim);
            cv.fill(x - 6, y + h + 4, w + 12, 2, rim);
            ui.icon(cv, a, icon, x, y, k, 1.0);
        }
    }
    let font = &a.fonts["text16"];
    // the path and its step, at the card's top left (the icon stands at the right): the summit marked
    if let Some(g) = sim::data::growth_by_key(key) {
        let path = t(&format!("path.{}.{}", run.leader_key(), g.path));
        let step = if g.step >= 3 { t("path.summit") } else { tf("path.step", &[("n", &g.step)]) };
        let col = if g.step >= 3 { GOLD } else { MUTED };
        font.draw(cv, &path, r.x + 14, r.y + 14, col, Some(EDGE), Align::Left, 1.0);
        font.draw(cv, &step, r.x + 14, r.y + 32, col, Some(EDGE), Align::Left, 1.0);
    }
    let title_col = if cls == Class::Foundry { [255, 214, 150] } else { ACID2 };
    let mut y = pedestal + 14;
    for l in font.wrap(&t(&format!("growth.{key}")), r.w - 20) {
        font.draw(cv, &l, r.cx(), y, title_col, Some(EDGE), Align::Center, 1.0);
        y += 18;
    }
    y += 6;
    for l in font.wrap(&t(&format!("growth.{key}.l")), r.w - 24).into_iter().take(5) {
        if y + 16 > r.y + r.h - 6 {
            break;
        }
        font.draw(cv, &l, r.cx(), y, INK, Some(EDGE), Align::Center, 1.0);
        y += 18;
    }
    hit
}

/// The icon of what a leader's growth gives (growth.ron keys), for its card.
fn growth_icon(key: &str) -> Option<&'static str> {
    Some(match key {
        "colossus_cell" | "inventor_cells" | "maniac_cells" => "glyph/клетка",
        "colossus_quake" => "glyph/оглушение",
        "colossus_hull" => "glyph/литой",
        "inventor_coil" => "module/a_coil",
        "inventor_shocker" => "glyph/dmg:молния",
        "maniac_tinker" => "glyph/модуль",
        "maniac_saw" => "module/c_saw",
        "builder_mason" => "glyph/призыв",
        "builder_walls" => "glyph/стена",
        "builder_bricks" => "glyph/дальность",
        "matka_often" => "glyph/яйцо",
        "matka_more" => "glyph/личинка",
        "matka_big" | "devourer_bigger" => "glyph/размер",
        "mind_mark" => "glyph/цель",
        "mind_will" => "glyph/пси",
        "mind_shell" | "plague_shell" => "glyph/броня",
        "devourer_jaws" | "colossus_fury" | "maniac_frenzy" => "glyph/урон",
        "colossus_heart" | "matka_reborn" => "glyph/здоровье",
        "inventor_grid" => "glyph/dmg:молния",
        "inventor_overload" | "inventor_prototype" => "glyph/модуль",
        "maniac_lone" => "glyph/дух",
        "maniac_junk" => "glyph/dmg:кол",
        "builder_loopholes" => "glyph/дальность",
        "builder_guild" => "glyph/ремонт",
        "matka_carrion" | "devourer_spawn" | "plague_rebirth" => "glyph/личинка",
        "matka_martyr" => "glyph/гибель",
        "mind_capture" => "glyph/выбор",
        "mind_dome" => "glyph/пси",
        "devourer_abyss" => "glyph/убийство",
        "plague_pestilence" | "plague_spores" => "glyph/заражение",
        "devourer_hide" => "glyph/тяжхитин",
        "plague_venom" => "glyph/яд",
        "plague_blood" => "glyph/заражение",
        _ => return None,
    })
}

/// What a body carries, as a row of small icons along its card's foot: a golem's modules (and its free cells as
/// empty sockets), a breed's mutations.
fn marks(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, r: Rect, m: &sim::run::Member) {
    let mut icons: Vec<String> = vec![];
    let mut empty = 0;
    match run.class {
        Class::Foundry => {
            if m.t.golem || !m.mods.is_empty() {
                icons.extend(m.mods.iter().map(|k| format!("module/{k}")));
                empty = run.cells(m).saturating_sub(m.mods.len());
            }
        }
        Class::Swarm => {
            let lead = run.is_leader(m);
            icons.extend(run.mutations.iter().filter(|(k, _)| sim::data::mutation(k).is_some_and(|mu| mu.personal == lead)).map(|(k, _)| format!("swarm/{k}")));
        }
    }
    let n = (icons.len() + empty) as i32;
    if n == 0 {
        return;
    }
    // along the card's top-left (its count stands at the top-right)
    let x0 = r.x + 8;
    let y = r.y + 7;
    let rim = if run.class == Class::Foundry { [150, 118, 64, 255] } else { [110, 90, 130, 255] };
    for (i, key) in icons.iter().enumerate() {
        let x = x0 + i as i32 * 19;
        cv.fill(x - 1, y - 1, 18, 18, rim);
        cv.fill(x, y, 16, 16, [12, 9, 14, 255]);
        ui.icon(cv, a, key, x, y, 1, 1.0);
        // a module above level I: a gold dot for each level under it
        if run.class == Class::Foundry && m.level(i) > 1 {
            for p in 0..m.level(i) as i32 {
                cv.fill(x + 2 + p * 5, y + 18, 3, 3, [255, 200, 90, 255]);
            }
        }
    }
    // a free cell: an empty socket with its rim
    for j in 0..empty as i32 {
        let x = x0 + (icons.len() as i32 + j) * 19;
        cv.fill(x - 1, y - 1, 18, 18, [70, 60, 52, 255]);
        cv.fill(x, y, 16, 16, [12, 9, 14, 255]);
        cv.fill(x + 6, y + 6, 4, 4, [44, 38, 46, 255]);
    }
    // a core other than the cast one: last, in a blue rim
    if run.class == Class::Foundry && m.t.golem && !m.core.is_empty() {
        let x = x0 + n * 19 + 4;
        cv.fill(x - 1, y - 1, 18, 18, CORE_RIM);
        cv.fill(x, y, 16, 16, [12, 9, 14, 255]);
        ui.icon(cv, a, &format!("module/{}", m.core), x, y, 1, 1.0);
    }
}

/// A core's socket rim: steel blue, apart from the cells' brass.
const CORE_RIM: [u8; 4] = [96, 130, 170, 255];
/// The workshop's held «cell» that is a golem's core.
pub const CORE: usize = usize::MAX;

/// Where a module or a mutation goes: the golems it fits (with their cells) or the breeds (a body of each, how
/// many), over the dimmed screen; Esc or «Назад» gives it up.
fn target_overlay(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, tg: &Targeting) -> Option<Act> {
    let cls = run.class;
    cv.fill(0, 44, 960, 424, [6, 4, 8, 236]);
    let (icon, key) = part_icon(&tg.offer)?;
    let (title, sub) = match tg.offer.find {
        Find::Module(_) => ("target.module", "target.sub.module"),
        Find::Raise => ("target.whet", "target.sub.whet"),
        _ => ("target.mutation", "target.sub.mutation"),
    };
    heading(cv, a, &t(title), 480, 56, 24, cols(cls), Align::Center);
    let name = t(&format!("find.{key}"));
    let line = tf(sub, &[("name", &name)]);
    let w = a.fonts["text16"].width(&line);
    ui.icon(cv, a, &icon, 480 - w / 2 - 40, 84, 2, 1.0);
    text(cv, a, &line, 480, 92, INK, Align::Center);
    let mut act = None;
    let targets = run.targets(&tg.offer);
    let (cw, ch, gap) = (140, 196, 12);
    let per = 6;
    let n = targets.len().min(12) as i32;
    let x0 = (960 - n.min(per) * cw - (n.min(per) - 1) * gap) / 2;
    for (j, to) in targets.iter().enumerate().take(12) {
        let (col, row) = (j as i32 % per, j as i32 / per);
        let r = Rect::new(x0 + col * (cw + gap), 118 + row * (ch + gap) + ui.rise_from(ui.opened, j), cw, ch);
        let (m, count) = match to {
            Target::Member(i) => (&run.army[*i], 1),
            Target::Form(f) => {
                let ms: Vec<&sim::run::Member> = run.army.iter().filter(|m| form_of(&m.t) == f && !run.is_leader(m)).collect();
                let pick = ms.iter().find(|m| m.t.name.contains("рабоч")).or(ms.first()).copied();
                match pick {
                    Some(m) => (m, ms.len()),
                    None => continue,
                }
            }
        };
        let body = run.body(m);
        let (_, hit) = unit_card(ui, cv, a, cls, &format!("tgt{j}"), r, &body, count, if m.broken { "broken" } else { "normal" }, true);
        marks(ui, cv, a, run, r, m);
        // the module on it already: taken again, it goes a level up
        if let (Target::Member(i), Find::Module(k)) = (to, &tg.offer.find) {
            if run.raises(*i, k) {
                let lv = m.mods.iter().position(|x| x == k).map(|p| m.level(p) + 1).unwrap_or(2);
                text(cv, a, &tf("target.raise", &[("n", &t(&format!("lvl.{lv}")))]), r.cx(), r.y + r.h + 6, GOLD, Align::Center);
            }
        }
        // the whetting: which of its modules goes up, to what
        if let (Target::Member(_), Find::Raise) = (to, &tg.offer.find) {
            if let Some(j) = (0..m.mods.len()).filter(|&j| m.level(j) < sim::run::MAX_LEVEL).min_by_key(|&j| m.level(j)) {
                let line = format!("{} {}", t(&format!("find.{}", m.mods[j])), t(&format!("lvl.{}", m.level(j) + 1)));
                for (k, l) in a.fonts["text16"].wrap(&line, cw + 10).into_iter().take(2).enumerate() {
                    text(cv, a, &l, r.cx(), r.y + r.h + 6 + 18 * k as i32, GOLD, Align::Center);
                }
            }
        }
        if hit || ui.key(Key::Digit(j as u8 + 1)) {
            act = Some(Act::Place(to.clone()));
        }
    }
    if ui.minor(cv, a, cls, "tgtback", 410, 420, &t("back"), true) {
        act = Some(Act::CancelTarget);
    }
    act
}

/// A price under a good: the brass tag (the Foundry) or an amber chip (the swarm), the currency's glyph, the
/// number — red when it can't be paid.
#[allow(clippy::too_many_arguments)]
pub(crate) fn price_tag(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, cx: i32, y: i32, price: i32, can: bool) {
    let font = &a.fonts["title16"];
    let w = font.width(&price.to_string()) + 46;
    let r = Rect::new(cx - w / 2, y, w, 26);
    match cls {
        Class::Foundry => ui.piece(cv, a, "foundry/tag_brass", r, 1.0),
        Class::Swarm => ui.piece(cv, a, "swarm/button_amber_22", Rect::new(r.x - 10, r.y + 2, r.w + 20, 22), 1.0),
    }
    ui.icon(cv, a, currency_icon(cls), r.x + 20, r.y + 4, 2, 1.0);
    font.draw(cv, &price.to_string(), r.x + 44, r.y + 5, if can { [40, 26, 10] } else { [170, 30, 20] }, None, Align::Left, 1.0);
}

/// The «sold» stamp across a good.
pub(crate) fn sold_stamp(ui: &mut Ui, cv: &mut Image, a: &Assets, r: Rect) {
    cv.fill(r.x + 4, r.y + 4, r.w - 8, r.h - 8, [10, 8, 12, 150]);
    let w = a.fonts["title16"].width(&t("shop.sold")) + 24;
    let sr = Rect::new(r.cx() - w / 2, r.cy() - 12, w, 24);
    ui.piece(cv, a, "foundry/stamp", sr, 1.0);
    a.fonts["title16"].draw(cv, &t("shop.sold"), r.cx(), sr.y + 4, [224, 80, 58], None, Align::Center, 1.0);
}

// ---------------------------------------------------------------- the chrome of the run's screens

/// The top: the class's wing across the whole canvas with the screen's name at its left; the currency, the battle we
/// are at, the artifacts pressed to its right. The layout is left in the middle again.
fn top(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, title: &str, sub: &str) {
    let cls = run.class;
    ui.at(cv, At::TopLeft);
    match cls {
        Class::Foundry => ui.piece(cv, a, "foundry/wing", Rect::new(0, 0, cv.w, 44), 1.0),
        Class::Swarm => crate::render::across(cv, a, "swarm/wing", 0),
    }
    let w = a.fonts["title24"].width(title);
    heading(cv, a, title, 16, 8, 24, cols(cls), Align::Left);
    if !sub.is_empty() {
        let sc = if cls == Class::Foundry { [255, 170, 80] } else { ACID };
        text(cv, a, sub, 16 + w + 18, 14, sc, Align::Left);
    }
    // the artifacts from the right edge, then the battle number, then the currency
    // many of them draw closer, so the bar keeps its room
    ui.at(cv, At::TopRight);
    let n = run.artifacts.len() as i32;
    let step = if n > 8 { 24 } else { 32 };
    let mut x = 948 - n * step - (32 - step);
    for (i, art) in run.artifacts.iter().enumerate() {
        let sx = x + i as i32 * step;
        artifact_socket(ui, cv, a, run, *art, sx, 6);
        let r = Rect::new(sx, 6, step.min(28), 28);
        if ui.hot(&format!("art{i}"), r).0 {
            ui.tooltip(artifact_tip(run, *art));
        }
    }
    x -= 16;
    // Heat and the curses: a flame with the level (and a mark for each curse), what weighs on the run under the mouse
    let burdens = run.burdens();
    if !burdens.is_empty() {
        let label = if run.heat > 0 { roman(run.heat) } else { String::new() };
        let curses = run.curses.len() as i32;
        let w = 22 + a.fonts["title16"].width(&label) + curses * 10;
        let r = Rect::new(x - w, 8, w, 28);
        ui.icon(cv, a, "glyph/огонь", r.x, 12, 2, 1.0);
        a.fonts["title16"].draw(cv, &label, r.x + 20, 13, [255, 140, 70], Some(EDGE), Align::Left, 1.0);
        for k in 0..curses {
            let cx = r.x + r.w - 8 - k * 10;
            cv.fill(cx, 16, 6, 12, [150, 60, 200, 255]);
            cv.fill(cx + 1, 17, 4, 4, [220, 160, 255, 255]);
        }
        if ui.hot("burdens", r).0 {
            ui.tooltip(burden_tip(run.heat, &run.curses));
        }
        x -= w + 18;
    }
    let fight = tf("bar.fight", &[("n", &run.next_fight().min(FIGHTS)), ("all", &FIGHTS)]);
    text(cv, a, &fight, x, 14, MUTED, Align::Right);
    x -= a.fonts["text16"].width(&fight) + 22;
    // what holds the army's size: the Foundry's leadership, the swarm's limit — used of all
    let (key, used, cap) = match cls {
        Class::Foundry => ("bar.lead", run.lead_used(), run.lead_cap()),
        Class::Swarm => ("bar.limit", run.points_used(), run.limit()),
    };
    let held = tf(key, &[("n", &used), ("all", &cap)]);
    text(cv, a, &held, x, 14, if used >= cap { GOLD } else { MUTED }, Align::Right);
    let r = Rect::new(x - a.fonts["text16"].width(&held), 8, a.fonts["text16"].width(&held), 28);
    if ui.hot("held", r).0 {
        ui.tooltip(vec![(t(&format!("{key}.tip")), INK)]);
    }
    x -= a.fonts["text16"].width(&held) + 22;
    let m = run.money.to_string();
    a.fonts["title16"].draw(cv, &m, x, 13, GOLD, Some(EDGE), Align::Right, 1.0);
    ui.money_at = (x - a.fonts["title16"].width(&m) / 2 + ui.ox, 30 + ui.oy);
    x -= a.fonts["title16"].width(&m) + 26;
    ui.icon(cv, a, currency_icon(cls), x, 12, 2, 1.0);
    let r = Rect::new(x, 8, 26 + a.fonts["title16"].width(&m), 28);
    if ui.hot("money", r).0 {
        ui.tooltip(vec![(t(&format!("cur.{}", ci(cls))), GOLD)]);
    }
    ui.at(cv, At::Middle);
}

/// A tooltip's lines, each with its colour.
type Tip = Vec<(String, [u8; 3])>;

/// A number in Roman figures (the levels of Heat, up to 8).
pub fn roman(n: u8) -> String {
    ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"].get(n as usize).copied().unwrap_or("").to_string()
}

/// What weighs on a run: its level of Heat and each burden it brings, then the curses.
pub fn burden_tip(heat: u8, curses: &[Burden]) -> Vec<(String, [u8; 3])> {
    let mut v = vec![];
    if heat > 0 {
        v.push((tf("heat.name", &[("n", &roman(heat))]), [255, 140, 70]));
        for b in sim::run::HEAT.iter().take(heat as usize) {
            v.push((format!("· {}", t(&format!("burden.{}.l", b.key()))), INK));
        }
    } else {
        v.push((t("heat.none"), MUTED));
    }
    if !curses.is_empty() {
        v.push((t("curse.title"), VIOLET));
        for b in curses {
            v.push((format!("· {}: {}", t(&format!("burden.{}", b.key())), t(&format!("burden.{}.l", b.key()))), INK));
        }
    }
    v
}

/// The bottom: the forge's sill / the hive's foot, across the whole canvas. What stands on it goes to its ends
/// (`At::BottomLeft`, `At::BottomRight`); the layout is left in the middle.
pub(crate) fn bottom(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class) {
    ui.at(cv, At::BottomLeft);
    match cls {
        Class::Foundry => ui.piece(cv, a, "foundry/sill", Rect::new(0, 468, cv.w, 72), 1.0),
        Class::Swarm => crate::render::across(cv, a, "swarm/foot", 468),
    }
    ui.at(cv, At::Middle);
}

/// Something standing on the sill at one of its ends (`At::BottomLeft`, `At::BottomRight`); the layout back in the
/// middle after.
pub(crate) fn on_sill<R>(ui: &mut Ui, cv: &mut Image, at: At, f: impl FnOnce(&mut Ui, &mut Image) -> R) -> R {
    ui.at(cv, at);
    let r = f(ui, cv);
    ui.at(cv, At::Middle);
    r
}

/// The space between the wing and the sill darkened across the whole canvas (a find or a choice over the screen).
fn shade_between(cv: &mut Image, c: [u8; 4]) {
    let (x, y, w, h) = cv.all();
    cv.fill(x, y + 44, w, h - 44 - 72, c);
}

/// A rectangle as wide as the layout (0..960) grown to the whole canvas's width.
fn widen(ui: &Ui, r: Rect) -> Rect {
    Rect::new(r.x - ui.ox, r.y, r.w + ui.cw - crate::render::W, r.h)
}

/// The run's fifteen battles as a line of studs: the won ones lit, the next one glowing, the bosses crowned.
fn progress(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, y: i32) {
    let (x0, x1) = (250, 710);
    let lit = if run.class == Class::Foundry { [240, 180, 90, 255] } else { [160, 236, 70, 255] };
    cv.fill(x0, y, x1 - x0, 2, [40, 34, 42, 255]);
    for i in 0..FIGHTS {
        let x = x0 + (i as i32) * (x1 - x0) / (FIGHTS as i32 - 1);
        let n = i + 1;
        let done = n <= run.fight;
        let next = n == run.next_fight();
        let boss = n % sim::run::BOSS_EVERY == 0;
        let r = if boss { 6 } else { 4 };
        cv.fill(x - r - 1, y - r, 2 * r + 3, 2 * r + 2, [14, 10, 16, 255]);
        let c = if done { lit } else if next { [255, 240, 200, 255] } else { [70, 62, 76, 255] };
        cv.fill(x - r, y - r + 1, 2 * r + 1, 2 * r, c);
        if next {
            let k = 0.5 + 0.5 * (ui.t * 4.0).sin();
            cv.glow(x as f32, y as f32, 14.0, [lit[0], lit[1], lit[2]], 0.35 * k + 0.1);
        }
        if boss {
            let crown = if run.class == Class::Foundry { "foundry/crown" } else { "swarm/crown" };
            ui.put(cv, a, crown, x - 13, y - 30, if done || next { 1.0 } else { 0.55 });
        }
    }
}

/// The army in a row of small bodies (the broken dark), on the sill.
fn army_strip(cv: &mut Image, a: &Assets, run: &Run, x: i32, y: i32, w: i32) {
    // drawn on its own strip, so a big body (the Queen) does not stand over the sill's rim
    let top = y - 50;
    let mut strip = Image::clear(w, 70);
    army_strip_on(&mut strip, a, run, 0, y - top, w);
    cv.blit(&strip, x, top, false, 1.0);
}

fn army_strip_on(cv: &mut Image, a: &Assets, run: &Run, x: i32, y: i32, w: i32) {
    let mut gs: Vec<(Template, usize, bool)> = vec![];
    for m in &run.army {
        if let Some(g) = gs.iter_mut().find(|(t, _, b)| t.name == m.t.name && t.size == m.t.size && *b == m.broken) {
            g.1 += 1;
        } else {
            gs.push((m.t.clone(), 1, m.broken));
        }
    }
    let mut cx = x;
    for (t, n, broken) in gs {
        let wide = if t.size >= 5 { 54 } else if t.size >= 3 { 40 } else { 30 };
        if cx + wide > x + w {
            break;
        }
        small(cv, a, &t, cx + wide / 2, y, false, broken);
        if n > 1 {
            a.fonts["text16"].draw(cv, &format!("×{n}"), cx + wide / 2, y + 2, GOLD, Some(EDGE), Align::Center, 1.0);
        }
        cx += wide + 6;
    }
}

/// A little scene drawn at 1× on its own picture and shown k times larger (a vignette: the bodies as the
/// battle's camera would show them up close), cut to its frame.
fn vignette(cv: &mut Image, r: Rect, k: i32, draw: impl FnOnce(&mut Image)) {
    let mut sc = Image::new(r.w / k, r.h / k);
    draw(&mut sc);
    let big = if k == 1 { sc } else { sc.scaled(k) };
    cv.blit(&big, r.x, r.y, false, 1.0);
}

impl Game {
    /// The picture under the interface (the window's field layer): the screen's background.
    pub fn draw_bg(&mut self, cv: &mut Image) {
        let a = &self.demo.assets;
        let f8 = ((self.ui.t * 7.0) as usize) % 8;
        let name = match &self.screen {
            Screen::Menu => format!("menu_{f8}"),
            Screen::Class => format!("class_{f8}"),
            Screen::Leaders { class: Class::Foundry, .. } => "leaders_f".into(),
            Screen::Leaders { class: Class::Swarm, .. } => "leaders_s".into(),
            _ => match self.class() {
                Class::Foundry => "forge".into(),
                Class::Swarm => "hive".into(),
            },
        };
        let Some(img) = a.bg.get(&name) else { return };
        cv.set_origin(0, 0);
        if (cv.w, cv.h) == (img.w, img.h) {
            cv.px.copy_from_slice(&img.px);
            return;
        }
        // a bigger canvas: the picture in the middle, the same wall going on round it and darkening away from it, so
        // the eye stays on the middle. The plain walls (forge, hive) mirror whole at the seam; a drawn screen (the
        // menu, the classes, the leaders) only its edge's strip — its bands and bricks go on, its forge and hive
        // are not doubled. The last one kept (the menu's flicker changes it a few times a second).
        let fresh = !matches!(&self.bg_wide, Some((n, w, h, _)) if *n == name && *w == cv.w && *h == cv.h);
        if fresh {
            let mut big = Image::new(cv.w, cv.h);
            let (ox, oy) = ((cv.w - img.w) / 2, (cv.h - img.h) / 2);
            if name == "forge" || name == "hive" {
                crate::render::mirrored(&mut big, img, ox, oy, img.w);
            } else {
                // the drawn screens' outermost pixel is often a darker seam: the strip starts inside it
                let inner = img.crop(1, 1, img.w - 2, img.h - 2);
                crate::render::mirrored(&mut big, &inner, ox + 1, oy + 1, 10);
            }
            for y in 0..big.h {
                let dy = (oy - y).max(y - (oy + img.h - 1)).max(0);
                for x in 0..big.w {
                    let dx = (ox - x).max(x - (ox + img.w - 1)).max(0);
                    let d = dx.max(dy);
                    if d > 0 {
                        let k = 1.0 - 0.45 * (d as f32 / 180.0).min(1.0);
                        let p = &mut big.px[(y * big.w + x) as usize];
                        for c in p.iter_mut().take(3) {
                            *c = (*c as f32 * k) as u8;
                        }
                    }
                }
            }
            self.bg_wide = Some((name, cv.w, cv.h, big));
        }
        if let Some((_, _, _, big)) = &self.bg_wide {
            cv.px.copy_from_slice(&big.px);
        }
    }

    /// The interface (the window's upper layer): the screen, the overlays over it, a tooltip over all.
    pub fn draw_ui(&mut self, cv: &mut Image) {
        // a first-time hint about the screen comes up over it, once
        if self.settings.hints && self.overlays.is_empty() && self.next.is_none() && self.targeting.is_none() && self.fade < 0.05 {
            if let Some(h) = self.hint_here() {
                if self.settings.hints_seen & (1 << h) == 0 {
                    self.overlays.push(Overlay::Hint(h));
                    self.ui.opened = self.ui.t;
                }
            }
        }
        let busy = self.next.is_some();
        // under the place-picker and the overlays the screen does not answer
        self.ui.blocked = !self.overlays.is_empty() || busy || self.targeting.is_some();
        // the screen's layout in the middle of the canvas; what belongs to an edge moves itself there
        self.ui.at(cv, At::Middle);
        let mut act = None;
        if matches!(self.screen, Screen::Defense) {
            self.defense_screen(cv);
        }
        {
            let a = &self.demo.assets;
            let ui = &mut self.ui;
            let run = self.run.as_ref();
            act = match &mut self.screen {
                // a run of old saved is not offered: the game is the defense now
                Screen::Menu => menu(ui, cv, a, self.def_save.as_ref().map(|s| s.wave), &self.profile),
                Screen::Class => class_pick(ui, cv, a),
                Screen::Leaders { class, chosen } => leaders(ui, cv, a, *class, chosen, &self.profile),
                Screen::Map { class, leader } => map(ui, cv, a, *class, *leader, (&self.front, self.legacy.as_deref(), self.way.as_deref()), &self.profile),
                Screen::Fork => run.and_then(|r| fork(ui, cv, a, r)),
                Screen::Battle { .. } => None,
                Screen::Rewards { list, pick } => {
                    if let (Some(r), Some(sum)) = (run, &self.summary) {
                        summary(ui, cv, a, r.class, sum);
                    }
                    run.and_then(|r| rewards(ui, cv, a, r, list, *pick, self.spoils))
                }
                Screen::Shop(shop) => run.and_then(|r| shop_screen(ui, cv, a, r, shop, self.shop_sell)),
                Screen::Event { id, done } => run.and_then(|r| event(ui, cv, a, r, *id, done)),
                Screen::Camp { stage, said } => run.and_then(|r| camp(ui, cv, a, r, *stage, said, &self.hive)),
                Screen::Defense => None,
                Screen::End { .. } if self.live.is_some() => self.live.as_deref().and_then(|l| crate::defense::end(ui, cv, a, l, self.ending.as_ref())),
                Screen::End { victory } => run.and_then(|r| end(ui, cv, a, r, *victory, self.ending.as_ref())),
            }
            .or(act);
        }
        if self.in_battle() {
            self.battle_input();
            // the camera's level, for a moment after it changed: its name and five marks
            if let Some(t0) = self.cam_note {
                let age = self.ui.t - t0;
                if age > 1.4 || !self.overlays.is_empty() {
                    self.cam_note = None;
                } else {
                    let a = &self.demo.assets;
                    let alpha = (1.4 - age).clamp(0.0, 0.35) / 0.35;
                    let l = self.settings.cam_level();
                    let s = tf("cam.note", &[("v", &t(&format!("cam.{l}")))]);
                    let w = a.fonts["text16"].width(&s);
                    self.ui.at(cv, At::Top);
                    let (x0, y0) = (480 - (w + 80) / 2, 46);
                    cv.fill(x0, y0, w + 80, 26, [10, 8, 12, (170.0 * alpha) as u8]);
                    a.fonts["text16"].draw(cv, &s, x0 + 10, y0 + 5, INK, Some(EDGE), Align::Left, alpha);
                    for i in 0..5 {
                        let c: [u8; 4] = if i <= l as i32 { [255, 200, 90, (255.0 * alpha) as u8] } else { [70, 60, 50, (255.0 * alpha) as u8] };
                        cv.fill(x0 + w + 20 + i * 10, y0 + 9, 7, 9, c);
                    }
                }
            }
        }
        if let (Some(tg), Some(run)) = (self.targeting.clone(), self.run.as_ref()) {
            self.ui.at(cv, At::Middle);
            self.ui.blocked = !self.overlays.is_empty() || busy;
            if let Some(x) = target_overlay(&mut self.ui, cv, &self.demo.assets, run, &tg) {
                act = Some(x);
            }
        }
        // the overlays: only the uppermost answers
        let n = self.overlays.len();
        let battle = self.in_battle();
        let army_at = (self.army_sel, self.army_top, self.sheet_top);
        let inspect = self.inspect.clone();
        let help_tab = self.help_tab;
        let named_before = self.ui.named.len();
        for (i, ov) in self.overlays.clone().into_iter().enumerate() {
            self.ui.blocked = i + 1 < n || busy;
            self.ui.at(cv, At::Middle);
            let (x, y, w, h) = cv.all();
            cv.fill(x, y, w, h, [6, 4, 8, 150]);
            let cls = self.class();
            let a = &self.demo.assets;
            let ui = &mut self.ui;
            let r = match ov {
                Overlay::Pause => {
                    // the defense's line: its waves and money
                    let line = self.live.as_deref().map(|l| {
                        let c = ci(l.class());
                        tf("def.pause.line", &[("n", &l.shown_broken), ("cur", &t(&format!("cur.{c}"))), ("m", &l.d.run.money)])
                    });
                    pause(ui, cv, a, cls, self.run.as_ref().or(self.live.as_ref().map(|l| &l.d.run)), line, battle)
                }
                Overlay::Settings => settings(ui, cv, a, cls, &self.settings),
                Overlay::Army => self.run.as_ref().or(self.live.as_ref().map(|l| &l.d.run)).and_then(|r| roster(ui, cv, a, cls, &t("army.title"), &army_items(r), army_at.0, army_at.1, army_at.2, Some(r))),
                Overlay::Inspect => inspect.as_ref().and_then(|(title, items)| roster(ui, cv, a, cls, title, items, army_at.0, army_at.1, army_at.2, None)),
                Overlay::Confirm(q) => confirm(ui, cv, a, cls, q),
                Overlay::Help => help(ui, cv, a, cls, help_tab),
                Overlay::Hint(h) => hint(ui, cv, a, cls, h, self.live.as_deref()),
                Overlay::About => about(ui, cv, a, cls),
                Overlay::Unlocks => unlocks(ui, cv, a, cls, &self.profile),
            };
            if r.is_some() {
                act = r;
            }
        }
        self.ui.blocked = busy;
        let cls = self.class();
        // what is left goes by the canvas itself: the floating numbers, the names under Alt, the tooltip
        self.ui.origin(cv, 0, 0);
        // the currency's changes float up from its number
        if let Some(run) = &self.run {
            if !self.in_battle() && matches!(self.screen, Screen::Fork | Screen::Rewards { .. } | Screen::Shop(_) | Screen::Event { .. } | Screen::Camp { .. }) {
                if let Some(seen) = self.money_seen {
                    if seen != run.money {
                        self.floats.push((self.ui.t, run.money - seen));
                    }
                }
                self.money_seen = Some(run.money);
            }
        }
        let now = self.ui.t;
        self.floats.retain(|(t0, _)| now - t0 < 1.2);
        for (t0, d) in &self.floats {
            let age = now - t0;
            let (x, y) = self.ui.money_at;
            let s = if *d > 0 { format!("+{d}") } else { format!("-{}", -d) };
            let col = if *d > 0 { GOLD } else { RED };
            let alpha = (1.2 - age).clamp(0.0, 1.0);
            self.demo.assets.fonts["title16"].draw(cv, &s, x, y + 8 + (age * 22.0) as i32, col, Some(EDGE), Align::Center, alpha);
        }
        // Alt held: every icon's name under it
        let named = std::mem::take(&mut self.ui.named);
        if self.ui.alt {
            let from = if self.overlays.is_empty() { 0 } else { named_before.min(named.len()) };
            let font = &self.demo.assets.fonts["text16"];
            // kept on the screen; a name over the same name already put is left out (two skulls side by side say
            // «danger» once), over another one goes a line lower
            let mut put: Vec<(Rect, String)> = vec![];
            let over = |a: &Rect, b: &Rect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
            for (cx, y, _, key) in &named[from..] {
                let Some(name) = icon_label(key) else { continue };
                let w = font.width(&name) + 8;
                let x = (cx - w / 2).clamp(2, cv.w - w - 2);
                let mut r = Rect::new(x, (*y).min(cv.h - 20), w, 18);
                if put.iter().any(|(p, n)| *n == name && over(p, &r)) {
                    continue;
                }
                for _ in 0..3 {
                    if !put.iter().any(|(p, _)| over(p, &r)) {
                        break;
                    }
                    r.y += 19;
                }
                cv.fill(r.x, r.y + 1, r.w, r.h, [8, 6, 10, 210]);
                font.draw(cv, &name, r.x + 4, r.y + 2, GOLD, None, Align::Left, 1.0);
                put.push((r, name));
            }
        }
        self.ui.draw_tip(cv, &self.demo.assets, cls);
        ui::shutters(cv, self.fade, cls);
        if let Some(x) = act {
            self.apply(x);
        }
        self.play_sounds();
    }

    pub fn apply(&mut self, act: Act) {
        match act {
            Act::NewRun | Act::ToClass => self.go(Screen::Class),
            Act::Continue => self.continue_run(),
            Act::ContinueDefense => self.continue_defense(),
            Act::Settings => {
                self.overlays.push(Overlay::Settings);
                self.ui.opened = self.ui.t;
            }
            Act::Unlocks => {
                self.overlays.push(Overlay::Unlocks);
                self.ui.opened = self.ui.t;
            }
            Act::Heat(d) => {
                if let Screen::Leaders { class, .. } = self.screen {
                    let c = ci(class);
                    let open = self.profile.heat_open[c] as i32;
                    let now = (self.profile.heat[c] as i32).min(open);
                    self.profile.heat[c] = (now + d).clamp(0, open) as u8;
                    self.profile.save();
                    self.ui.sound("toggle");
                }
            }
            Act::About => {
                self.overlays.push(Overlay::About);
                self.ui.opened = self.ui.t;
            }
            Act::Army => {
                self.overlays.push(Overlay::Army);
                self.ui.opened = self.ui.t;
                self.army_sel = 0;
                self.army_top = 0;
                self.sheet_top = 0;
            }
            Act::ArmySel(k) => {
                self.army_sel = k;
                self.sheet_top = 0;
                self.demo.ui_sound("toggle");
            }
            Act::ArmyScroll(d) => {
                let rows = self.roster_items().len();
                self.army_top = (self.army_top as i32 + d).clamp(0, rows.saturating_sub(ARMY_ROWS) as i32) as usize;
            }
            Act::SheetScroll(d) => {
                let n = self.roster_items().get(self.army_sel).map(|it| it.lines().len()).unwrap_or(0);
                self.sheet_top = (self.sheet_top as i32 + d).clamp(0, n.saturating_sub(1) as i32) as usize;
            }
            Act::Inspect(title, items, sel) => {
                if !items.is_empty() {
                    self.demo.ui_sound("toggle");
                    self.open_inspect(title, items, sel);
                }
            }
            Act::Help => {
                self.overlays.push(Overlay::Help);
                self.ui.opened = self.ui.t;
            }
            Act::HelpTab(k) => {
                self.help_tab = k;
                self.demo.ui_sound("toggle");
            }
            Act::HintDone(h) => self.hint_seen(h),
            Act::Ask(q) => {
                self.overlays.push(Overlay::Confirm(q));
                self.ui.opened = self.ui.t;
            }
            Act::Confirmed(q) => {
                self.overlays.pop();
                match q {
                    Ask::Surrender => self.surrender(),
                    Ask::ToMenu => self.back_to_menu(),
                    Ask::Quit => {
                        self.save_defense();
                        self.quit = true;
                    }
                }
            }
            Act::Quit => {
                self.save_defense();
                self.quit = true;
            }
            Act::ToLeaders(c) => self.go(Screen::Leaders { class: c, chosen: 0 }),
            Act::ToMenu => self.back_to_menu(),
            Act::StartRun(c, l) => self.new_run(c, l),
            Act::StartDefense(c, l) => self.new_defense(c, l),
            Act::ToMap(c, l) => self.go(Screen::Map { class: c, leader: l }),
            Act::PickFront(k) => {
                self.front = k;
                self.ui.sound("toggle");
            }
            Act::PickLegacy(k) => {
                self.legacy = k;
                self.ui.sound("toggle");
            }
            Act::PickWay(k) => {
                self.way = k;
                self.ui.sound("toggle");
            }
            Act::BackToLeaders(c, l) => self.go(Screen::Leaders { class: c, chosen: l }),
            Act::Road(i) => self.take_road(i),
            Act::Take(i) => {
                if let (Some(run), Screen::Rewards { list, .. }) = (&mut self.run, &mut self.screen) {
                    if let Some((r, taken)) = list.get_mut(i) {
                        if !*taken && run.can_take(r) {
                            run.take(r);
                            *taken = true;
                            self.demo.ui_sound("toggle");
                        }
                    }
                }
            }
            Act::OpenFind(i) => {
                if let Screen::Rewards { pick, .. } = &mut self.screen {
                    *pick = Some(i);
                    self.ui.opened = self.ui.t;
                }
            }
            Act::Pick(i, card) => {
                if let (Some(run), Screen::Rewards { list, pick }) = (&mut self.run, &mut self.screen) {
                    // the leader's growth: one of two, for good (no passing it by)
                    if let Some((Reward::Growth(keys), taken)) = list.get_mut(i) {
                        if let Some(k) = card.and_then(|c| keys.get(c)) {
                            run.grow(k);
                            *taken = true;
                            *pick = None;
                        }
                        return;
                    }
                    if let Some((Reward::Find(offers), taken)) = list.get_mut(i) {
                        match card.and_then(|c| offers.get(c)) {
                            // a mutation of the whole swarm: taken at once, there is nowhere to choose
                            Some(o) if whole_swarm(run, o) => {
                                let to = run.targets(o)[0].clone();
                                if !run.take_find(o, Some(&to)) {
                                    return;
                                }
                            }
                            // a module or an evolution: where it goes is asked next
                            Some(o) if o.find != Find::Units => {
                                if !run.targets(o).is_empty() {
                                    self.targeting = Some(Targeting { offer: o.clone(), from: From::Reward(i) });
                                    self.ui.opened = self.ui.t;
                                    *pick = None;
                                }
                                return;
                            }
                            Some(o) => {
                                // a body the leadership does not hold stays where it is
                                if !run.can_recruit(&o.units) {
                                    return;
                                }
                                run.recruit(o);
                            }
                            None => {
                                run.pass_find();
                            }
                        }
                        *taken = true;
                    }
                    *pick = None;
                }
            }
            Act::LeaveRewards => self.leave_rewards(),
            Act::BuyOffer(i) => {
                if let (Some(run), Screen::Shop(shop)) = (&mut self.run, &mut self.screen) {
                    let Some((o, sold)) = shop.offers.get(i).cloned() else { return };
                    if whole_swarm(run, &o) {
                        let to = run.targets(&o)[0].clone();
                        if run.buy_offer(shop, i, Some(&to)) {
                            self.demo.ui_sound("toggle");
                        }
                    } else if o.find != Find::Units {
                        if !sold && run.money >= o.price && !run.targets(&o).is_empty() {
                            self.targeting = Some(Targeting { offer: o, from: From::Shop(i) });
                            self.ui.opened = self.ui.t;
                        }
                    } else if run.buy_offer(shop, i, None) {
                        self.demo.ui_sound("toggle");
                    }
                }
            }
            Act::Place(to) => {
                let Some(tg) = self.targeting.take() else { return };
                if let Some(run) = &mut self.run {
                    match (tg.from, &mut self.screen) {
                        (From::Reward(i), Screen::Rewards { list, .. }) => {
                            if run.take_find(&tg.offer, Some(&to)) {
                                if let Some((_, taken)) = list.get_mut(i) {
                                    *taken = true;
                                }
                            }
                        }
                        (From::Shop(i), Screen::Shop(shop)) => {
                            run.buy_offer(shop, i, Some(&to));
                        }
                        (From::Whet, Screen::Shop(shop)) => {
                            if let Target::Member(m) = to {
                                run.buy_whet(shop, m);
                            }
                        }
                        _ => {}
                    }
                }
                self.demo.ui_sound("toggle");
            }
            Act::CancelTarget => self.cancel_target(),
            Act::BuyArtifact(i) => {
                if let (Some(run), Screen::Shop(shop)) = (&mut self.run, &mut self.screen) {
                    if run.buy_artifact(shop, i) {
                        self.demo.ui_sound("toggle");
                    }
                }
            }
            Act::BuyService => {
                if let (Some(run), Screen::Shop(shop)) = (&mut self.run, &mut self.screen) {
                    if run.buy_service(shop) {
                        self.demo.ui_sound("toggle");
                    }
                }
            }
            Act::LeaveStop => self.leave_stop(),
            Act::Reroll => {
                if let (Some(run), Screen::Shop(shop)) = (&mut self.run, &mut self.screen) {
                    if run.reroll(shop) {
                        self.ui.entered = self.ui.t;
                        self.demo.ui_sound("toggle");
                    }
                }
            }
            Act::SellMode => self.shop_sell = !self.shop_sell,
            Act::Sell(i) => {
                if let Some(run) = &mut self.run {
                    if let Some(&art) = run.artifacts.get(i) {
                        if run.sell_artifact(art) {
                            self.demo.ui_sound("toggle");
                        }
                    }
                }
            }
            Act::Digest(i) => {
                if let (Some(run), Screen::Shop(shop)) = (&mut self.run, &mut self.screen) {
                    if let Some((k, _)) = run.mutations.get(i).cloned() {
                        if run.digest(shop, &k) {
                            self.demo.ui_sound("heal");
                        }
                    }
                }
            }
            Act::Whet => {
                if let (Some(run), Screen::Shop(shop)) = (&self.run, &self.screen) {
                    let o = run.whet_offer();
                    if !shop.raised && run.money >= o.price && !run.targets(&o).is_empty() {
                        self.targeting = Some(Targeting { offer: o, from: From::Whet });
                        self.ui.opened = self.ui.t;
                    }
                }
            }
            Act::EventChoose(o) => {
                if let (Some(run), Screen::Event { id, done }) = (&mut self.run, &mut self.screen) {
                    if done.is_none() && run.event_can(*id, o) {
                        let out = run.event_choose(*id, o);
                        let said = event_said(run, *id, o, &out);
                        *done = Some(crate::game::EventDone { said, rewards: out.rewards, fight: out.fight });
                        self.demo.ui_sound("toggle");
                    }
                }
            }
            Act::LeaveEvent => self.leave_event(),
            Act::CampRest => {
                if let (Some(run), Screen::Camp { stage, said }) = (&mut self.run, &mut self.screen) {
                    let n = run.camp_rest();
                    *said = tf(&format!("camp.done.{}", ci(run.class)), &[("n", &n)]);
                    *stage = CampStage::Done;
                }
            }
            Act::CampUp => {
                if let Screen::Camp { stage, .. } = &mut self.screen {
                    *stage = CampStage::Pick;
                    // the swarm's Hive draws its three mutations once
                    if let Some(run) = self.run.as_mut().filter(|r| r.class == Class::Swarm && self.hive.is_empty()) {
                        self.hive = run.camp_mutations();
                    }
                }
            }
            Act::CampBack => {
                // back to the camp's choice — or, the choice made already (its words said), to the camp's end
                if let Screen::Camp { stage, said } = &mut self.screen {
                    *stage = if said.is_empty() { CampStage::Choose } else { CampStage::Done };
                }
            }
            Act::Workshop => {
                if let Screen::Camp { stage, .. } = &mut self.screen {
                    *stage = CampStage::Workshop { held: None };
                    self.ui.opened = self.ui.t;
                }
            }
            Act::Socket(m, j) => {
                if let (Some(run), Screen::Camp { stage: CampStage::Workshop { held }, .. }) = (&mut self.run, &mut self.screen) {
                    let Some(member) = run.army.get(m) else { return };
                    // a core: picked up, put back, or swapped with the one held
                    if j == CORE {
                        match *held {
                            Some(h) if h == (m, j) => *held = None,
                            Some((hm, CORE)) => {
                                if !run.swap_cores(hm, m) {
                                    return;
                                }
                                *held = None;
                            }
                            _ if member.t.golem => *held = Some((m, CORE)),
                            _ => return,
                        }
                        self.demo.ui_sound("toggle");
                        return;
                    }
                    let filled = j < member.mods.len();
                    match *held {
                        None if filled => *held = Some((m, j)),
                        None => return,
                        Some(h) if h == (m, j) => *held = None,
                        // an empty cell: the module moves there, free
                        Some((hm, hj)) if !filled => {
                            if !run.move_module(hm, hj, m) {
                                return;
                            }
                            *held = None;
                        }
                        // another module of the frame: the one held melted into it
                        Some((hm, hj)) if run.can_melt(hm, hj, m, j) => {
                            run.melt(hm, hj, m, j);
                            *held = None;
                            self.demo.ui_sound("heal");
                            return;
                        }
                        Some(_) => *held = Some((m, j)),
                    }
                    self.demo.ui_sound("toggle");
                }
            }
            Act::CloseFind => {
                if let Screen::Rewards { pick, .. } = &mut self.screen {
                    *pick = None;
                }
            }
            Act::CampPick(m) => {
                if let (Some(run), Screen::Camp { stage, said }) = (&mut self.run, &mut self.screen) {
                    if run.class == Class::Swarm {
                        // the Hive's mutation taken, onto the whole swarm
                        let Some(o) = self.hive.get(m).cloned() else { return };
                        if !run.take_find(&o, Some(&sim::run::Target::Form(sim::run::SWARM.to_string()))) {
                            return;
                        }
                        self.hive.clear();
                        *said = tf("camp.done.up.s", &[("name", &t(&format!("find.{}", o.key)))]);
                        self.demo.ui_sound("heal");
                    } else {
                        let name = run.army[m].t.name.to_string();
                        run.camp_upgrade(m);
                        *said = tf("camp.done.up", &[("name", &name)]);
                    }
                    *stage = CampStage::Done;
                }
            }
            Act::Resume | Act::CloseOverlay => {
                self.overlays.pop();
            }
            Act::Volume(which, d) => {
                let s = &mut self.settings;
                let v = match which {
                    0 => &mut s.volume,
                    1 => &mut s.music_vol,
                    2 => &mut s.battle_vol,
                    _ => &mut s.ui_vol,
                };
                *v = (*v as i32 + d).clamp(0, 10) as u8;
                self.settings.save();
                self.apply_volume();
            }
            Act::Hints => {
                self.settings.hints = !self.settings.hints;
                if self.settings.hints {
                    self.settings.hints_seen = 0;
                }
                self.settings.save();
            }
            Act::Lang => {
                let langs = crate::text::langs();
                let i = langs.iter().position(|(c, _)| *c == self.settings.lang).map_or(0, |i| (i + 1) % langs.len().max(1));
                if let Some((code, _)) = langs.get(i) {
                    self.settings.lang = code.clone();
                    crate::text::set_lang(code);
                    self.settings.save();
                }
            }
            Act::Fullscreen => {
                self.settings.fullscreen = !self.settings.fullscreen;
                self.want_fullscreen = Some(self.settings.fullscreen);
                self.settings.save();
            }
            Act::Camera => {
                // through the levels: the whole field, then nearer and nearer, round to the whole field again
                let next = (self.settings.cam_level() + 1) % 5;
                self.settings.set_cam_level(next);
                self.settings.save();
            }
            Act::UiScale => {
                self.settings.ui_scale = (self.settings.ui_scale + 1) % 4;
                self.settings.save();
            }
            Act::Speed => {
                self.settings.speed = match self.settings.speed {
                    1 => 2,
                    2 => 4,
                    _ => 1,
                };
                self.settings.save();
            }
        }
    }
}

// ---------------------------------------------------------------- the menu, the class, the leader

/// Which build this is: the commit it was built from (CI sets GAM2_BUILD), «dev» for a local one.
pub fn build() -> String {
    option_env!("GAM2_BUILD").map(|s| s.chars().take(7).collect()).filter(|s: &String| !s.is_empty()).unwrap_or_else(|| "dev".to_string())
}

fn menu(ui: &mut Ui, cv: &mut Image, a: &Assets, saved: Option<u32>, profile: &crate::game::Profile) -> Option<Act> {
    ui::motes(cv, ui.t, Rect::new(250, 120, 300, 300), 26, Class::Foundry, 1.0);
    ui::motes(cv, ui.t, Rect::new(680, 160, 240, 260), 14, Class::Swarm, 0.8);
    a.fonts["text16"].draw(cv, &t("menu.title"), 480, 48, [176, 150, 112], Some(EDGE), Align::Center, 1.0);
    let mut act = None;
    if ui.lever(cv, a, "new", 24, 452, (272, 64), &t("menu.new"), true) || ui.key(Key::Enter) {
        act = Some(Act::NewRun);
    }
    if let Some(n) = saved {
        if ui.tag(cv, a, "cont", 360, 452, &tf("menu.continue", &[("n", &n)]), "brass", true) {
            act = Some(Act::ContinueDefense);
        }
    } else {
        ui.tag(cv, a, "cont", 360, 452, &tf("menu.continue", &[("n", &"–")]), "dull", false);
    }
    if ui.tag(cv, a, "set", 650, 452, &t("menu.settings"), "steel", true) {
        act = Some(Act::Settings);
    }
    if ui.tag(cv, a, "about", 360, 492, &t("menu.about"), "steel", true) {
        act = Some(Act::About);
    }
    if ui.tag(cv, a, "help", 505, 492, &t("menu.help"), "steel", true) {
        act = Some(Act::Help);
    }
    if ui.tag(cv, a, "quit", 650, 492, &t("menu.quit"), "rust", true) {
        act = Some(Act::Quit);
    }
    // what the runs have opened: the button above the others, the experience on it
    let label = tf("menu.unlocks", &[("n", &profile.xp)]);
    if ui.tag(cv, a, "unlocks", 24, 412, &label, "brass", true) {
        act = Some(Act::Unlocks);
    }
    // which build: up in the corner, clear of the buttons
    ui.at(cv, At::TopRight);
    text(cv, a, &tf("menu.version", &[("v", &build())]), 948, 8, PALE, Align::Right);
    act
}

fn class_pick(ui: &mut Ui, cv: &mut Image, a: &Assets) -> Option<Act> {
    heading(cv, a, &t("class.title"), 480, 8, 24, TITLE_F, Align::Center);
    // the halves reach the canvas's edges
    let (lm, rm) = (ui.ox, ui.cw - crate::render::W - ui.ox);
    let left = Rect::new(-lm, 44, 480 + lm, 396);
    let right = Rect::new(480, 44, 480 + rm, 396);
    let (lo, lk) = ui.hot("half_f", left);
    let (ro, rk) = ui.hot("half_s", right);
    // the half under the mouse bright, the other sinking back
    if rk > 0.01 {
        cv.fill(left.x, left.y, left.w, left.h, [0, 0, 0, (115.0 * rk) as u8]);
    }
    if lk > 0.01 {
        cv.fill(right.x, right.y, right.w, right.h, [0, 0, 0, (115.0 * lk) as u8]);
    }
    ui::motes(cv, ui.t, Rect::new(140, 100, 200, 220), 18, Class::Foundry, 0.4 + 0.6 * lk);
    ui::motes(cv, ui.t, Rect::new(560, 120, 360, 200), 14, Class::Swarm, 0.4 + 0.6 * rk);
    cell(ui, cv, a, Class::Foundry, Rect::new(30, 312, 418, 98), if lo { "hi" } else { "normal" });
    heading(cv, a, &t("class.foundry"), 44, 320, 16, ([255, 210, 140], [130, 90, 40]), Align::Left);
    text(cv, a, &t("class.foundry.l1"), 44, 344, INK, Align::Left);
    text(cv, a, &t("class.foundry.l2"), 44, 364, MUTED, Align::Left);
    text(cv, a, &t("class.leaders"), 44, 384, MUTED, Align::Left);
    cell(ui, cv, a, Class::Swarm, Rect::new(512, 312, 418, 98), if ro { "hi" } else { "normal" });
    heading(cv, a, &t("class.swarm"), 526, 320, 16, (ACID, [70, 150, 50]), Align::Left);
    text(cv, a, &t("class.swarm.l1"), 526, 344, INK, Align::Left);
    text(cv, a, &t("class.swarm.l2"), 526, 364, MUTED, Align::Left);
    text(cv, a, &t("class.leaders"), 526, 384, MUTED, Align::Left);
    let mut act = None;
    if ui.lever(cv, a, "cf", 24, 462, (244, 52), &t("class.foundry"), true) || ui.clicked(left) {
        act = Some(Act::ToLeaders(Class::Foundry));
    }
    if ui.chitin(cv, a, "cs", Rect::new(660, 458, 276, 56), &t("class.swarm"), "acid", true, true) || ui.clicked(right) {
        act = Some(Act::ToLeaders(Class::Swarm));
    }
    if ui.tag(cv, a, "back", 336, 470, &t("back"), "steel", true) {
        act = Some(Act::ToMenu);
    }
    act
}

fn leaders(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, chosen: &mut usize, profile: &crate::game::Profile) -> Option<Act> {
    let f6 = ((ui.t * 8.0) as usize) % 6;
    let c = ci(cls);
    let mut act = None;
    let shut = profile.locked();
    let need = |i: usize| -> Option<u32> {
        let key = cls.leader_keys()[i];
        sim::data::unlocks().tiers.iter().find(|t| t.open.iter().any(|k| k == key)).map(|t| t.xp).filter(|_| shut.iter().any(|k| k == key))
    };
    if need(*chosen).is_some() {
        *chosen = (0..4).find(|&i| need(i).is_none()).unwrap_or(0);
    }
    for i in 0..4 {
        let rect = match cls {
            Class::Foundry => Rect::new(14 + i as i32 * 236, 54, 227, 402),
            Class::Swarm => Rect::new(480 + ((i as f32 - 1.5) * 232.0) as i32 - 110, 50, 220, 410),
        };
        let (over, k) = ui.hot(&format!("lead{i}"), rect);
        if i == *chosen {
            let key = match cls {
                Class::Foundry => format!("pick_f{i}_{f6}"),
                Class::Swarm => format!("pick_s{i}"),
            };
            if let Some(p) = a.ui.get(&key) {
                let at = p.meta["at"].as_array().map(|v| (v[0].as_i64().unwrap_or(0) as i32, v[1].as_i64().unwrap_or(0) as i32)).unwrap_or((0, 0));
                cv.blit(&p.img, at.0, at.1, false, 1.0);
            }
            if cls == Class::Foundry {
                ui::sparks(cv, ui.t, rect.cx() - 50, 290, 8, 1.0, i as u32 * 7);
                ui::sparks(cv, ui.t, rect.cx() + 54, 286, 6, 1.0, i as u32 * 7 + 3);
            }
        } else if k > 0.01 {
            let g = if cls == Class::Foundry { [255, 150, 70] } else { [150, 230, 70] };
            cv.glow(rect.cx() as f32, rect.cy() as f32 - 30.0, 120.0, g, 0.08 * k);
        }
        let sel = i == *chosen;
        let name = t(&format!("leader.{c}.{i}.name"));
        let epi = t(&format!("leader.{c}.{i}.epi"));
        // a leader still shut: dark, and how much experience opens it in place of its rule
        let shut_at = need(i);
        let rule = match shut_at {
            Some(xp) => tf("leaders.locked", &[("n", &xp), ("have", &profile.xp)]),
            None => t(&format!("leader.{c}.{i}.rule")),
        };
        if shut_at.is_some() {
            cv.fill(rect.x + 6, rect.y + 40, rect.w - 12, rect.h - 120, [6, 4, 8, 190]);
            ui.icon(cv, a, "glyph/прикован", rect.cx() - 16, rect.cy() - 40, 4, 0.9);
        }
        match cls {
            Class::Foundry => {
                let cx = rect.cx();
                a.fonts["title16"].draw(cv, &name.to_uppercase(), cx, 68, if sel { [255, 210, 140] } else { INK }, Some(EDGE), Align::Center, 1.0);
                text(cv, a, &epi, cx, 86, if sel { BRASS } else { MUTED }, Align::Center);
                let mut y = 404;
                for l in a.fonts["text16"].wrap(&rule, 200) {
                    text(cv, a, &l, cx, y, if sel { GOLD } else { MUTED }, Align::Center);
                    y += 18;
                }
            }
            Class::Swarm => {
                let cx = 480 + ((i as f32 - 1.5) * 232.0) as i32;
                let ecol = [[230, 190, 80], [190, 150, 240], [230, 70, 50], [120, 210, 90]][i];
                heading(cv, a, &name.to_uppercase(), cx, 100, 16, if sel { (ACID2, [90, 150, 40]) } else { (INK, [120, 110, 130]) }, Align::Center);
                text(cv, a, &epi, cx, 122, ecol, Align::Center);
                // a third line starts the rule a line higher: it must end above the light at the card's foot
                let lines = a.fonts["text16"].wrap(&rule, 176);
                let mut y = 352 - 18 * (lines.len() as i32 - 2).max(0);
                for l in lines {
                    text(cv, a, &l, cx, y, if sel { ACID2 } else { MUTED }, Align::Center);
                    y += 18;
                }
            }
        }
        // a right click: the leader and its army to start with, sheet by sheet
        if ui.rclicked(rect) {
            let army = sim::data::army(cls.leaders()[i]);
            let mut items = grouped(&army, false);
            items.sort_by_key(|it| !it.t.has(sim::model::Trait::Leader));
            act = Some(Act::Inspect(t(&format!("leader.{c}.{i}.name")), items, 0));
        }
        if over && ui.clicked(rect) && shut_at.is_none() {
            *chosen = i;
            ui.sound("toggle");
        }
    }
    for d in 0..4u8 {
        if ui.key(Key::Digit(d + 1)) && need(d as usize).is_none() {
            *chosen = d as usize;
        }
    }
    // the level of Heat, once a win has opened one: arrows either side, what it puts on under the mouse
    let open = profile.heat_open[c];
    if open > 0 {
        let h = profile.heat[c].min(open);
        let label = if h > 0 { tf("heat.name", &[("n", &roman(h))]) } else { t("heat.zero") };
        let w = a.fonts["title16"].width(&label);
        let (cx, y) = (480, 476);
        let r = Rect::new(cx - w / 2 - 8, y - 4, w + 16, 26);
        cv.fill(r.x, r.y, r.w, r.h, [12, 8, 10, 200]);
        a.fonts["title16"].draw(cv, &label, cx, y + 1, if h > 0 { [255, 140, 70] } else { MUTED }, Some(EDGE), Align::Center, 1.0);
        if ui.hot("heatlbl", r).0 {
            ui.tooltip(burden_tip(h, &[]));
        }
        if h > 0 && arrow(ui, cv, a, "heatdn", r.x - 26, y, true) {
            act = Some(Act::Heat(-1));
        }
        if h < open && arrow(ui, cv, a, "heatup", r.x + r.w + 6, y, false) {
            act = Some(Act::Heat(1));
        }
    }
    match cls {
        Class::Foundry => {
            heading(cv, a, &t("leaders.title"), 480, 8, 24, TITLE_F, Align::Center);
            text(cv, a, &t("leaders.sub.foundry"), 16, 13, [255, 170, 80], Align::Left);
            if ui.tag(cv, a, "back", 12, 482, &t("back"), "steel", true) {
                act = Some(Act::ToClass);
            }
            if ui.lever(cv, a, "go", 652, 478, (244, 52), &t("leaders.go"), true) || ui.key(Key::Enter) {
                act = Some(Act::ToMap(cls, *chosen));
            }
        }
        Class::Swarm => {
            let w = a.fonts["title24"].width(&t("leaders.title"));
            heading(cv, a, &t("leaders.title"), 16, 6, 24, TITLE_S, Align::Left);
            heading(cv, a, &t("leaders.sub.swarm"), 16 + w + 40, 8, 24, (ACID, [70, 130, 40]), Align::Left);
            if ui.chitin(cv, a, "back", Rect::new(12, 474, 288, 50), &t("back"), "chitin", true, true) {
                act = Some(Act::ToClass);
            }
            if ui.chitin(cv, a, "go", Rect::new(660, 470, 288, 58), &t("leaders.go"), "acid", true, true) || ui.key(Key::Enter) {
                act = Some(Act::ToMap(cls, *chosen));
            }
        }
    }
    rmb_hint(ui, cv, a, "hint.rmb.leader", 480, if profile.heat_open[c] > 0 { 508 } else { 504 }, Align::Center);
    act
}

// ---------------------------------------------------------------- the map of the frontiers

/// A one-pixel frame round `r` (a choice lit).
fn frame_px(cv: &mut Image, r: Rect, c: [u8; 3]) {
    let c = [c[0], c[1], c[2], 255];
    cv.fill(r.x - 1, r.y - 1, r.w + 2, 1, c);
    cv.fill(r.x - 1, r.y + r.h, r.w + 2, 1, c);
    cv.fill(r.x - 1, r.y, 1, r.h, c);
    cv.fill(r.x + r.w, r.y, 1, r.h, c);
}

/// Where a frontier lies on the map's picture: its column and row (frontiers.ron, `at`) in the map's panel.
fn front_at(f: &sim::data::Frontier) -> (i32, i32) {
    (62 + f.at.0 * 43, 92 + f.at.1 * 56)
}

/// A frontier's words for its panel: its land (each kind once), its sky, its first faction, its rule, how much harder.
fn front_lines(f: &sim::data::Frontier) -> Vec<(String, [u8; 3])> {
    use sim::data::{FrontRule, Land};
    let mut out = vec![];
    let mut kinds: Vec<Land> = vec![];
    for p in &f.terrain {
        if !kinds.contains(&p.kind) {
            kinds.push(p.kind);
        }
    }
    for k in kinds {
        let key = match k {
            Land::Rock => "land.rock",
            Land::Water => "land.water",
            Land::Oil => "land.oil",
            Land::Goo => "land.goo",
            Land::Fault => "land.fault",
        };
        out.push((t(key), PALE));
    }
    if let Some(w) = f.sky {
        out.push((tf("map.sky", &[("w", &t(&format!("weather.{}", w.key())))]), BLUE));
    }
    if let Some(k) = &f.first {
        out.push((tf("map.first", &[("f", &t(&format!("faction.{k}")))]), PALE));
    }
    let rule = match f.rule {
        FrontRule::Plain => None,
        FrontRule::Rich => Some("rule.rich"),
        FrontRule::Ruins => Some("rule.ruins"),
        FrontRule::Last => Some("rule.last"),
    };
    if let Some(r) = rule {
        out.push((t(r), GOLD));
    }
    if (f.curve - 1.0).abs() > 0.01 {
        let n = format!("{:.2}", f.curve).trim_end_matches('0').trim_end_matches('.').replace('.', ",");
        out.push((tf("map.harder", &[("n", &n)]), RED));
    }
    if out.is_empty() {
        out.push((t("land.none"), MUTED));
    }
    out
}

/// The map of the frontiers: the frontiers and the roads between them — held (gold), open, shut (dark, locked); the
/// one chosen lit, its panel at the right (its words, its land and rule, its record); the defense begun on it.
fn map(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, leader: usize, (chosen, legacy, way): (&str, Option<&str>, Option<&str>), profile: &crate::game::Profile) -> Option<Act> {
    let all = &sim::data::frontiers().frontiers;
    let open = profile.fronts_open();
    let mut act = None;
    let foundry = cls == Class::Foundry;
    let lit = if foundry { [255, 170, 70] } else { [150, 230, 70] };
    heading(cv, a, &t("map.title"), 480, 8, 24, if foundry { TITLE_F } else { TITLE_S }, Align::Center);
    let field = Rect::new(16, 46, 600, 420);
    cv.fill(field.x, field.y, field.w, field.h, [10, 8, 12, 176]);
    cv.fill(field.x, field.y, field.w, 1, [120, 96, 70, 200]);
    cv.fill(field.x, field.y + field.h - 1, field.w, 1, [120, 96, 70, 200]);
    // the roads first, under the frontiers: dotted, bright where both ends are open
    for f in all {
        let (ax, ay) = front_at(f);
        for n in &f.next {
            let Some(g) = sim::data::frontier(n) else { continue };
            let (bx, by) = front_at(g);
            let both = open.contains(&f.key.as_str()) && open.contains(&g.key.as_str());
            let steps = ((bx - ax).abs().max((by - ay).abs()) / 3).max(1);
            for k in 0..=steps {
                if k % 2 == 1 {
                    continue;
                }
                let (x, y) = (ax + (bx - ax) * k / steps, ay + (by - ay) * k / steps);
                let c = if both { [196, 170, 120, 255] } else { [70, 62, 64, 255] };
                cv.blend_px(x, y, c, 0.9);
                cv.blend_px(x + 1, y, c, 0.9);
                cv.blend_px(x, y + 1, c, 0.6);
            }
        }
    }
    for f in all {
        let (cx, cy) = front_at(f);
        let is_open = open.contains(&f.key.as_str());
        let rec = profile.fronts.get(&f.key).copied().unwrap_or_default();
        let sel = f.key == chosen;
        let r = Rect::new(cx - 22, cy - 18, 44, 44);
        let (over, k) = ui.hot(&format!("front_{}", f.key), r);
        if sel {
            cv.glow(cx as f32, cy as f32, 34.0, lit, 0.28 + 0.06 * (ui.t * 3.0).sin());
        } else if k > 0.01 && is_open {
            cv.glow(cx as f32, cy as f32, 28.0, lit, 0.14 * k);
        }
        // the frontier: a diamond of stone; a held one gold, the last one bigger
        let rad: i32 = if f.rule == sim::data::FrontRule::Last { 14 } else { 11 };
        let (fill, rim): ([u8; 3], [u8; 3]) = if rec.held {
            ([220, 170, 60], [120, 80, 30])
        } else if is_open {
            if foundry { ([150, 140, 132], [70, 62, 58]) } else { ([120, 170, 80], [50, 80, 36]) }
        } else {
            ([44, 40, 46], [24, 22, 26])
        };
        for dy in -rad..=rad {
            for dx in -rad..=rad {
                let d = dx.abs() + dy.abs();
                if d > rad {
                    continue;
                }
                let c = if d >= rad - 1 { rim } else if dy < 0 && d < rad - 4 { [fill[0].saturating_add(24), fill[1].saturating_add(24), fill[2].saturating_add(20)] } else { fill };
                cv.blend_px(cx + dx, cy + dy, [c[0], c[1], c[2], 255], 1.0);
            }
        }
        if sel {
            for dy in -(rad + 3)..=(rad + 3) {
                for dx in -(rad + 3)..=(rad + 3) {
                    if dx.abs() + dy.abs() == rad + 3 && (dx + dy) % 2 == 0 {
                        cv.blend_px(cx + dx, cy + dy, [lit[0], lit[1], lit[2], 255], 1.0);
                    }
                }
            }
        }
        if !is_open {
            ui.icon(cv, a, "glyph/прикован", cx - 8, cy - 8, 1, 0.8);
        }
        let name = t(&format!("front.{}", f.key));
        let col = if rec.held { GOLD } else if is_open { INK } else { MUTED };
        a.fonts["text16"].draw(cv, &name, cx, cy + rad + 6, col, Some(EDGE), Align::Center, 1.0);
        if over {
            if !is_open {
                ui.tooltip(vec![(name.clone(), MUTED), (t("map.shut"), PALE)]);
            }
            if ui.clicked(r) {
                if is_open {
                    act = Some(Act::PickFront(f.key.clone()));
                } else {
                    ui.sound("click");
                }
            }
        }
    }
    // the chosen one's panel
    let panel = Rect::new(632, 46, 312, 420);
    cv.fill(panel.x, panel.y, panel.w, panel.h, [10, 8, 12, 200]);
    let f = sim::data::frontier(chosen).or_else(|| sim::data::frontier(&sim::data::frontiers().start));
    let can = f.is_some_and(|f| open.contains(&f.key.as_str()));
    if let Some(f) = f {
        let rec = profile.fronts.get(&f.key).copied().unwrap_or_default();
        let mut y = panel.y + 14;
        a.fonts["title16"].draw(cv, &t(&format!("front.{}", f.key)).to_uppercase(), panel.cx(), y, if foundry { [255, 210, 140] } else { ACID2 }, Some(EDGE), Align::Center, 1.0);
        y += 28;
        for l in a.fonts["text16"].wrap(&t(&format!("front.{}.l", f.key)), panel.w - 28).into_iter().take(6) {
            text(cv, a, &l, panel.x + 14, y, MUTED, Align::Left);
            y += 18;
        }
        y += 10;
        cv.fill(panel.x + 14, y - 6, panel.w - 28, 1, [120, 96, 70, 200]);
        for (line, c) in front_lines(f) {
            for l in a.fonts["text16"].wrap(&line, panel.w - 28) {
                text(cv, a, &l, panel.x + 14, y, c, Align::Left);
                y += 18;
            }
        }
        let goal = if rec.held {
            (tf("map.held", &[("n", &rec.best)]), GOLD)
        } else if rec.best > 0 {
            (tf("map.best", &[("n", &rec.best), ("all", &crate::defense::HOLD)]), PALE)
        } else {
            (tf("map.goal", &[("all", &crate::defense::HOLD)]), PALE)
        };
        let lines = a.fonts["text16"].wrap(&goal.0, panel.w - 28);
        let top = panel.y + panel.h - 14 - 18 * lines.len() as i32;
        let mut y = top;
        for l in lines {
            text(cv, a, &l, panel.x + 14, y, goal.1, Align::Left);
            y += 18;
        }
        // the hero's ways by name: none, the first, the second — a shut one's trial under the mouse; a row too narrow
        // for them goes on in another
        let ways = sim::data::ways_of(cls.leader_keys()[leader]);
        let way = way.filter(|k| profile.way_open(k) && ways.iter().any(|w| w.key == *k));
        let chips: Vec<(Option<&sim::data::Way>, String)> =
            std::iter::once((None, t("map.way.free"))).chain(ways.iter().map(|w| (Some(*w), t(&format!("way.{}", w.key))))).collect();
        let right = panel.x + panel.w - 14;
        let mut at = vec![];
        let (mut x, mut row) = (panel.x + 14, 0);
        for (w, name) in &chips {
            let lock = if w.is_some_and(|w| !profile.way_open(&w.key)) { 20 } else { 0 };
            let cw = a.fonts["text16"].width(name) + 16 + lock;
            if x + cw > right && x > panel.x + 14 {
                (x, row) = (panel.x + 14, row + 1);
            }
            at.push((x, row, cw));
            x += cw + 6;
        }
        let wy = top - 12 - 22 - 28 * row;
        cv.fill(panel.x + 14, wy - 6, panel.w - 28, 1, [120, 96, 70, 200]);
        for (i, ((w, name), (x, row, cw))) in chips.iter().zip(at).enumerate() {
            let r = Rect::new(x, wy + 28 * row, cw, 22);
            let open = w.is_none_or(|w| profile.way_open(&w.key));
            let on = way == w.map(|w| w.key.as_str());
            cv.fill(r.x, r.y, r.w, r.h, if open { [30, 24, 30, 220] } else { [14, 12, 16, 200] });
            let tx = if open {
                r.x + 8
            } else {
                ui.icon(cv, a, "glyph/прикован", r.x + 5, r.y + 3, 1, 0.8);
                r.x + 26
            };
            a.fonts["text16"].draw(cv, name, tx, r.y + 3, if on { GOLD } else if open { PALE } else { MUTED }, Some(EDGE), Align::Left, 1.0);
            if on {
                frame_px(cv, r, lit);
            }
            let (over, _) = ui.hot(&format!("way_{i}"), r);
            if over {
                let tip = match w {
                    None => vec![(t("map.way.free"), GOLD), (t("map.way.l"), INK)],
                    Some(w) => {
                        let mut tip = vec![(t(&format!("way.{}", w.key)), GOLD), (t(&format!("way.{}.l", w.key)), INK)];
                        let trial = tf(&format!("way.{}.trial", w.key), &[("n", &w.n)]);
                        tip.push((if open { tf("map.way.met", &[("t", &trial)]) } else { tf("map.way.trial", &[("t", &trial)]) }, if open { MUTED } else { RED }));
                        tip
                    }
                };
                ui.tooltip(tip);
                if ui.clicked(r) {
                    if open {
                        act = Some(Act::PickWay(w.map(|w| w.key.clone())));
                    } else {
                        ui.sound("click");
                    }
                }
            }
        }
        let top = wy;
        // the leader's legacies, one to take (none at first)
        let mine = profile.legacies(cls, leader);
        if !mine.is_empty() {
            let mut y = top - 12 - 24 * (mine.len() as i32 + 1) - 22;
            cv.fill(panel.x + 14, y - 6, panel.w - 28, 1, [120, 96, 70, 200]);
            let head = Rect::new(panel.x + 14, y, panel.w - 28, 18);
            text(cv, a, &t(&format!("map.legacy.{}", ci(cls))), head.x, y, GOLD, Align::Left);
            if ui.hot("legacy_head", head).0 {
                ui.tooltip(vec![(t(&format!("map.legacy.{}", ci(cls))), GOLD), (t(&format!("map.legacy.l.{}", ci(cls))), INK)]);
            }
            y += 22;
            let none = t("map.legacy.none");
            let w = a.fonts["text16"].width(&none) + 20;
            let r = Rect::new(panel.x + 14, y, w, 22);
            cv.fill(r.x, r.y, r.w, r.h, [14, 12, 16, 200]);
            a.fonts["text16"].draw(cv, &none, r.x + 10, r.y + 3, if legacy.is_none() { INK } else { PALE }, Some(EDGE), Align::Left, 1.0);
            if legacy.is_none() {
                frame_px(cv, r, lit);
            }
            let (over, _) = ui.hot("legacy_none", r);
            if over && ui.clicked(r) {
                act = Some(Act::PickLegacy(None));
            }
            for k in mine {
                y += 24;
                let w = unlock_chip(ui, cv, a, k, panel.x + 14, y, true);
                let r = Rect::new(panel.x + 14, y, w, 22);
                if legacy == Some(k.as_str()) {
                    frame_px(cv, r, lit);
                }
                if ui.clicked(r) {
                    act = Some(Act::PickLegacy(Some(k.clone())));
                }
            }
        }
    }
    if foundry {
        if ui.tag(cv, a, "back", 12, 482, &t("back"), "steel", true) {
            act = Some(Act::BackToLeaders(cls, leader));
        }
        if (ui.lever(cv, a, "go", 652, 478, (244, 52), &t("map.go"), can) || ui.key(Key::Enter)) && can {
            act = Some(Act::StartDefense(cls, leader));
        }
    } else {
        if ui.chitin(cv, a, "back", Rect::new(12, 474, 288, 50), &t("back"), "chitin", true, true) {
            act = Some(Act::BackToLeaders(cls, leader));
        }
        if (ui.chitin(cv, a, "go", Rect::new(660, 470, 288, 58), &t("map.go"), "acid", can, true) || ui.key(Key::Enter)) && can {
            act = Some(Act::StartDefense(cls, leader));
        }
    }
    act
}

// ---------------------------------------------------------------- the fork

fn road_state(k: Kind) -> &'static str {
    match k {
        Kind::Fight => "normal",
        Kind::Elite => "rare",
        Kind::Boss => "broken",
        Kind::Merchant => "trophy",
        Kind::Event => "new",
        Kind::Camp => "hi",
        Kind::Ambush => "rare",
    }
}

fn fork(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run) -> Option<Act> {
    let cls = run.class;
    let c = ci(cls);
    ui::motes(cv, ui.t, widen(ui, Rect::new(0, 60, 960, 400)), 30, cls, 0.7);
    let sub = if run.boss_next() { t("fork.sub.boss") } else { t("fork.sub") };
    top(ui, cv, a, run, &t(&format!("fork.title.{c}")), &sub);
    ui.at(cv, At::Top);
    progress(ui, cv, a, run, 76);
    bottom(ui, cv, a, cls);
    let mut act = None;
    let n = run.path.len() as i32;
    let (cw, gap) = (262, 26);
    let x0 = (960 - n * cw - (n - 1) * gap) / 2;
    for (i, node) in run.path.iter().enumerate() {
        let r = Rect::new(x0 + i as i32 * (cw + gap), 104 + ui.rise(i), cw, 352);
        let (_, k, hit) = ui.card(cv, a, cls, &format!("road{i}"), r, road_state(node.kind), true);
        let r = r.shift(0, -(k * 4.0).round() as i32);
        let label = match node.kind {
            Kind::Fight => t("node.fight"),
            Kind::Elite => t("node.elite"),
            Kind::Boss => t("node.boss"),
            Kind::Merchant => t("node.merchant"),
            Kind::Event => t("node.event"),
            Kind::Camp => t(&format!("node.camp.{c}")),
            Kind::Ambush => t("node.ambush"),
        };
        let hc = match node.kind {
            Kind::Elite => (GOLD, [140, 96, 40]),
            Kind::Boss => ([255, 150, 120], [140, 40, 30]),
            Kind::Event => (BLUE, [60, 100, 140]),
            _ => cols(cls),
        };
        heading(cv, a, &label, r.cx(), r.y + 14, 16, hc, Align::Center);
        if node.kind.is_battle() {
            // how dangerous: a skull a step, its words under the mouse
            for d in 0..node.danger as i32 {
                ui.icon(cv, a, "glyph/гибель", r.x + r.w - 30 - d * 22, r.y + 12, 2, 1.0);
            }
            let sk = Rect::new(r.x + r.w - 30 - (node.danger as i32 - 1) * 22, r.y + 8, node.danger as i32 * 22, 24);
            if ui.hot(&format!("danger{i}"), sk).0 {
                ui.tooltip(vec![(t(&format!("danger.{}", node.danger.clamp(1, 3))), if node.danger >= 2 { RED } else { INK })]);
            }
        }
        a.fonts["text16"].draw(cv, &format!("{}", i + 1), r.x + 14, r.y + 12, PALE, Some(EDGE), Align::Left, 1.0);
        let scene = Rect::new(r.x + 14, r.y + 42, r.w - 28, 168);
        cv.fill(scene.x, scene.y, scene.w, scene.h, [8, 6, 10, 170]);
        cv.fill(scene.x, scene.y, scene.w, 1, [0, 0, 0, 255]);
        match node.kind {
            k if k.is_battle() => {
                // the enemy's army as it would stand, facing us, on a patch of the battlefield; small bodies shown
                // twice as close
                let gs = groups(&node.enemy);
                let mut sorted = gs.clone();
                sorted.sort_by_key(|(t, _)| std::cmp::Reverse(t.size));
                let zoom = if sorted.iter().all(|(t, _)| t.size <= 2) { 2 } else { 1 };
                vignette(cv, scene, zoom, |sc| {
                    let (w, h) = (sc.w, sc.h);
                    sc.blit_region(&a.ground, 300, 120, w, h, 0, 0, false, 1.0);
                    sc.dim(0, 0, w, h, 0.7);
                    let tall = sorted.iter().map(|(t, _)| small_height(a, t)).max().unwrap_or(0);
                    for (j, (t, cnt)) in sorted.iter().enumerate().take(8) {
                        let (gx, gy) = scene_spot(j as i32, sorted.len().min(8) as i32, w, h, tall);
                        // a flock: a few bodies of it, not one
                        let show = (*cnt).min(3) as i32;
                        for b in (0..show).rev() {
                            let (dx, dy) = [(0, 0), (-7, -4), (7, -5)][b as usize];
                            sc.shadow((gx + dx) as f32, (gy + dy) as f32, 14.0, 3.0);
                            small(sc, a, t, gx + dx, gy + dy, true, false);
                        }
                    }
                });
                let tall = sorted.iter().map(|(t, _)| small_height(a, t)).max().unwrap_or(0);
                for (j, (_, cnt)) in sorted.iter().enumerate().take(8) {
                    let (w, h) = (scene.w / zoom, scene.h / zoom);
                    let (gx, gy) = scene_spot(j as i32, sorted.len().min(8) as i32, w, h, tall);
                    if *cnt > 1 {
                        a.fonts["text16"].draw(cv, &format!("×{cnt}"), scene.x + gx * zoom + 14, scene.y + gy * zoom - 6, GOLD, Some(EDGE), Align::Left, 1.0);
                    }
                }
                cv.glow(scene.cx() as f32, (scene.y + scene.h) as f32, 120.0, [200, 60, 30], 0.12);
                // the sky over the road: the scene under it, its name in the corner, what it does under the mouse
                if node.weather != sim::model::Weather::Clear {
                    use sim::model::Weather;
                    match node.weather {
                        Weather::Storm => {
                            cv.dim(scene.x, scene.y, scene.w, scene.h, 0.78);
                            for k in 0..40usize {
                                let h = (k * 2654435761usize) as u32;
                                let (x, y) = (scene.x + (h % scene.w as u32) as i32, scene.y + ((h >> 9) % scene.h as u32) as i32);
                                for j in 0..6 {
                                    cv.blend_px(x + j / 3, y + j, [170, 190, 230, 255], 0.4);
                                }
                            }
                        }
                        Weather::Night => cv.dim(scene.x, scene.y, scene.w, scene.h, 0.45),
                        Weather::Quake => {
                            let mut x = scene.cx();
                            for y in (scene.y..scene.y + scene.h).step_by(4) {
                                x += (((y * 31) % 7) - 3) / 2;
                                cv.fill(x - 1, y, 3, 4, [10, 6, 12, 255]);
                                cv.fill(x - 2, y, 1, 4, [150, 132, 110, 255]);
                            }
                        }
                        Weather::Clear => {}
                    }
                    let name = t(&format!("weather.{}", node.weather.key()));
                    a.fonts["text16"].draw(cv, &name, scene.x + 8, scene.y + 6, [150, 190, 255], Some(EDGE), Align::Left, 1.0);
                    let wr = Rect::new(scene.x + 4, scene.y + 4, a.fonts["text16"].width(&name) + 10, 22);
                    if ui.hot(&format!("weather{i}"), wr).0 {
                        ui.tooltip(vec![(name.clone(), [150, 190, 255]), (t(&format!("weather.{}.l", node.weather.key())), INK)]);
                    }
                }
                // an elite's face: its affix in the scene's lower corner, what it means under the mouse
                if node.affix != sim::model::Affix::None {
                    let name = t(&format!("affix.{}", node.affix.key()));
                    let w = a.fonts["text16"].width(&name);
                    let (ax, ay) = (scene.x + scene.w - 8 - w, scene.y + scene.h - 24);
                    a.fonts["text16"].draw(cv, &name, ax, ay, GOLD, Some(EDGE), Align::Left, 1.0);
                    if ui.hot(&format!("affix{i}"), Rect::new(ax - 4, ay - 2, w + 8, 22)).0 {
                        ui.tooltip(vec![(name.clone(), GOLD), (t(&format!("affix.{}.l", node.affix.key())), INK)]);
                    }
                }
                let total = node.enemy.len();
                // the world's faction the road leads against: its name, and under the mouse what it is strong and weak in
                match sim::data::faction_of(&node.enemy_key) {
                    Some(f) => {
                        let line = tf("node.faction", &[("f", &t(&format!("faction.{}", f.key))), ("n", &total)]);
                        text(cv, a, &line, r.cx(), r.y + 220, INK, Align::Center);
                        let w = a.fonts["text16"].width(&line);
                        if ui.hot(&format!("faction{i}"), Rect::new(r.cx() - w / 2 - 4, r.y + 218, w + 8, 22)).0 {
                            ui.tooltip(vec![
                                (t(&format!("faction.{}", f.key)), GOLD),
                                (t(&format!("faction.{}.strong", f.key)), INK),
                                (t(&format!("faction.{}.weak", f.key)), BLUE),
                            ]);
                        }
                    }
                    None => text(cv, a, &tf("node.enemy", &[("n", &total)]), r.cx(), r.y + 220, INK, Align::Center),
                }
                let summary: Vec<String> = gs
                    .iter()
                    .take(4)
                    .map(|(t, n)| {
                        let nm = t.name.split(' ').next().unwrap_or("");
                        if *n > 1 { format!("{nm} ×{n}") } else { nm.to_string() }
                    })
                    .collect();
                let mut y = r.y + 242;
                for l in a.fonts["text16"].wrap(&summary.join(" · "), r.w - 24).into_iter().take(2) {
                    text(cv, a, &l, r.cx(), y, MUTED, Align::Center);
                    y += 18;
                }
                // the reward
                let ry = r.y + r.h - 64;
                cv.fill(r.x + 20, ry - 6, r.w - 40, 1, [80, 70, 60, 255]);
                ui.icon(cv, a, currency_icon(cls), r.x + 30, ry + 2, 2, 1.0);
                a.fonts["title16"].draw(cv, &format!("+{}", node.reward), r.x + 58, ry + 2, GOLD, Some(EDGE), Align::Left, 1.0);
                let find = if node.danger >= 2 { t("node.find.rare") } else { t("node.find") };
                text(cv, a, &find, r.x + r.w - 20, ry + 2, if node.danger >= 2 { GOLD } else { INK }, Align::Right);
                if node.kind != Kind::Fight {
                    let p = a.ui.get("foundry/artifacts").map(|p| p.img.crop(0, 0, 16, 16).scaled(2));
                    if let Some(img) = p {
                        cv.blit(&img, r.x + 30, ry + 24, false, 1.0);
                    }
                    text(cv, a, &t("node.artifact"), r.x + 66, ry + 30, GOLD, Align::Left);
                }
            }
            Kind::Merchant => {
                let lantern = if cls == Class::Foundry { "lantern_on" } else { "swarm/lantern_on" };
                ui.put(cv, a, lantern, scene.x + 10, scene.y + 6, 1.0);
                ui.put(cv, a, lantern, scene.x + scene.w - 46, scene.y + 6, 1.0);
                let fl = 0.25 + 0.06 * (ui.t * 9.0).sin();
                cv.glow((scene.x + 28) as f32, (scene.y + 30) as f32, 40.0, [255, 170, 70], fl);
                cv.glow((scene.x + scene.w - 28) as f32, (scene.y + 30) as f32, 40.0, [255, 170, 70], fl);
                ui.put(cv, a, "anvil", scene.cx() - 36, scene.y + 110, 1.0);
                let g = ((ui.t * 6.0) as usize) % 8;
                ui.put(cv, a, &format!("gear_16_{g}"), scene.cx() - 50, scene.y + 52, 1.0);
                ui.put(cv, a, &format!("gear_10_{}", 7 - g), scene.cx() - 16, scene.y + 72, 1.0);
                ui.icon(cv, a, currency_icon(cls), scene.cx() + 20, scene.y + 66, 3, 1.0);
                let service = if cls == Class::Foundry { t("shop.service.0") } else { t("shop.service.1") };
                para(cv, a, &tf("node.merchant.l", &[("service", &service.to_lowercase())]), r.x + 20, r.y + 224, r.w - 40, MUTED);
            }
            Kind::Event => {
                let k2 = 0.6 + 0.4 * (ui.t * 2.5).sin();
                cv.glow(scene.cx() as f32, scene.cy() as f32, 70.0, [160, 120, 240], 0.25 * k2);
                a.fonts["title24"].draw_grad(cv, "?", scene.cx(), scene.cy() - 16, VIOLET, [90, 60, 140], EDGE, Align::Center, 1.0);
                para(cv, a, &t("node.event.l"), r.x + 20, r.y + 224, r.w - 40, MUTED);
            }
            Kind::Camp => {
                let fl = 0.35 + 0.1 * (ui.t * 7.0).sin() + 0.05 * (ui.t * 13.0).sin();
                let g = if cls == Class::Foundry { [255, 130, 50] } else { [140, 220, 70] };
                cv.glow(scene.cx() as f32, (scene.y + scene.h - 30) as f32, 80.0, g, fl);
                ui::motes(cv, ui.t, Rect::new(scene.cx() - 40, scene.y + 20, 80, scene.h - 40), 16, cls, 1.0);
                let icon = if cls == Class::Foundry { "glyph/ремонт" } else { "swarm/clutch" };
                let k = if cls == Class::Foundry { 4 } else { 3 };
                ui.icon(cv, a, icon, scene.cx() - 22, scene.y + 50, k, 1.0);
                para(cv, a, &t(&format!("node.camp.l.{c}")), r.x + 20, r.y + 224, r.w - 40, MUTED);
            }
            _ => {}
        }
        if node.kind.is_battle() && ui.rclicked(r) {
            act = Some(Act::Inspect(t("inspect.enemy"), grouped(&node.enemy, true), 0));
        }
        if hit || ui.key(Key::Digit(i as u8 + 1)) {
            act = Some(Act::Road(i));
        }
    }
    // the army on the sill, and its button
    ui.at(cv, At::BottomLeft);
    army_strip(cv, a, run, 190, 522, 740 + ui.cw - crate::render::W);
    if on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "army", 14, 484, &t("bar.army"), true)) {
        act = Some(Act::Army);
    }
    ui.at(cv, At::BottomRight);
    rmb_hint(ui, cv, a, "hint.rmb.road", 948, 500, Align::Right);
    act
}

// ---------------------------------------------------------------- the spoils

#[allow(clippy::too_many_arguments)]
fn rewards(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, list: &mut [(Reward, bool)], pick: Option<usize>, from: crate::game::Spoils) -> Option<Act> {
    use crate::game::Spoils;
    let cls = run.class;
    let c = ci(cls);
    ui::motes(cv, ui.t, widen(ui, Rect::new(0, 60, 960, 400)), 24, cls, if from == Spoils::Retreat { 0.2 } else { 0.6 });
    let (title, sub) = match from {
        Spoils::Battle => (t(&format!("rewards.title.{c}")), t("rewards.sub")),
        Spoils::Event => (t("rewards.title.event"), t("rewards.sub.event")),
        Spoils::Retreat => (t("rewards.title.retreat"), t("rewards.sub.retreat")),
    };
    top(ui, cv, a, run, &title, &sub);
    bottom(ui, cv, a, cls);
    let mut act = None;
    let panel = Rect::new(258, 66, 444, 390);
    if pick.is_none() {
        plate(ui, cv, a, cls, panel);
    }
    if pick.is_none() {
        let head = if from == Spoils::Retreat { t("battle.retreat") } else { t("battle.loot") };
        heading(cv, a, &head, panel.cx(), panel.y + 22, 24, cols(cls), Align::Center);
    }
    let mut y = panel.y + 70;
    let mut left = 0;
    // with the find open, the spoils under it don't answer; an overlay over both blocks the find too
    let outer = ui.blocked;
    if pick.is_some() {
        ui.blocked = true;
    }
    for (i, (r, taken)) in list.iter().enumerate() {
        if *taken || pick.is_some() {
            continue;
        }
        left += 1;
        let row = Rect::new(panel.x + 24, y + ui.rise(left), panel.w - 48, 52);
        let can = run.can_take(r);
        let (_, _, hit) = ui.card(cv, a, cls, &format!("rw{i}"), row, if can { "normal" } else { "locked" }, can);
        let ix = row.x + 16;
        let (label, col) = match r {
            Reward::Money(n) => {
                ui.icon(cv, a, currency_icon(cls), ix, row.y + 16, 2, 1.0);
                (tf("rewards.money", &[("n", n), ("cur", &t(&format!("cur.gen.{c}")))]), GOLD)
            }
            Reward::Repair(p) => {
                ui.icon(cv, a, "glyph/ремонт", ix, row.y + 15, 2, 1.0);
                let n = run.broken();
                let g = if n == 1 { t("golems.1") } else { t("golems.n") };
                if can {
                    (tf("rewards.repair", &[("n", &n), ("golems", &g), ("p", p)]), INK)
                } else {
                    (tf("rewards.repair.no", &[("p", p)]), MUTED)
                }
            }
            Reward::Brood(ts) => {
                ui.icon(cv, a, "swarm/clutch", ix - 4, row.y + 10, 2, 1.0);
                (tf("rewards.brood", &[("n", &ts.len())]), ACID2)
            }
            Reward::Find(_) => {
                ui.icon(cv, a, "glyph/выбор", ix, row.y + 17, 2, 1.0);
                (t("rewards.find"), BLUE)
            }
            Reward::Artifact(art) => {
                artifact_icon(ui, cv, a, *art, ix - 6, row.y + 10, 2);
                (tf("rewards.artifact", &[("name", &t(&format!("art.{}", art.key())))]), GOLD)
            }
            Reward::Growth(_) => {
                ui.icon(cv, a, if cls == Class::Foundry { "glyph/рост" } else { "swarm/selection" }, ix, row.y + 15, 2, 1.0);
                (t("rewards.growth"), GOLD)
            }
            // an artifact woke from what it did in the run's battles
            Reward::Awoke(art) => {
                artifact_icon(ui, cv, a, *art, ix - 6, row.y + 10, 2);
                (tf("rewards.awoke", &[("name", &t(&format!("art.{}", art.key())))]), GOLD)
            }
        };
        // an artifact whose other half is carried: taken, the pair is made — said under its name
        let pair = match r {
            Reward::Artifact(art) if run.artifacts.contains(&art.partner()) => {
                Some(tf("art.pair.ready", &[("pair", &t(&format!("pair.{}", Pair::of(*art).key())))]))
            }
            _ => None,
        };
        let ly = if pair.is_some() { row.y + 7 } else { row.y + 17 };
        a.fonts["text16"].draw(cv, &label, row.x + 52, ly, if can { col } else { MUTED }, Some(EDGE), Align::Left, 1.0);
        if let Some(pair) = pair {
            text(cv, a, &pair, row.x + 52, row.y + 27, BLUE, Align::Left);
        }
        if let Reward::Artifact(art) | Reward::Awoke(art) = r {
            if ui.hot(&format!("rwt{i}"), row).0 {
                ui.tooltip(artifact_tip(run, *art));
            }
        }
        if hit || ui.key(Key::Digit(left as u8)) {
            act = Some(match r {
                Reward::Find(_) | Reward::Growth(_) => Act::OpenFind(i),
                _ => Act::Take(i),
            });
        }
        y += 60;
    }
    if left == 0 && from == Spoils::Retreat && list.is_empty() {
        para(cv, a, &t("rewards.none.retreat"), panel.x + 30, panel.y + 80, panel.w - 60, MUTED);
    } else if left == 0 {
        text(cv, a, "·", panel.cx(), panel.y + 90, PALE, Align::Center);
    } else {
        ui.at(cv, At::BottomLeft);
        text(cv, a, &tf("rewards.left", &[("n", &left)]), 24, 492, MUTED, Align::Left);
    }
    ui.at(cv, At::BottomRight);
    if ui.action(cv, a, cls, "next", 652, 478, &t("rewards.next"), true) || ui.key(Key::Enter) {
        act = Some(Act::LeaveRewards);
    }
    ui.at(cv, At::Middle);
    // the find: three cards over the screen, or none
    if let Some(i) = pick {
        ui.blocked = outer;
        if let Some((Reward::Find(offers), _)) = list.get(i) {
            shade_between(cv, [6, 4, 8, 120]);
            heading(cv, a, &t("pick.title"), 480, 58, 24, cols(cls), Align::Center);
            text(cv, a, &t("pick.sub"), 480, 92, MUTED, Align::Center);
            if offers.iter().any(|o| o.find == Find::Units) {
                rmb_hint(ui, cv, a, "hint.rmb.body", 480, 108, Align::Center);
            }
            let n = offers.len() as i32;
            let (cw, gap) = (220, 34);
            let x0 = (960 - n * cw - (n - 1) * gap) / 2;
            for (j, o) in offers.iter().enumerate() {
                let r = Rect::new(x0 + j as i32 * (cw + gap), 126 + ui.rise_from(ui.opened, j), cw, 300);
                let (_, hit) = offer_card(ui, cv, a, run, &format!("pick{j}"), r, o, "new", true);
                if hit || ui.key(Key::Digit(j as u8 + 1)) {
                    act = Some(Act::Pick(i, Some(j)));
                }
                if o.find == Find::Units && ui.rclicked(r) {
                    act = Some(Act::Inspect(t("inspect.offer"), grouped(&o.units, false), 0));
                }
            }
            if ui.minor(cv, a, cls, "skip", 380, 452, &tf("pick.skip", &[("cur", &t(&format!("cur.gen.{c}")))]), true) {
                act = Some(Act::Pick(i, None));
            }
            // back to the spoils, the find still there to take (Esc does the same)
            ui.at(cv, At::BottomLeft);
            if ui.minor(cv, a, cls, "pickback", 14, 484, &t("back"), true) {
                act = Some(Act::CloseFind);
            }
            ui.at(cv, At::Middle);
        }
        // the leader's growth: two cards, one for good
        if let Some((Reward::Growth(keys), _)) = list.get(i) {
            shade_between(cv, [6, 4, 8, 120]);
            heading(cv, a, &t("growth.title"), 480, 58, 24, cols(cls), Align::Center);
            text(cv, a, &t("growth.sub"), 480, 92, MUTED, Align::Center);
            let n = keys.len() as i32;
            let (cw, gap) = (240, 48);
            let x0 = (960 - n * cw - (n - 1) * gap) / 2;
            for (j, key) in keys.iter().enumerate() {
                let r = Rect::new(x0 + j as i32 * (cw + gap), 140 + ui.rise_from(ui.opened, j), cw, 250);
                if growth_card(ui, cv, a, run, &format!("grow{j}"), r, key) || ui.key(Key::Digit(j as u8 + 1)) {
                    act = Some(Act::Pick(i, Some(j)));
                }
            }
            ui.at(cv, At::BottomLeft);
            if ui.minor(cv, a, cls, "pickback", 14, 484, &t("back"), true) {
                act = Some(Act::CloseFind);
            }
            ui.at(cv, At::Middle);
        }
    }
    ui.blocked = outer;
    act
}

/// The battle's summary beside the spoils: how long it went, how many of the enemy fell, who of ours killed most,
/// what it cost (each body lost, broken or dead — none, if so).
fn summary(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, s: &crate::game::Summary) {
    let r = Rect::new(14, 66, 236, 390);
    let k = ((ui.t - ui.entered) / 0.3).clamp(0.0, 1.0);
    if k <= 0.0 {
        return;
    }
    cv.fill(r.x, r.y, r.w, r.h, [10, 8, 12, (130.0 * k) as u8]);
    let font = &a.fonts["text16"];
    heading(cv, a, &t("sum.title"), r.cx(), r.y + 10, 16, cols(cls), Align::Center);
    let mut y = r.y + 40;
    for (g, l) in [("glyph/инициатива", tf("sum.rounds", &[("n", &s.rounds)])), ("glyph/убийство", tf("sum.kills", &[("n", &s.kills)]))] {
        ui.icon(cv, a, g, r.x + 10, y, 1, k);
        font.draw(cv, &l, r.x + 32, y, INK, Some(EDGE), Align::Left, k);
        y += 22;
    }
    if let Some((b, n)) = &s.best {
        y += 6;
        font.draw(cv, &t("sum.best"), r.x + 10, y, MUTED, Some(EDGE), Align::Left, k);
        y += 18;
        let mut pic = Image::clear(44, 40);
        small(&mut pic, a, b, 22, 38, false, false);
        cv.blit(&pic, r.x + 6, y, false, k);
        let name = font.wrap(&b.name, r.w - 64).into_iter().next().unwrap_or_default();
        font.draw(cv, &name, r.x + 54, y + 4, GOLD, Some(EDGE), Align::Left, k);
        font.draw(cv, &tf("sum.killed", &[("n", n)]), r.x + 54, y + 22, INK, Some(EDGE), Align::Left, k);
        y += 48;
    }
    y += 6;
    font.draw(cv, &t("sum.lost"), r.x + 10, y, MUTED, Some(EDGE), Align::Left, k);
    y += 20;
    if s.lost.is_empty() {
        font.draw(cv, &t("sum.none"), r.x + 10, y, ACID2, Some(EDGE), Align::Left, k);
    }
    for (i, (b, n, broken)) in s.lost.iter().enumerate() {
        if y + 36 > r.y + r.h {
            let more: usize = s.lost[i..].iter().map(|l| l.1).sum();
            font.draw(cv, &tf("army.more", &[("n", &more)]), r.x + 10, y, MUTED, Some(EDGE), Align::Left, k);
            break;
        }
        let mut pic = Image::clear(44, 34);
        small(&mut pic, a, b, 22, 32, false, true);
        cv.blit(&pic, r.x + 6, y, false, k);
        let name = font.wrap(&b.name, r.w - 64).into_iter().next().unwrap_or_default();
        font.draw(cv, &name, r.x + 54, y, INK, Some(EDGE), Align::Left, k);
        let what = if *broken { t("card.broken") } else { t("sum.dead") };
        let cnt = if *n > 1 { format!("{what} ×{n}") } else { what };
        font.draw(cv, &cnt, r.x + 54, y + 16, RED, Some(EDGE), Align::Left, k);
        y += 38;
    }
}

// ---------------------------------------------------------------- the trader

fn shop_screen(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, shop: &sim::run::Shop, sell: bool) -> Option<Act> {
    let cls = run.class;
    let c = ci(cls);
    top(ui, cv, a, run, &t("shop.title"), &t(&format!("shop.sub.{c}")));
    bottom(ui, cv, a, cls);
    // the stall: a lantern either side, warm light on the counter
    let lantern = if cls == Class::Foundry { "lantern_on" } else { "swarm/lantern_on" };
    let fl = 0.22 + 0.05 * (ui.t * 9.0).sin() + 0.03 * (ui.t * 17.0).sin();
    for x in [8, 912] {
        ui.put(cv, a, lantern, x, 50, 1.0);
        cv.glow((x + 20) as f32, 74.0, 70.0, [255, 170, 70], fl);
    }
    let mut act = None;
    heading(cv, a, &t("shop.recruits"), 60, 56, 16, cols(cls), Align::Left);
    rmb_hint(ui, cv, a, "hint.rmb.body", 900, 58, Align::Right);
    let (cw, gap) = (196, 18);
    for (i, (o, sold)) in shop.offers.iter().enumerate() {
        let r = Rect::new(60 + i as i32 * (cw + gap), 74 + ui.rise(i), cw, 226);
        let can = !sold && run.money >= o.price;
        let (_, hit) = offer_card(ui, cv, a, run, &format!("off{i}"), r, o, "normal", !sold);
        if o.find == Find::Units && ui.rclicked(r) {
            act = Some(Act::Inspect(t("inspect.offer"), grouped(&o.units, false), 0));
        }
        if *sold {
            sold_stamp(ui, cv, a, r);
        } else {
            price_tag(ui, cv, a, cls, r.cx(), r.y + r.h + 6, o.price, can);
        }
        if hit && can {
            act = Some(Act::BuyOffer(i));
        } else if hit {
            ui.sound("toggle");
        }
    }
    let y2 = 350;
    heading(cv, a, &t(if sell { "shop.sell" } else { "shop.artifacts" }), 60, y2 - 8, 16, cols(cls), Align::Left);
    // the stall turned: what the army carries, bought back (the swarm's mutations digested)
    let turn = if sell { t("shop.buy.tab") } else { t(&format!("shop.sell.tab.{c}")) };
    let tw = a.fonts["text16"].width(&turn) + 24;
    let tr = Rect::new(514 - tw, y2 - 12, tw, 22);
    let (tov, tk) = ui.hot("selltab", tr);
    cv.fill(tr.x, tr.y, tr.w, tr.h, [20, 16, 20, (170.0 + 60.0 * tk) as u8]);
    cv.fill(tr.x, tr.y + tr.h - 1, tr.w, 1, if cls == Class::Foundry { [200, 140, 70, 255] } else { [120, 200, 60, 255] });
    text(cv, a, &turn, tr.cx(), tr.y + 2, if tov { GOLD } else { INK }, Align::Center);
    if ui.clicked(tr) {
        ui.sound("toggle");
        act = Some(Act::SellMode);
    }
    if sell {
        // the army's artifacts, then (the swarm) its mutations: a cell each, the price under it
        let mut items: Vec<(String, i32, bool, Tip, Act)> = vec![];
        for (i, art) in run.artifacts.iter().enumerate() {
            let p = run.sell_price(*art);
            let mut tip = artifact_tip(run, *art);
            tip.push((tf("shop.sell.for", &[("n", &p), ("cur", &t(&format!("cur.gen.{c}")))]), GOLD));
            items.push((String::new(), p, true, tip, Act::Sell(i)));
        }
        if cls == Class::Swarm {
            for (i, (k, lv)) in run.mutations.iter().enumerate() {
                let p = sim::run::DIGEST * *lv as i32;
                let tip = vec![
                    (format!("{} {}", t(&format!("find.{k}")), t(&format!("lvl.{lv}"))), GOLD),
                    (tf("shop.digest.l", &[("n", &p), ("cur", &t(&format!("cur.gen.{c}")))]), INK),
                ];
                items.push((k.clone(), p, !shop.raised, tip, Act::Digest(i)));
            }
        }
        if items.is_empty() {
            text(cv, a, &t("shop.sell.none"), 60, y2 + 20, MUTED, Align::Left);
        }
        for (j, (mkey, p, on, tip, act_of)) in items.into_iter().enumerate() {
            let (col, row) = (j as i32 % 8, j as i32 / 8);
            let r = Rect::new(60 + col * 56, y2 + 6 + row * 64, 50, 46);
            let (over, _, hit) = ui.card(cv, a, cls, &format!("sell{j}"), r, if on { "normal" } else { "locked" }, on);
            if mkey.is_empty() {
                if let Some(art) = run.artifacts.get(j) {
                    artifact_icon(ui, cv, a, *art, r.x + 9, r.y + 7, 2);
                }
            } else {
                ui.icon(cv, a, &format!("swarm/{mkey}"), r.x + 9, r.y + 7, 2, if on { 1.0 } else { 0.4 });
            }
            a.fonts["text16"].draw(cv, &format!("+{p}"), r.cx(), r.y + r.h + 1, if on { GOLD } else { PALE }, Some(EDGE), Align::Center, 1.0);
            if over {
                ui.tooltip(tip);
            }
            if hit {
                act = Some(act_of);
            }
        }
    } else {
        for (i, (art, price, sold)) in shop.artifacts.iter().enumerate() {
            let r = Rect::new(60 + i as i32 * 232, y2 + 8, 222, 78);
            let can = !sold && run.money >= *price;
            let (over, _, hit) = ui.card(cv, a, cls, &format!("shopart{i}"), r, "rare", !sold);
            let sock = if cls == Class::Foundry { "foundry/artifact_socket_normal" } else { "swarm/artifact_cell_normal" };
            ui.put(cv, a, sock, r.x + 12, r.y + 10, 1.0);
            artifact_icon(ui, cv, a, *art, r.x + 10, r.y + 8, 2);
            text(cv, a, &t(&format!("art.{}", art.key())), r.x + 54, r.y + 8, GOLD, Align::Left);
            // its other half is carried: bought, the pair is made — said in place of the second line
            let pair = run.artifacts.contains(&art.partner());
            let mut yy = r.y + 28;
            for l in a.fonts["text16"].wrap(&art_line(*art), r.w - 66).into_iter().take(if pair { 1 } else { 2 }) {
                text(cv, a, &l, r.x + 54, yy, INK, Align::Left);
                yy += 18;
            }
            if pair {
                text(cv, a, &tf("art.pair.ready", &[("pair", &t(&format!("pair.{}", Pair::of(*art).key())))]), r.x + 54, yy, BLUE, Align::Left);
            }
            if *sold {
                sold_stamp(ui, cv, a, r);
            } else {
                price_tag(ui, cv, a, cls, r.x + 30, r.y + r.h + 4, *price, can);
            }
            if over {
                ui.tooltip(artifact_tip(run, *art));
            }
            if hit && can {
                act = Some(Act::BuyArtifact(i));
            }
        }
    }
    // the services: a row each — the repair (the swarm's clutch), the goods drawn anew, the Foundry's whetting
    heading(cv, a, &t("shop.service"), 540, y2 - 8, 16, cols(cls), Align::Left);
    let row = |k: i32| Rect::new(540, y2 + 6 + k * 42, 360, 36);
    let service_row = |ui: &mut Ui, cv: &mut Image, id: &str, r: Rect, icon: &str, label: &str, note: Option<&str>, price: i32, on: bool, used: bool| -> bool {
        let can = on && !used && run.money >= price;
        let (_, _, hit) = ui.card(cv, a, cls, id, r, if on && !used { "trophy" } else { "locked" }, on && !used);
        ui.icon(cv, a, icon, r.x + 10, r.y + 8, 2, if on { 1.0 } else { 0.4 });
        text(cv, a, label, r.x + 40, r.y + 9, if on && !used { INK } else { MUTED }, Align::Left);
        if let Some(n) = note {
            text(cv, a, n, r.x + r.w - 12, r.y + 9, MUTED, Align::Right);
        } else if used {
            text(cv, a, &t("shop.done"), r.x + r.w - 12, r.y + 9, MUTED, Align::Right);
        } else {
            price_tag(ui, cv, a, cls, r.x + r.w - 44, r.y + 5, price, can);
        }
        hit && can
    };
    let needed = cls == Class::Swarm || run.broken() > 0;
    let icon = if cls == Class::Foundry { "glyph/ремонт" } else { "swarm/clutch" };
    let none = t("shop.service.none");
    if service_row(ui, cv, "svc", row(0), icon, &t(&format!("shop.service.{c}")), (!needed).then_some(none.as_str()), shop.service, needed, shop.service_used) {
        act = Some(Act::BuyService);
    }
    if service_row(ui, cv, "reroll", row(1), "glyph/выбор", &t("shop.reroll"), None, run.reroll_price(shop), true, false) {
        act = Some(Act::Reroll);
    }
    if cls == Class::Foundry {
        let can = (0..run.army.len()).any(|i| run.whets(i));
        let nothing = t("shop.whet.none");
        if service_row(ui, cv, "whet", row(2), "glyph/рост", &t("shop.whet"), (!can).then_some(nothing.as_str()), run.price(sim::run::WHET), can, shop.raised) {
            act = Some(Act::Whet);
        }
    } else {
        if !sell {
            text(cv, a, &t("shop.digest.hint"), 548, row(2).y + 9, MUTED, Align::Left);
        }
    }
    ui.at(cv, At::BottomRight);
    if ui.minor(cv, a, cls, "leave", 790, 482, &t("shop.leave"), true) || ui.key(Key::Enter) {
        act = Some(Act::LeaveStop);
    }
    ui.at(cv, At::BottomLeft);
    army_strip(cv, a, run, 30, 522, 700 + ui.cw - crate::render::W);
    act
}

// ---------------------------------------------------------------- an event

/// What an option's effects come to, in words (the line under it; what came of a chance): «+12 металла · голем
/// сломан». Nothing — «ничего».
pub fn fx_line(cls: Class, fx: &[Effect]) -> String {
    let c = ci(cls);
    let cur = t(&format!("cur.gen.{c}"));
    let parts: Vec<String> = fx
        .iter()
        .filter_map(|e| {
            Some(match e {
                Effect::Money(n) if *n >= 0 => tf("fx.gain", &[("n", n), ("cur", &cur)]),
                Effect::Money(n) => tf("fx.pay", &[("n", &-n), ("cur", &cur)]),
                Effect::Artifact => t("fx.artifact"),
                Effect::Relic(a) => t(&format!("art.{}", a.key())),
                Effect::Cursed => t("fx.cursed"),
                Effect::Curse => t("fx.curse"),
                Effect::Cure => t("fx.cure"),
                Effect::Awaken => t("fx.awaken"),
                Effect::Hurt(n) => t(&format!("fx.hurt.{c}.{n}")),
                Effect::Give => t(&format!("fx.give.{c}")),
                Effect::Raise => t(&format!("fx.raise.{c}")),
                Effect::Find => t(&format!("fx.find.{c}")),
                Effect::Grow => t("fx.grow"),
                Effect::Recruit => t(&format!("fx.recruit.{c}")),
                Effect::Ally(k) => tf("fx.ally", &[("name", &sim::data::unit(k).name)]),
                Effect::Lead(n) => tf(&format!("fx.lead.{c}"), &[("n", &if cls == Class::Swarm { 5 * n } else { *n })]),
                Effect::Feast(n) => tf(&format!("fx.feast.{c}"), &[("n", n)]),
                Effect::Repair => t(&format!("fx.repair.{c}")),
                Effect::Feed => t("fx.feed"),
                Effect::Fight => t("fx.fight"),
                Effect::Lost => t(&format!("fx.lost.{c}")),
                Effect::Flag(_) => return None,
                Effect::Chance(p, good, bad) => tf("fx.chance", &[("p", p), ("a", &fx_line(cls, good)), ("b", &fx_line(cls, bad))]),
            })
        })
        .collect();
    if parts.is_empty() {
        t("fx.none")
    } else {
        parts.join(" · ")
    }
}

/// Whether an option is mostly good for the army (its line gold), mostly a cost (red), or nothing (grey).
fn fx_tone(run: &Run, fx: &[Effect]) -> Option<bool> {
    if fx.iter().all(|e| matches!(e, Effect::Flag(_))) {
        return None;
    }
    Some(run.worth(fx) >= 0.0)
}

/// One of the army in an event's scene: a golem / a body of the swarm.
fn ours(cls: Class, i: usize) -> &'static str {
    match cls {
        Class::Foundry => ["Страж_5_idle", "Механик_3_idle", "Мудрец_4_idle"][i % 3],
        Class::Swarm => ["Особь.m_guard_1_idle", "Муравей (рабочая)_0_idle", "Особь.horn_1_idle"][i % 3],
    }
}

/// The land of the act under its sky: the Order's dusk over fields, the graveyard's cold, the thicket's dark wood.
fn outdoors(sc: &mut Image, land: usize, floor: i32, t: f32) {
    let (w, h) = (sc.w, sc.h);
    let (sky, far, ground) = match land {
        0 => ([[64, 44, 52], [96, 60, 56], [150, 92, 64]], [52, 40, 44], [46, 40, 30]),
        1 => ([[26, 30, 40], [36, 42, 54], [54, 60, 72]], [30, 34, 40], [32, 34, 34]),
        _ => ([[18, 26, 22], [26, 38, 30], [40, 54, 40]], [20, 30, 24], [28, 32, 22]),
    };
    // the sky in three bands, dithered at the seams (no smooth gradient)
    let band = floor / 3;
    for y in 0..floor {
        let b = (y / band).min(2) as usize;
        let edge = y % band < 3 && b > 0 && (y + (y / 2)) % 2 == 0;
        for x in 0..w {
            let c = if edge && x % 2 == 0 { sky[b - 1] } else { sky[b] };
            sc.blend_px(x, y, [c[0], c[1], c[2], 255], 1.0);
        }
    }
    // the far land: a ridge of hills / stones / tree tops
    for x in 0..w {
        let hgt = match land {
            0 => 10 + ((x as f32 * 0.05).sin() * 6.0) as i32,
            1 => 6 + ((x as f32 * 0.09).sin() * 3.0) as i32 + if x % 37 < 4 { 8 } else { 0 },
            _ => 26 + ((x as f32 * 0.21).sin() * 8.0 + (x as f32 * 0.07).cos() * 6.0) as i32,
        };
        sc.fill(x, floor - hgt, 1, hgt, [far[0], far[1], far[2], 255]);
    }
    if land == 2 {
        for tx in [8, 46, 132, 170] {
            sc.fill(tx, 0, 7, floor, [16, 20, 16, 255]);
        }
    }
    sc.fill(0, floor, w, h - floor, [ground[0], ground[1], ground[2], 255]);
    sc.fill(0, floor, w, 1, [ground[0] + 16, ground[1] + 14, ground[2] + 10, 255]);
    // the Order's sun going down / the graveyard's moon
    match land {
        0 => sc.glow(w as f32 * 0.8, (floor - 14) as f32, 40.0, [255, 170, 90], 0.35),
        1 => {
            sc.glow(w as f32 * 0.78, 26.0, 18.0, [200, 220, 255], 0.4);
            sc.fill((w as f32 * 0.78) as i32 - 3, 23, 6, 6, [220, 226, 236, 255]);
        }
        _ => {
            for i in 0..8u32 {
                let ph = ((t * 0.1) + i as f32 * 0.13).fract();
                let k = (ph * std::f32::consts::PI).sin();
                sc.blend_px(((i * 41) % w as u32) as i32, floor - 20 - ((i * 17) % 50) as i32, [220, 240, 120, 255], 0.8 * k);
            }
        }
    }
}

/// A standing stone (a grave's, a shrine's, a wall), rounded at the top.
fn stone(sc: &mut Image, cx: i32, floor: i32, w: i32, h: i32, c: [u8; 3]) {
    for y in 0..h {
        let top = h - y;
        let round = if top < w / 2 { w / 2 - (((w / 2) * (w / 2) - (w / 2 - top) * (w / 2 - top)) as f32).sqrt() as i32 } else { 0 };
        let shade = if y % 5 == 0 { 8 } else { 0 };
        sc.fill(cx - w / 2 + round, floor - y, w - 2 * round, 1, [c[0] - shade, c[1] - shade, c[2] - shade, 255]);
    }
    sc.fill(cx - w / 2 + 1, floor - h + 2, 2, h - 4, [c[0] + 14, c[1] + 14, c[2] + 14, 255]);
}

/// Ground fog drifting.
fn fog(sc: &mut Image, floor: i32, t: f32) {
    let w = sc.w;
    for i in 0..60u32 {
        let x = (((i * 53) as f32 + t * 6.0) % w as f32) as i32;
        let y = floor - 4 + ((i * 7) % 10) as i32;
        sc.fill(x, y, 6, 1, [170, 180, 200, 40]);
    }
}

/// A thin ring of light.
fn ring(sc: &mut Image, cx: i32, cy: i32, r: f32, c: [u8; 3], k: f32) {
    let n = (r * 6.0) as i32;
    for i in 0..n {
        let an = i as f32 / n as f32 * std::f32::consts::TAU;
        sc.blend_px(cx + (an.cos() * r) as i32, cy + (an.sin() * r * 0.5) as i32, [c[0], c[1], c[2], 255], k);
    }
}

/// The event's picture: a scene of the game's own bodies and props, drawn at 1× and shown twice as large (as the
/// battle's camera would show them up close), on the class's own wall or out in the land of the act.
pub(crate) fn event_scene(ui: &mut Ui, cv: &mut Image, a: &Assets, key: &str, cls: Class, r: Rect) {
    let t = ui.t;
    let wall = if cls == Class::Foundry { "forge" } else { "hive" };
    let mut sc = Image::new(r.w / 2, r.h / 2);
    let (w, h) = (sc.w, sc.h);
    let floor = h - 34;
    // out on the road (the world's factions and their chains) — the sky and the land of the act; at home — the wall
    let land = match key {
        "knight" | "chapel" | "convoy" | "knight_debt" | "knight_brood" => Some(0),
        "open_grave" | "wailer" | "barrow" => Some(1),
        "bear" | "ravens" | "den" | "bear_return" => Some(2),
        _ => None,
    };
    match land {
        Some(l) => outdoors(&mut sc, l, floor, t),
        None => {
            if let Some(bg) = a.bg.get(wall) {
                sc.blit_region(bg, 120, 160, w, h, 0, 0, false, 1.0);
            }
            sc.dim(0, 0, w, h, 0.75);
            sc.fill(0, floor, w, h - floor, [24, 19, 22, 255]);
            sc.fill(0, floor, w, 1, [44, 36, 40, 255]);
        }
    }
    let put = |sc: &mut Image, name: &str, x: i32, y: i32| {
        if let Some(p) = a.ui.get(name) {
            sc.blit(&p.img, x, y, false, 1.0);
        }
    };
    let body = |sc: &mut Image, name: &str, gx: i32, gy: i32, flip: bool| {
        if let Some(s) = a.sprites.get(name) {
            let ox = if flip { s.img.w - 1 - s.ox } else { s.ox };
            sc.shadow(gx as f32, gy as f32, (s.img.w as f32 * 0.6).min(40.0), 4.0);
            sc.blit(&s.img, gx - ox, gy - s.oy, flip, 1.0);
        }
    };
    match key {
        "forge" => {
            sc.glow(48.0, floor as f32 - 6.0, 70.0, [255, 110, 40], 0.45 + 0.08 * (t * 8.0).sin());
            put(&mut sc, "anvil", 16, floor - 30);
            let g = ((t * 5.0) as usize) % 8;
            put(&mut sc, &format!("gear_16_{g}"), w - 70, 14);
            put(&mut sc, &format!("gear_10_{}", 7 - g), w - 42, 38);
            put(&mut sc, "lantern_on", 98, 0);
            sc.glow(114.0, 24.0, 30.0, [255, 170, 70], 0.3);
            ui::motes(&mut sc, t, Rect::new(10, 20, 80, floor - 20), 14, Class::Foundry, 1.0);
            body(&mut sc, "Орудие_4_broken", w - 50, floor + 6, true);
        }
        "rockfall" => {
            for (i, (dx, rr)) in [(18, 22), (52, 30), (90, 26), (128, 34), (164, 20)].iter().enumerate() {
                for yy in -rr / 2..rr / 2 {
                    let hw = ((rr * rr / 4 - yy * yy) as f32).sqrt() as i32;
                    let sh = 52 + (i as i32 * 9) % 20 - yy / 2;
                    sc.fill(dx - hw, floor - rr / 2 + yy + 4, 2 * hw, 1, [sh as u8, (sh - 4) as u8, (sh + 3) as u8, 255]);
                }
            }
            body(&mut sc, "Мудрец_4_idle", 50, floor + 6, false);
            for i in 0..24u32 {
                let ph = ((t * 0.3) + i as f32 * 0.137).fract();
                sc.blend_px(8 + ((i * 53) % (w as u32 - 16)) as i32, floor - (ph * 90.0) as i32, [160, 150, 140, 255], 0.6 * (1.0 - ph));
            }
        }
        "nest" => {
            sc.glow(w as f32 / 2.0, floor as f32, 80.0, [120, 200, 60], 0.3);
            for yy in 0..22 {
                let hw = (46.0 * (1.0 - (yy as f32 / 22.0).powi(2)).sqrt()) as i32;
                sc.fill(w / 2 - hw, floor - yy, 2 * hw, 1, [44, 32, 26, 255]);
            }
            sc.fill(w / 2 - 5, floor - 12, 10, 8, [8, 6, 6, 255]);
            for (i, (dx, dy)) in [(-64, 4), (-34, 10), (40, 6), (66, 12), (-12, 16), (16, 14)].iter().enumerate() {
                let pose = if (t * 3.0 + i as f32) as i32 % 3 == 0 { "attack" } else { "idle" };
                body(&mut sc, &format!("Муравей (рабочая)_{}_{pose}", i % 4), w / 2 + dx, floor + dy - 2, *dx > 0);
            }
        }
        "carcass" => {
            body(&mut sc, "Страж_5_broken", w / 2, floor + 8, false);
            sc.glow(w as f32 / 2.0, (floor - 26) as f32, 34.0, [255, 140, 60], 0.18 + 0.06 * (t * 2.0).sin());
            for (i, dx) in [-70, -46, 52, 76].iter().enumerate() {
                let pose = if (t * 4.0 + i as f32) as i32 % 2 == 0 { "attack" } else { "idle" };
                body(&mut sc, &format!("Муравей (рабочая)_{}_{pose}", i % 4), w / 2 + dx, floor + 12, *dx > 0);
            }
        }
        "shadow" => {
            sc.glow(w as f32 / 2.0, (h / 2) as f32, 90.0, [110, 70, 180], 0.35);
            if let Some(s) = a.sprites.get("Чума_idle") {
                sc.blit_shade(&s.img, w / 2 - s.ox, floor + 8 - s.oy, false, 0.07, 1.0);
                let k = 0.6 + 0.4 * (t * 2.0).sin();
                sc.glow((w / 2 + 14) as f32, (floor - 22) as f32, 5.0, [220, 160, 255], 0.9 * k);
            }
            put(&mut sc, "lantern_off", 14, 4);
            for i in 0..36u32 {
                let ph = ((t * 0.15) + i as f32 * 0.071).fract();
                sc.blend_px(((i * 97) % w as u32) as i32, h - (ph * h as f32) as i32, [130, 110, 160, 255], 0.4 * (1.0 - ph));
            }
        }
        "shrine" => {
            // a stone with a hollow in it, a light in the hollow; one of ours before it
            stone(&mut sc, w / 2 + 20, floor, 22, 44, [70, 66, 74]);
            sc.fill(w / 2 + 14, floor - 30, 12, 10, [16, 12, 20, 255]);
            let k = 0.7 + 0.3 * (t * 3.0).sin();
            sc.glow((w / 2 + 20) as f32, (floor - 25) as f32, 26.0, [200, 150, 255], 0.5 * k);
            sc.fill(w / 2 + 19, floor - 27, 2, 4, [255, 230, 255, 255]);
            body(&mut sc, ours(cls, 0), w / 2 - 34, floor + 6, false);
        }
        "gambler" => {
            // a barrel for a table, three bones on it, a man of the road across it
            sc.fill(w / 2 - 14, floor - 22, 28, 22, [92, 62, 38, 255]);
            sc.fill(w / 2 - 14, floor - 16, 28, 2, [60, 52, 50, 255]);
            sc.fill(w / 2 - 14, floor - 7, 28, 2, [60, 52, 50, 255]);
            sc.fill(w / 2 - 15, floor - 23, 30, 2, [120, 84, 52, 255]);
            for (i, dx) in [-8, -1, 6].iter().enumerate() {
                let up = ((t * 2.0 + i as f32).sin() > 0.6) as i32 * 2;
                sc.fill(w / 2 + dx, floor - 28 - up, 4, 4, [226, 218, 200, 255]);
                sc.blend_px(w / 2 + dx + 1, floor - 27 - up, [20, 10, 10, 255], 1.0);
            }
            sc.glow((w / 2) as f32, (floor - 30) as f32, 30.0, [255, 190, 100], 0.25);
            body(&mut sc, "Арбалетчик_2_idle", w / 2 + 40, floor + 6, true);
            body(&mut sc, ours(cls, 1), w / 2 - 44, floor + 6, false);
        }
        "cursed_chest" => {
            let (cx, cy) = (w / 2, floor);
            sc.glow(cx as f32, (cy - 12) as f32, 60.0, [150, 80, 220], 0.35 + 0.1 * (t * 2.0).sin());
            sc.fill(cx - 22, cy - 22, 44, 22, [74, 46, 30, 255]);
            sc.fill(cx - 23, cy - 30, 46, 9, [96, 60, 38, 255]);
            for dx in [-16, 13] {
                sc.fill(cx + dx, cy - 30, 3, 30, [150, 118, 60, 255]);
            }
            sc.fill(cx - 3, cy - 24, 6, 6, [190, 150, 70, 255]);
            // the lid ajar, the light through the gap
            sc.fill(cx - 21, cy - 22, 42, 1, [220, 180, 255, 255]);
            for i in 0..18u32 {
                let ph = ((t * 0.4) + i as f32 * 0.13).fract();
                sc.blend_px(cx - 20 + ((i * 29) % 40) as i32, cy - 24 - (ph * 70.0) as i32, [200, 160, 255, 255], 0.7 * (1.0 - ph));
            }
        }
        "crossroads" => {
            // a post at the meeting of two roads, its boards pointing both ways
            sc.fill(w / 2 - 1, floor - 56, 3, 56, [96, 70, 44, 255]);
            sc.fill(w / 2 - 22, floor - 50, 24, 7, [120, 90, 56, 255]);
            sc.fill(w / 2 + 1, floor - 40, 24, 7, [110, 82, 50, 255]);
            sc.fill(0, floor + 10, w, 6, [40, 32, 30, 255]);
            sc.fill(w / 2 - 6, floor, 12, h - floor, [40, 32, 30, 255]);
            body(&mut sc, ours(cls, 2), w / 2 - 50, floor + 8, false);
        }
        "knight" => {
            // a knight of the Order fallen by the road, his shield beside him
            body(&mut sc, "Щитоносец_1_dead", w / 2 + 10, floor + 8, false);
            sc.glow((w / 2 + 10) as f32, (floor - 6) as f32, 30.0, [255, 200, 140], 0.15);
            body(&mut sc, ours(cls, 0), w / 2 - 44, floor + 6, false);
        }
        "chapel" => {
            // a chapel by the road: walls, an arch, warm light inside, the chaplain at its door
            let (x0, ww) = (w / 2 - 10, 70);
            stone(&mut sc, x0 + ww / 2, floor, ww, 60, [84, 78, 72]);
            sc.fill(x0 + ww / 2 - 2, floor - 84, 4, 22, [150, 128, 80, 255]);
            sc.fill(x0 + ww / 2 - 7, floor - 78, 14, 3, [150, 128, 80, 255]);
            sc.fill(x0 + ww / 2 - 9, floor - 30, 18, 30, [40, 24, 14, 255]);
            sc.glow((x0 + ww / 2) as f32, (floor - 14) as f32, 30.0, [255, 190, 100], 0.4 + 0.05 * (t * 6.0).sin());
            body(&mut sc, "Капеллан_0_idle", x0 - 16, floor + 6, false);
        }
        "convoy" => {
            // a cart of the Order on the road, its guard walking beside
            let cx = w / 2 + 6;
            sc.fill(cx - 30, floor - 26, 60, 16, [104, 74, 44, 255]);
            sc.fill(cx - 32, floor - 40, 64, 14, [170, 150, 110, 255]);
            for dx in [-20, 20] {
                for yy in -6..=6 {
                    let hw = ((36 - yy * yy) as f32).sqrt() as i32;
                    sc.fill(cx + dx - hw, floor - 6 + yy, 2 * hw, 1, [92, 66, 40, 255]);
                }
                sc.fill(cx + dx - 1, floor - 7, 3, 3, [40, 30, 22, 255]);
            }
            body(&mut sc, "Пикинёр_0_idle", cx - 52, floor + 6, false);
            body(&mut sc, "Арбалетчик_0_idle", cx + 52, floor + 6, true);
        }
        "open_grave" => {
            // a grave dug open, the earth heaped, what lay in it beside
            for yy in 0..14 {
                let hw = (36.0 * (1.0 - (yy as f32 / 14.0).powi(2)).sqrt()) as i32;
                sc.fill(w / 2 + 24 - hw, floor - yy, 2 * hw, 1, [52, 40, 32, 255]);
            }
            sc.fill(w / 2 - 40, floor + 2, 40, 10, [10, 8, 10, 255]);
            stone(&mut sc, w / 2 - 20, floor, 14, 30, [96, 98, 104]);
            body(&mut sc, "Скелет_0_dead", w / 2 + 30, floor + 10, false);
            fog(&mut sc, floor, t);
        }
        "wailer" => {
            // the weeping one among the stones, cold light, the tears falling
            stone(&mut sc, 30, floor, 14, 26, [86, 90, 98]);
            stone(&mut sc, w - 30, floor, 16, 32, [80, 84, 92]);
            sc.glow((w / 2) as f32, (floor - 30) as f32, 50.0, [130, 170, 255], 0.3 + 0.06 * (t * 2.0).sin());
            body(&mut sc, "Плакальщица_0_idle", w / 2, floor + 6, false);
            for i in 0..10u32 {
                let ph = ((t * 0.7) + i as f32 * 0.1).fract();
                sc.blend_px(w / 2 - 8 + ((i * 7) % 16) as i32, floor - 40 + (ph * 40.0) as i32, [180, 210, 255, 255], 0.8 * (1.0 - ph));
            }
            fog(&mut sc, floor, t);
        }
        "barrow" => {
            // a barrow and its black door; its keeper stands out of it
            for yy in 0..40 {
                let hw = (70.0 * (1.0 - (yy as f32 / 40.0).powi(2)).sqrt()) as i32;
                sc.fill(w / 2 - hw, floor - yy, 2 * hw, 1, [44 + (yy % 3) as u8, 50, 40, 255]);
            }
            sc.fill(w / 2 - 10, floor - 18, 20, 18, [6, 6, 8, 255]);
            sc.fill(w / 2 - 12, floor - 20, 24, 2, [90, 90, 96, 255]);
            body(&mut sc, "Курганник_0_idle", w / 2 + 34, floor + 8, true);
            fog(&mut sc, floor, t);
        }
        "bear" => {
            // a bear caught by the paw, the trap's jaws shut on it
            body(&mut sc, "Медведь_0_idle", w / 2 + 6, floor + 6, true);
            sc.fill(w / 2 - 20, floor + 2, 22, 3, [120, 120, 126, 255]);
            for dx in (-20..2).step_by(4) {
                sc.fill(w / 2 + dx, floor - 1, 2, 3, [170, 170, 176, 255]);
            }
            sc.fill(w / 2 - 30, floor + 3, 10, 1, [90, 90, 96, 255]);
        }
        "ravens" => {
            body(&mut sc, "Волк_3_dead", w / 2, floor + 8, false);
            for (i, (dx, dy)) in [(-30, 4), (8, 0), (34, 6)].iter().enumerate() {
                let pose = if (t * 2.5 + i as f32 * 1.3) as i32 % 3 == 0 { "attack" } else { "idle" };
                body(&mut sc, &format!("Вороньё_{}_{pose}", i % 4), w / 2 + dx, floor + dy, *dx > 0);
            }
        }
        "den" => {
            // a hole under the roots; eyes in it
            for yy in 0..36 {
                let hw = (44.0 * (1.0 - (yy as f32 / 36.0).powi(2)).sqrt()) as i32;
                sc.fill(w / 2 - hw, floor - yy, 2 * hw, 1, [34, 30, 24, 255]);
            }
            for yy in 0..22 {
                let hw = (24.0 * (1.0 - (yy as f32 / 22.0).powi(2)).sqrt()) as i32;
                sc.fill(w / 2 - hw, floor - yy, 2 * hw, 1, [6, 6, 6, 255]);
            }
            let blink = (t * 0.7).fract() < 0.93;
            if blink {
                for (ex, ey) in [(-10, -10), (-5, -10), (6, -14), (11, -14)] {
                    sc.fill(w / 2 + ex, floor + ey, 2, 1, [255, 200, 80, 255]);
                }
            }
            body(&mut sc, ours(cls, 1), w / 2 + 60, floor + 6, true);
        }
        "knight_debt" | "knight_brood" => {
            // the knight once helped: up on his feet, his shield on his arm
            body(&mut sc, "Щитоносец_2_idle", w / 2 + 24, floor + 6, true);
            sc.glow((w / 2 + 24) as f32, (floor - 30) as f32, 36.0, [255, 220, 160], 0.2);
            if key == "knight_brood" {
                for (i, dx) in [-60, -44, -30].iter().enumerate() {
                    body(&mut sc, "Личинка_idle", w / 2 + dx, floor + 4 + (i as i32 % 2) * 3, false);
                }
            }
            body(&mut sc, ours(cls, 0), w / 2 - 34, floor + 6, false);
        }
        "bear_return" => {
            body(&mut sc, "Медведь_1_idle", w / 2 + 20, floor + 6, true);
            body(&mut sc, ours(cls, 2), w / 2 - 44, floor + 6, false);
        }
        "smelter" => {
            // a furnace as tall as the wall, its mouth white
            sc.fill(w / 2 - 26, floor - 70, 52, 70, [60, 46, 40, 255]);
            sc.fill(w / 2 - 14, floor - 30, 28, 20, [255, 200, 120, 255]);
            sc.glow((w / 2) as f32, (floor - 20) as f32, 70.0, [255, 110, 40], 0.5 + 0.1 * (t * 7.0).sin());
            ui::motes(&mut sc, t, Rect::new(w / 2 - 30, 0, 60, floor - 40), 12, Class::Foundry, 1.0);
            body(&mut sc, "Горн_4_idle", w / 2 + 54, floor + 6, true);
        }
        "blueprint" | "notes" => {
            put(&mut sc, "foundry/blueprint", 12, 14);
            sc.glow(50.0, 40.0, 40.0, [140, 190, 255], 0.2);
            let who = if key == "notes" { "Изобретатель_3_idle" } else { "Механик_3_idle" };
            body(&mut sc, who, w - 50, floor + 6, true);
        }
        "molt" => {
            // the old skin left on the floor, the new one beside it, wet
            body(&mut sc, "Особь.m_guard_0_dead", w / 2 - 20, floor + 6, false);
            body(&mut sc, "Особь.m_guard_2_idle", w / 2 + 24, floor + 6, true);
            sc.glow((w / 2 + 24) as f32, (floor - 10) as f32, 26.0, [170, 240, 90], 0.25 + 0.05 * (t * 3.0).sin());
        }
        "spores" => {
            for (dx, hh) in [(-40, 10), (-20, 16), (14, 12), (40, 18)] {
                sc.fill(w / 2 + dx - 1, floor - hh, 3, hh, [180, 170, 150, 255]);
                sc.fill(w / 2 + dx - 7, floor - hh - 5, 15, 6, [130, 150, 70, 255]);
            }
            for i in 0..40u32 {
                let ph = ((t * 0.25) + i as f32 * 0.047).fract();
                let x = 10 + ((i * 37) % (w as u32 - 20)) as i32 + ((ph * 9.0).sin() * 3.0) as i32;
                sc.blend_px(x, floor - 6 - (ph * 120.0) as i32, [200, 240, 120, 255], 0.8 * (1.0 - ph));
            }
            body(&mut sc, "Особь.m_spores_1_idle", w / 2 + 60, floor + 6, true);
        }
        "heart" => {
            // the wreck of an old colossus: plates and a limb half in the ground, the heart still beating among them
            for (dx, ww, hh, c) in [(-62, 26, 18, 70u8), (-34, 40, 34, 78), (8, 34, 24, 66), (40, 22, 40, 74), (66, 30, 14, 62)] {
                sc.fill(w / 2 + dx, floor - hh, ww, hh, [c, c + 2, c + 8, 255]);
                sc.fill(w / 2 + dx, floor - hh, ww, 2, [c + 30, c + 32, c + 38, 255]);
                sc.fill(w / 2 + dx + 3, floor - hh + 5, 2, 2, [40, 40, 46, 255]);
                sc.fill(w / 2 + dx + ww - 5, floor - hh + 5, 2, 2, [40, 40, 46, 255]);
            }
            let k = 0.5 + 0.5 * (t * 4.0).sin().max(0.0);
            let (hx, hy) = (w / 2 - 6, floor - 40);
            sc.glow(hx as f32, hy as f32, 30.0, [255, 80, 50], 0.4 + 0.4 * k);
            sc.fill(hx - 6, hy - 5, 12, 10, [170, 40, 30, 255]);
            sc.fill(hx - 4, hy - 3, 8, 6, [255, 120 + (60.0 * k) as u8, 80, 255]);
        }
        "cage" => {
            // a beast behind bars, the Maniac's hand on the lock
            body(&mut sc, "Волк_2_idle", w / 2 + 20, floor + 4, true);
            for dx in (-6..52).step_by(8) {
                sc.fill(w / 2 + dx, floor - 46, 2, 46, [110, 104, 100, 255]);
            }
            sc.fill(w / 2 - 6, floor - 48, 60, 3, [130, 120, 110, 255]);
            body(&mut sc, "Маньяк_4_idle", w / 2 - 40, floor + 6, false);
        }
        "quarry" => {
            for (i, (dx, rr)) in [(18, 26), (60, 34), (150, 30)].iter().enumerate() {
                stone(&mut sc, *dx, floor, *rr, rr + 6, [88 + i as u8 * 6, 80, 72]);
            }
            body(&mut sc, "Каменщик_2_idle", w / 2 + 40, floor + 6, true);
            body(&mut sc, "Зодчий_4_idle", w / 2 - 30, floor + 6, false);
        }
        "flight" => {
            body(&mut sc, "Матка_idle", w / 2 + 40, floor + 6, false);
            for i in 0..6u32 {
                let ph = ((t * 0.2) + i as f32 * 0.17).fract();
                let x = (w as f32 * (0.2 + 0.6 * ph)) as i32 + (i as i32 * 9) % 20;
                let y = 30 + ((i * 13) % 40) as i32 - (ph * 20.0) as i32;
                body(&mut sc, "Особь.wings_1_idle", x, y, false);
            }
        }
        "echo" => {
            body(&mut sc, "Разум улья_idle", w / 2, floor + 6, false);
            for i in 0..3 {
                let ph = ((t * 0.5) + i as f32 / 3.0).fract();
                ring(&mut sc, w / 2, floor - 26, 10.0 + ph * 70.0, [200, 150, 255], 0.6 * (1.0 - ph));
            }
        }
        "giant" => {
            body(&mut sc, "Медведь_3_dead", w / 2 + 30, floor + 8, false);
            body(&mut sc, "Пожиратель_0_idle", w / 2 - 34, floor + 6, false);
        }
        "well" => {
            // a well: a ring of stones, black water deep in it
            for yy in 0..18 {
                sc.fill(w / 2 - 26, floor - yy, 52, 1, [70 + (yy % 4) as u8 * 4, 68, 66, 255]);
            }
            sc.fill(w / 2 - 20, floor - 20, 40, 4, [6, 10, 12, 255]);
            sc.glow((w / 2) as f32, (floor - 18) as f32, 24.0, [120, 200, 160], 0.2 + 0.06 * (t * 1.5).sin());
            body(&mut sc, "Чума_idle", w / 2 + 50, floor + 6, true);
        }
        _ => {
            // the deserter: one of the other side's, sitting it out by the road
            sc.glow(w as f32 / 2.0, floor as f32, 60.0, [200, 160, 110], 0.2);
            let name = match cls {
                Class::Foundry => "Механик_3_idle",
                Class::Swarm => "Особь.wings_1_idle",
            };
            body(&mut sc, name, w / 2, floor + 6, true);
        }
    }
    let big = sc.scaled(2);
    cv.blit(&big, r.x, r.y, false, 1.0);
    cv.fill(r.x, r.y, r.w, 2, [0, 0, 0, 255]);
    cv.fill(r.x, r.y + r.h - 2, r.w, 2, [0, 0, 0, 255]);
}

fn event(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, id: usize, done: &Option<crate::game::EventDone>) -> Option<Act> {
    let cls = run.class;
    let c = ci(cls);
    let Some(ev) = run.event(id) else {
        return on_sill(ui, cv, At::BottomRight, |ui, cv| ui.action(cv, a, cls, "next", 652, 478, &t("event.next"), true)).then_some(Act::LeaveStop);
    };
    let key = ev.key.as_str();
    top(ui, cv, a, run, &t("event.title"), &t(&format!("event.{key}.title")));
    bottom(ui, cv, a, cls);
    let mut act = None;
    let left = Rect::new(20, 62, 398, 396);
    plate(ui, cv, a, cls, left);
    event_scene(ui, cv, a, key, cls, left.inset(18));
    let x = 446;
    heading(cv, a, &t(&format!("event.{key}.title")), x, 70, 24, cols(cls), Align::Left);
    let mut y = para(cv, a, &t_of(&format!("event.{key}.body"), c), x, 112, 490, INK) + 14;
    match done {
        None => {
            for (o, fx) in ev.options.iter().enumerate() {
                let can = run.event_can(id, o);
                let line = if can { fx_line(cls, fx) } else { t("event.cant") };
                let lines = a.fonts["text16"].wrap(&line, 436);
                let h = 40 + 18 * lines.len() as i32;
                let r = Rect::new(x, y + ui.rise(o + 1), 494, h);
                let (_, _, hit) = ui.card(cv, a, cls, &format!("opt{o}"), r, if can { "normal" } else { "locked" }, can);
                a.fonts["title16"].draw(cv, &format!("{}", o + 1), r.x + 18, r.y + 12, if can { GOLD } else { PALE }, Some(EDGE), Align::Left, 1.0);
                text(cv, a, &t_of(&format!("event.{key}.{o}"), c), r.x + 46, r.y + 10, if can { INK } else { MUTED }, Align::Left);
                let fc = match (can, fx_tone(run, fx)) {
                    (false, _) => PALE,
                    (true, None) => MUTED,
                    (true, Some(true)) => GOLD,
                    (true, Some(false)) => RED,
                };
                for (k, l) in lines.iter().enumerate() {
                    text(cv, a, l, r.x + 46, r.y + 30 + 18 * k as i32, fc, Align::Left);
                }
                if can && (hit || ui.key(Key::Digit(o as u8 + 1))) {
                    act = Some(Act::EventChoose(o));
                }
                y += h + 8;
            }
        }
        Some(d) => {
            for (line, good) in &d.said {
                for l in a.fonts["text16"].wrap(line, 490) {
                    text(cv, a, &l, x, y + 6, if *good { GOLD } else { RED }, Align::Left);
                    y += 20;
                }
            }
            let next = if d.fight.is_some() { t("event.fight") } else { t("event.next") };
            ui.at(cv, At::BottomRight);
            if ui.action(cv, a, cls, "next", 652, 478, &next, true) || ui.key(Key::Enter) {
                act = Some(Act::LeaveEvent);
            }
        }
    }
    act
}

/// What came of an event's option, in lines: luck, the artifacts, the curses, what waits on the spoils' screen or
/// ahead; nothing to say — «so it was done».
pub fn event_said(run: &Run, id: usize, option: usize, out: &sim::run::EventOut) -> Vec<(String, bool)> {
    let cls = run.class;
    let mut said = vec![];
    if let Some(lucky) = out.lucky {
        let branch = run.event(id).and_then(|e| e.options.get(option)).and_then(|fx| {
            fx.iter().find_map(|e| match e {
                Effect::Chance(_, good, bad) => Some(if lucky { good.clone() } else { bad.clone() }),
                _ => None,
            })
        });
        let words = branch.map(|b| fx_line(cls, &b)).unwrap_or_default();
        said.push((tf(if lucky { "event.lucky" } else { "event.unlucky" }, &[("fx", &words)]), lucky));
    }
    for art in &out.got {
        said.push((tf("event.got", &[("name", &t(&format!("art.{}", art.key())))]), true));
    }
    for art in &out.woke {
        said.push((tf("rewards.awoke", &[("name", &t(&format!("art.{}", art.key())))]), true));
    }
    for b in &out.cursed {
        said.push((tf("event.cursed", &[("name", &t(&format!("burden.{}", b.key())))]), false));
    }
    if let Some(b) = out.cured {
        said.push((tf("event.cured", &[("name", &t(&format!("burden.{}", b.key())))]), true));
    }
    if !out.rewards.is_empty() {
        said.push((t("event.spoils"), true));
    }
    if out.fight.is_some() {
        said.push((t("event.ambush"), false));
    }
    if said.is_empty() {
        said.push((t("event.done"), true));
    }
    said
}

// ---------------------------------------------------------------- the camp

fn camp(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, stage: CampStage, said: &str, hive: &[Offer]) -> Option<Act> {
    let cls = run.class;
    let c = ci(cls);
    // the fire low in the middle
    let fl = 0.32 + 0.07 * (ui.t * 7.0).sin() + 0.04 * (ui.t * 13.0).sin();
    let g = if cls == Class::Foundry { [255, 120, 40] } else { [130, 210, 60] };
    cv.glow(480.0, 470.0, 340.0, g, fl * 0.5);
    ui::motes(cv, ui.t, Rect::new(330, 200, 300, 270), 30, cls, 1.0);
    top(ui, cv, a, run, &t(&format!("camp.title.{c}")), &t(&format!("camp.sub.{c}")));
    bottom(ui, cv, a, cls);
    let mut act = None;
    match stage {
        CampStage::Choose => {
            let opts = [
                (t(&format!("camp.rest.{c}")), tf(&format!("camp.rest.{c}.l"), &[("n", &(4 + run.fight as usize / 3))]), if cls == Class::Foundry { "glyph/ремонт" } else { "swarm/clutch" }),
                (t(&format!("camp.up.{c}")), t(&format!("camp.up.{c}.l")), if cls == Class::Foundry { "glyph/рост" } else { "swarm/selection" }),
            ];
            for (i, (title, line, icon)) in opts.iter().enumerate() {
                let r = Rect::new(150 + i as i32 * 360, 96 + ui.rise(i), 300, 300);
                // the Foundry rests only with something broken; the swarm mutates only with something left to take
                let on = !(i == 0 && cls == Class::Foundry && run.broken() == 0) && !(i == 1 && cls == Class::Swarm && run.mutations_open().is_empty());
                let (_, k, hit) = ui.card(cv, a, cls, &format!("camp{i}"), r, if i == 0 { "hi" } else { "rare" }, on);
                let r = r.shift(0, -(k * 4.0).round() as i32);
                cv.glow(r.cx() as f32, (r.y + 100) as f32, 70.0, g, 0.15 + 0.2 * k);
                // the card's picture: the camp's own scene (camp_scenes.py), or its icon in an older asset folder
                let scene = format!("camp_{}_{c}", if i == 0 { "rest" } else { "up" });
                if let Some(p) = a.ui.get(&scene) {
                    cv.blit(&p.img, r.cx() - p.img.w / 2, r.y + 22, false, if on { 1.0 } else { 0.4 });
                } else {
                    let ik = if icon.starts_with("glyph") { 6 } else { 4 };
                    ui.icon(cv, a, icon, r.cx() - 32, r.y + 64, ik, if on { 1.0 } else { 0.4 });
                }
                heading(cv, a, title, r.cx(), r.y + 168, 24, if on { cols(cls) } else { (MUTED, PALE) }, Align::Center);
                let mut y = r.y + 210;
                let line = if on { line.clone() } else { t("shop.service.none") };
                for l in a.fonts["text16"].wrap(&line, r.w - 40) {
                    text(cv, a, &l, r.cx(), y, if on { INK } else { MUTED }, Align::Center);
                    y += 20;
                }
                if (hit || ui.key(Key::Digit(i as u8 + 1))) && on {
                    act = Some(if i == 0 { Act::CampRest } else { Act::CampUp });
                }
            }
            // the Foundry's workshop: the choice above still there after it
            if cls == Class::Foundry {
                let any = run.army.iter().any(|m| !m.mods.is_empty());
                if on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "workshop", 14, 484, &t("ws.open"), any)) {
                    act = Some(Act::Workshop);
                }
            }
        }
        CampStage::Workshop { held } => {
            if let Some(x) = workshop(ui, cv, a, run, held) {
                act = Some(x);
            }
        }
        // the Hive: three mutations of the leader's pool, one taken
        CampStage::Pick if cls == Class::Swarm => {
            heading(cv, a, &t("camp.pick.s"), 480, 60, 16, cols(cls), Align::Center);
            if on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "campback", 14, 484, &t("back"), true)) {
                act = Some(Act::CampBack);
            }
            for (i, o) in hive.iter().enumerate() {
                let r = Rect::new(480 + ((i as f32 - (hive.len() as f32 - 1.0) / 2.0) * 232.0) as i32 - 110, 90 + ui.rise(i), 220, 340);
                let (_, hit) = offer_card(ui, cv, a, run, &format!("hive{i}"), r, o, "normal", true);
                if hit || ui.key(Key::Digit(i as u8 + 1)) {
                    act = Some(Act::CampPick(i));
                }
            }
        }
        CampStage::Pick => {
            heading(cv, a, &t("camp.pick"), 480, 60, 16, cols(cls), Align::Center);
            // the Foundry tempers one golem; the swarm breeds one kind (all of its name)
            let mut items: Vec<(usize, Template, usize)> = vec![];
            for (i, m) in run.army.iter().enumerate() {
                if cls == Class::Swarm {
                    if let Some(it) = items.iter_mut().find(|(_, t, _)| t.name == m.t.name) {
                        it.2 += 1;
                        continue;
                    }
                }
                items.push((i, m.t.clone(), 1));
            }
            if on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "campback", 14, 484, &t("back"), true)) {
                act = Some(Act::CampBack);
            }
            let (cw, ch, gap) = (140, 186, 12);
            let per = 6;
            for (j, (m, tt, n)) in items.iter().enumerate().take(12) {
                let (col, row) = (j % per, j / per);
                let r = Rect::new(36 + col as i32 * (cw + gap), 84 + row as i32 * (ch + gap), cw, ch);
                let broken = run.army[*m].broken;
                let _ = tt;
                let (_, hit) = unit_card(ui, cv, a, cls, &format!("cp{j}"), r, &run.body(&run.army[*m]), *n, if broken { "broken" } else { "normal" }, true);
                marks(ui, cv, a, run, r, &run.army[*m]);
                if hit {
                    act = Some(Act::CampPick(*m));
                }
            }
        }
        CampStage::Done => {
            heading(cv, a, said, 480, 220, 24, cols(cls), Align::Center);
            if on_sill(ui, cv, At::BottomRight, |ui, cv| ui.action(cv, a, cls, "next", 652, 478, &t("camp.next"), true)) || ui.key(Key::Enter) {
                act = Some(Act::LeaveStop);
            }
            if cls == Class::Foundry && on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "workshop", 14, 484, &t("ws.open"), run.army.iter().any(|m| !m.mods.is_empty()))) {
                act = Some(Act::Workshop);
            }
        }
    }
    ui.at(cv, At::BottomLeft);
    army_strip(cv, a, run, 200, 522, 600 + ui.cw - crate::render::W);
    act
}

/// The workshop at the Foundry's camp: every golem with its cells; a module picked up goes into a free cell where it
/// fits (free) or melts into another module of the same frame (+1 level for its metal).
pub(crate) fn workshop(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, held: Option<(usize, usize)>) -> Option<Act> {
    let cls = run.class;
    let mut act = None;
    heading(cv, a, &t("ws.title"), 480, 58, 24, cols(cls), Align::Center);
    text(cv, a, &t("ws.sub"), 480, 90, MUTED, Align::Center);
    if on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "campback", 14, 484, &t("back"), true)) {
        act = Some(Act::CampBack);
    }
    let golems: Vec<usize> = (0..run.army.len()).filter(|&i| run.army[i].t.golem || !run.army[i].mods.is_empty()).collect();
    // ten golems fit, lower rows for more than eight; the rest are counted
    let compact = golems.len() > 8;
    let (tw, th, gap) = if compact { (300, 58, 6) } else { (300, 72, 8) };
    let (name_y, cell_y) = if compact { (4, 20) } else { (8, 30) };
    if golems.len() > 10 {
        text(cv, a, &tf("army.more", &[("n", &(golems.len() - 10))]), 36, 442, MUTED, Align::Left);
    }
    let held_key = held.and_then(|(m, j)| run.army.get(m).and_then(|x| if j == CORE { Some(run.core_of(x).to_string()) } else { x.mods.get(j).cloned() }));
    let mut tip = None;
    for (n, &mi) in golems.iter().enumerate().take(10) {
        let m = &run.army[mi];
        let (col, row) = ((n % 2) as i32, (n / 2) as i32);
        let r = Rect::new(36 + col * (tw + 12), 116 + row * (th + gap) + ui.rise_from(ui.opened, n), tw, th);
        plate(ui, cv, a, cls, r);
        let mut pic = Image::clear(56, th - 8);
        small(&mut pic, a, &m.t, 28, th - 14, false, m.broken);
        cv.blit(&pic, r.x + 6, r.y + 4, false, 1.0);
        a.fonts["text16"].draw(cv, &m.t.name, r.x + 70, r.y + name_y, if m.broken { MUTED } else { [255, 214, 150] }, Some(EDGE), Align::Left, 1.0);
        for j in 0..run.cells(m) {
            let s = Rect::new(r.x + 70 + j as i32 * 42, r.y + cell_y, 36, 36);
            let filled = j < m.mods.len();
            let (over, _) = ui.hot(&format!("ws{mi}_{j}"), s);
            // what a click there would do with the module held: a place for it, a module to melt it into
            let fits = held_key.as_ref().is_some_and(|k| !filled && held.map(|h| h.0) != Some(mi) && run.fits(mi, k));
            let melts = held.is_some_and(|(hm, hj)| filled && run.can_melt(hm, hj, mi, j));
            let is_held = held == Some((mi, j));
            let pulse = 0.5 + 0.5 * (ui.t * 6.0).sin();
            let rim: [u8; 4] = if is_held {
                [255, 214, 120, 255]
            } else if fits {
                [120, 200, 120, (150.0 + 100.0 * pulse) as u8]
            } else if melts {
                [255, 130, 50, (150.0 + 100.0 * pulse) as u8]
            } else if over {
                [230, 220, 200, 255]
            } else {
                [110, 92, 66, 255]
            };
            cv.fill(s.x - 1, s.y - 1, s.w + 2, s.h + 2, rim);
            cv.fill(s.x, s.y, s.w, s.h, [14, 11, 12, 255]);
            if filled {
                let key = &m.mods[j];
                ui.icon(cv, a, &format!("module/{key}"), s.x + 2, s.y + 2, 2, if is_held { 0.35 } else { 1.0 });
                // its level: pips along the cell's foot
                for p in 0..sim::run::MAX_LEVEL {
                    let c: [u8; 4] = if p < m.level(j) { [255, 200, 90, 255] } else { [60, 50, 40, 255] };
                    cv.fill(s.x + 3 + p as i32 * 6, s.y + s.h - 6, 4, 4, c);
                }
                if over {
                    let lv = t(&format!("lvl.{}", m.level(j)));
                    tip = Some(vec![(t(&format!("find.{key}")), GOLD), (tf("ws.level", &[("n", &lv)]), INK), (t(&format!("find.{key}.l")), BLUE)]);
                }
            }
            if ui.clicked(s) {
                act = Some(Act::Socket(mi, j));
            }
        }
        // its core: at the tile's right end; a core held from another golem swaps with it
        if m.t.golem {
            let s = Rect::new(r.x + tw - 42, r.y + cell_y, 36, 36);
            let (over, _) = ui.hot(&format!("ws{mi}_core"), s);
            let is_held = held == Some((mi, CORE));
            let swaps = held.is_some_and(|(hm, hj)| hj == CORE && hm != mi && run.army[hm].core != m.core);
            let pulse = 0.5 + 0.5 * (ui.t * 6.0).sin();
            let rim: [u8; 4] = if is_held {
                [255, 214, 120, 255]
            } else if swaps {
                [120, 170, 230, (150.0 + 100.0 * pulse) as u8]
            } else if over {
                [230, 220, 200, 255]
            } else {
                CORE_RIM
            };
            cv.fill(s.x - 1, s.y - 1, s.w + 2, s.h + 2, rim);
            cv.fill(s.x, s.y, s.w, s.h, [10, 12, 18, 255]);
            let key = run.core_of(m);
            ui.icon(cv, a, &format!("module/{key}"), s.x + 2, s.y + 2, 2, if is_held { 0.35 } else { 1.0 });
            if over {
                tip = Some(vec![(t(&format!("find.{key}")), GOLD), (t(&format!("find.{key}.l")), BLUE)]);
            }
            if ui.clicked(s) {
                act = Some(Act::Socket(mi, CORE));
            }
        }
    }
    // the crucible: what is held and what can be done with it
    let side = Rect::new(660, 116, 270, 300);
    plate(ui, cv, a, cls, side);
    heading(cv, a, &t("ws.crucible"), side.cx(), side.y + 22, 16, cols(cls), Align::Center);
    let glow = 0.18 + 0.06 * (ui.t * 3.0).sin() + if held.is_some() { 0.12 } else { 0.0 };
    cv.glow(side.cx() as f32, (side.y + 92) as f32, 60.0, [255, 130, 50], glow);
    let font = &a.fonts["text16"];
    let mut y = side.y + 56;
    let lines: Vec<(String, [u8; 3])> = match (&held_key, held) {
        (Some(k), Some((_, CORE))) => {
            ui.icon(cv, a, &format!("module/{k}"), side.cx() - 32, y, 4, 1.0);
            y += 76;
            vec![(t(&format!("find.{k}")), GOLD), (t("ws.core"), [150, 190, 230])]
        }
        (Some(k), Some((hm, hj))) => {
            ui.icon(cv, a, &format!("module/{k}"), side.cx() - 32, y, 4, 1.0);
            y += 76;
            let lv = t(&format!("lvl.{}", run.army[hm].level(hj)));
            vec![
                (format!("{} · {}", t(&format!("find.{k}")), lv), GOLD),
                (t("ws.move"), [150, 210, 150]),
                (tf("ws.melt", &[("n", &sim::run::MELT)]), [255, 160, 90]),
            ]
        }
        _ => vec![(t("ws.take"), INK), (t("ws.move"), MUTED), (tf("ws.melt", &[("n", &sim::run::MELT)]), MUTED)],
    };
    for (l, c) in lines {
        for w in font.wrap(&l, side.w - 28) {
            if y + 16 > side.y + side.h - 8 {
                break;
            }
            font.draw(cv, &w, side.cx(), y, c, Some(EDGE), Align::Center, 1.0);
            y += 18;
        }
        y += 6;
    }
    // the module held follows the mouse
    if let Some(k) = &held_key {
        ui.icon(cv, a, &format!("module/{k}"), ui.mx - 16, ui.my - 16, 2, 0.85);
    }
    if let Some(lines) = tip {
        ui.tooltip(lines);
    }
    act
}

// ---------------------------------------------------------------- the end of the run

fn end(ui: &mut Ui, cv: &mut Image, a: &Assets, run: &Run, victory: bool, ending: Option<&crate::game::Ending>) -> Option<Act> {
    let cls = run.class;
    if !victory {
        cv.fill(0, 0, 960, 540, [20, 30, 50, 70]);
    }
    ui::motes(cv, ui.t, Rect::new(0, 100, 960, 400), if victory { 50 } else { 12 }, cls, if victory { 1.0 } else { 0.4 });
    let plate_name = match (cls, victory) {
        (Class::Foundry, true) => "foundry/end_plate_win",
        (Class::Foundry, false) => "foundry/end_plate_lose",
        (Class::Swarm, true) => "swarm/end_plate_win",
        (Class::Swarm, false) => "swarm/end_plate_lose",
    };
    if let Some(p) = a.ui.get(plate_name) {
        cv.blit(&p.img, 480 - p.img.w / 2, 70, false, 1.0);
        let title = if victory { t("end.win") } else { t("end.lose") };
        let c = if victory { (ACID, [70, 150, 50]) } else { ([190, 192, 200], [70, 72, 84]) };
        let c = if victory && cls == Class::Foundry { (GOLD, [140, 90, 40]) } else { c };
        heading(cv, a, &title, 480, 70 + p.img.h / 2 - 14, 24, c, Align::Center);
    }
    let panel = Rect::new(250, 184, 460, 230);
    plate(ui, cv, a, cls, panel);
    let c = ci(cls);
    let rows = [
        (t("end.won"), run.stats.won.to_string()),
        (t("end.kills"), run.stats.kills.to_string()),
        (format!("{} ({})", t("end.earned"), t(&format!("cur.{c}"))), run.stats.earned.to_string()),
        (t("end.lost"), run.stats.lost.to_string()),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = panel.y + 26 + i as i32 * 26;
        text(cv, a, k, panel.x + 30, y, MUTED, Align::Left);
        a.fonts["title16"].draw(cv, v, panel.x + panel.w - 30, y, GOLD, Some(EDGE), Align::Right, 1.0);
    }
    text(cv, a, &t("end.artifacts"), panel.x + 30, panel.y + 140, MUTED, Align::Left);
    for (i, art) in run.artifacts.iter().enumerate() {
        artifact_icon(ui, cv, a, *art, panel.x + 150 + i as i32 * 36, panel.y + 132, 2);
    }
    army_strip(cv, a, run, panel.x + 30, panel.y + 214, panel.w - 60);
    // what the run brought between runs: its experience, what that opened, the level of Heat a win opened
    let mut opened = false;
    if let Some(e) = ending {
        let line = tf("end.xp", &[("n", &e.xp)]);
        a.fonts["title16"].draw(cv, &line, 480, panel.y + panel.h + 8, GOLD, Some(EDGE), Align::Center, 1.0);
        let mut said: Vec<String> = e.opened.iter().map(|k| unlock_name(k)).collect();
        if let Some(h) = e.heat_up {
            said.push(tf("heat.name", &[("n", &roman(h))]));
        }
        if !said.is_empty() {
            opened = true;
            let all = tf("end.opened", &[("what", &said.join(", "))]);
            let line = if a.fonts["text16"].width(&all) <= 700 { all } else { tf("end.opened.n", &[("n", &said.len())]) };
            text(cv, a, &line, 480, panel.y + panel.h + 30, ACID2, Align::Center);
        }
    }
    bottom(ui, cv, a, cls);
    let mut act = None;
    if on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "menu", 20, 482, &t("end.menu"), true)) {
        act = Some(Act::ToMenu);
    }
    if opened && on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "unlocks", 360, 482, &t("end.unlocks"), true)) {
        act = Some(Act::Unlocks);
    }
    if on_sill(ui, cv, At::BottomRight, |ui, cv| ui.action(cv, a, cls, "again", 652, 478, &t("end.again"), true)) || ui.key(Key::Enter) {
        act = Some(Act::NewRun);
    }
    act
}

// ---------------------------------------------------------------- the overlays

fn pause(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, run: Option<&Run>, line: Option<String>, battle: bool) -> Option<Act> {
    let r = Rect::new(330, 44, 300, 458);
    plate(ui, cv, a, cls, r);
    heading(cv, a, &t("pause.title"), 480, r.y + 18, 24, cols(cls), Align::Center);
    cv.fill(r.x + 16, r.y + 50, r.w - 32, 1, [180, 140, 70, 255]);
    if let Some(line) = line {
        text(cv, a, &line, 480, r.y + 62, INK, Align::Center);
    } else if let Some(run) = run {
        let c = ci(cls);
        let line = tf("pause.line", &[("n", &run.next_fight().min(FIGHTS)), ("all", &FIGHTS), ("cur", &t(&format!("cur.{c}"))), ("m", &run.money)]);
        text(cv, a, &line, 480, r.y + 62, INK, Align::Center);
    }
    let mut act = None;
    let x = r.x + 26;
    match cls {
        Class::Foundry => {
            if ui.lever(cv, a, "resume", x - 6, r.y + 96, (200, 44), &t("pause.resume"), true) {
                act = Some(Act::Resume);
            }
        }
        Class::Swarm => {
            if ui.chitin(cv, a, "resume", Rect::new(x, r.y + 92, r.w - 52, 50), &t("pause.resume"), "acid", true, true) {
                act = Some(Act::Resume);
            }
        }
    }
    let items: [(&str, &str, Act); 6] = [
        ("pause.help", "steel", Act::Help),
        ("pause.settings", "steel", Act::Settings),
        ("pause.army", "steel", Act::Army),
        ("pause.surrender", "rust", Act::Ask(Ask::Surrender)),
        ("pause.menu", "steel", Act::Ask(Ask::ToMenu)),
        ("pause.quit", "dull", Act::Ask(Ask::Quit)),
    ];
    let mut y = r.y + 160;
    for (k, kind, a2) in items {
        let on = run.is_some() || !matches!(a2, Act::Ask(Ask::Surrender) | Act::Army);
        let hit = match cls {
            Class::Foundry => ui.tag(cv, a, k, x + 10, y, &t(k), if kind == "dull" { "steel" } else { kind }, on),
            Class::Swarm => ui.chitin(cv, a, k, Rect::new(x + 10, y + 2, r.w - 72, 36), &t(k), if kind == "rust" { "blood" } else { "chitin" }, on, false),
        };
        if hit {
            act = Some(a2);
        }
        y += 40;
    }
    let _ = battle;
    text(cv, a, &t("pause.esc"), 480, r.y + r.h - 28, PALE, Align::Center);
    act
}

/// «Right click — look closer»: the mouse's right button glyph and the words, `align`ed at (x, y).
fn rmb_hint(ui: &mut Ui, cv: &mut Image, a: &Assets, key: &str, x: i32, y: i32, align: Align) {
    let s = t(key);
    let w = a.fonts["text16"].width(&s) + 22;
    let x0 = match align {
        Align::Left => x,
        Align::Center => x - w / 2,
        Align::Right => x - w,
    };
    ui.icon(cv, a, "glyph/пкм", x0, y, 1, 0.9);
    text(cv, a, &s, x0 + 22, y, PALE, Align::Left);
}

/// An icon's name, for Alt: a module's or a mutation's, an artifact's, a glyph's.
pub fn icon_label(key: &str) -> Option<String> {
    if let Some(k) = key.strip_prefix("art:") {
        return Some(t(&format!("art.{k}")));
    }
    if let Some(k) = key.strip_prefix("module/").or_else(|| key.strip_prefix("swarm/")) {
        let w = t(&format!("find.{k}"));
        if !w.starts_with("find.") {
            return Some(w);
        }
    }
    let k = match key {
        "glyph/здоровье" => "sheet.hp",
        "glyph/броня" => "sheet.armor",
        "glyph/дальность" => "sheet.range",
        "glyph/скорость" => "sheet.speed",
        "glyph/инициатива" => "sheet.init",
        "glyph/дух" => "sheet.morale",
        "glyph/размер" => "sheet.size",
        "glyph/урон" => "sheet.hit",
        "glyph/металл" => "cur.0",
        "glyph/биомасса" => "cur.1",
        "glyph/гибель" => "alt.danger",
        "glyph/ремонт" => "alt.repair",
        "glyph/рост" => "alt.growth",
        "glyph/выбор" => "alt.find",
        "glyph/убийство" => "alt.kills",
        "glyph/пкм" => "alt.rmb",
        "glyph/dmg:кол" => "dmg.pierce",
        "glyph/dmg:руб" => "dmg.slash",
        "glyph/dmg:дроб" => "dmg.blunt",
        "glyph/dmg:огонь" => "dmg.fire",
        "glyph/dmg:молния" => "dmg.shock",
        "glyph/dmg:холод" => "dmg.cold",
        "glyph/dmg:яд" => "dmg.poison",
        "glyph/dmg:кисл" => "dmg.acid",
        "swarm/clutch" => "alt.brood",
        "swarm/selection" => "alt.selection",
        // what a leader's growth gives (growth_icon)
        "glyph/клетка" => "alt.cell",
        "glyph/оглушение" => "alt.quake",
        "glyph/литой" => "alt.cast",
        "glyph/модуль" => "alt.module",
        "glyph/призыв" => "alt.summon",
        "glyph/стена" => "alt.wall",
        "glyph/яйцо" => "alt.egg",
        "glyph/личинка" => "alt.larva",
        "glyph/цель" => "alt.target",
        "glyph/пси" => "alt.psi",
        "glyph/тяжхитин" => "alt.hide",
        "glyph/яд" => "dmg.poison",
        "glyph/заражение" => "alt.infect",
        "glyph/огонь" => "alt.heat",
        "glyph/прикован" => "alt.locked",
        _ => return None,
    };
    Some(t(k))
}

/// The help's pages: the keys, the battle, the defense, the icons.
pub const HELP_TABS: [&str; 4] = ["help.keys", "help.battle", "help.defense", "help.icons"];

/// The help: its pages as tabs along the top, the page under them (F1 or Esc closes it).
fn help(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, tab: usize) -> Option<Act> {
    let r = Rect::new(60, 30, 840, 480);
    plate(ui, cv, a, cls, r);
    heading(cv, a, &t("help.title"), 480, r.y + 12, 24, cols(cls), Align::Center);
    let mut act = None;
    let tab = tab.min(HELP_TABS.len() - 1);
    let tw = 180;
    let x0 = r.cx() - (HELP_TABS.len() as i32 * (tw + 8) - 8) / 2;
    for (k, key) in HELP_TABS.iter().enumerate() {
        let row = Rect::new(x0 + k as i32 * (tw + 8), r.y + 52, tw, 30);
        let (over, _) = ui.hot(&format!("htab{k}"), row);
        cell(ui, cv, a, cls, row, if k == tab || over { "hover" } else { "normal" });
        text(cv, a, &t(&format!("{key}.tab")), row.cx(), row.y + 6, if k == tab { GOLD } else { INK }, Align::Center);
        if ui.clicked(row) {
            act = Some(Act::HelpTab(k));
        }
    }
    let body = Rect::new(r.x + 30, r.y + 100, r.w - 60, r.h - 160);
    let font = &a.fonts["text16"];
    if HELP_TABS[tab] == "help.icons" {
        // every glyph the game shows, with its name
        let glyphs = [
            "glyph/здоровье", "glyph/броня", "glyph/урон", "glyph/дальность", "glyph/скорость", "glyph/инициатива", "glyph/дух",
            "glyph/размер", "glyph/dmg:кол", "glyph/dmg:руб", "glyph/dmg:дроб", "glyph/dmg:огонь", "glyph/dmg:молния", "glyph/dmg:яд",
            "glyph/dmg:кисл", "glyph/металл", "glyph/биомасса", "glyph/гибель", "glyph/ремонт", "glyph/выбор", "glyph/убийство",
        ];
        for (k, g) in glyphs.iter().enumerate() {
            let (col, row) = ((k % 3) as i32, (k / 3) as i32);
            let (x, y) = (body.x + col * 260, body.y + row * 30);
            ui.icon(cv, a, g, x, y, 2, 1.0);
            font.draw(cv, &icon_label(g).unwrap_or_default(), x + 42, y + 8, INK, Some(EDGE), Align::Left, 1.0);
        }
        text(cv, a, &t("help.icons.l"), body.x, body.y + 7 * 30 + 6, MUTED, Align::Left);
    } else {
        let mut y = body.y;
        for para in t(HELP_TABS[tab]).split('\n') {
            for l in font.wrap(para, body.w) {
                if y + 18 > body.y + body.h {
                    break;
                }
                // a line «Key — what» shows its key in gold
                match l.split_once(" — ") {
                    Some((k, v)) if HELP_TABS[tab] == "help.keys" => {
                        font.draw(cv, k, body.x, y, GOLD, Some(EDGE), Align::Left, 1.0);
                        font.draw(cv, v, body.x + 260, y, INK, Some(EDGE), Align::Left, 1.0);
                    }
                    _ => font.draw(cv, &l, body.x, y, INK, Some(EDGE), Align::Left, 1.0),
                }
                y += 20;
            }
            y += 6;
        }
    }
    if ui.minor(cv, a, cls, "helpclose", r.x + r.w - 190, r.y + r.h - 46, &t("army.close"), true) {
        act = Some(Act::CloseOverlay);
    }
    text(cv, a, &t("help.f1"), r.x + 30, r.y + r.h - 38, PALE, Align::Left);
    act
}

/// A first-time hint about the screen: what it is and what to do on it, «Понятно» (Enter, Esc) and it is gone for good.
/// A first-time hint: its plate out of the way of what it tells of, that part of the screen framed (at its edge of
/// the window), in the class's own words where it has them.
fn hint(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, h: u8, live: Option<&crate::defense::Live>) -> Option<Act> {
    let c = ci(cls);
    let font = &a.fonts["text16"];
    let lines = font.wrap(&t_of(&format!("hint.{h}"), c), 420);
    let (top, aim) = hint_spot(h, cls, live);
    if let Some((at, f)) = aim {
        ui.at(cv, at);
        let k = (ui.t * 4.0).sin() * 0.5 + 0.5;
        let glow = [255, (190.0 + 50.0 * k) as u8, (90.0 + 80.0 * k) as u8];
        frame_px(cv, f, glow);
        frame_px(cv, Rect::new(f.x - 2, f.y - 2, f.w + 4, f.h + 4), glow);
        ui.at(cv, At::Middle);
    }
    let r = Rect::new(250, top + ui.rise_from(ui.opened, 0), 460, 42 + 19 * lines.len() as i32 + 52);
    plate(ui, cv, a, cls, r);
    heading(cv, a, &t_of(&format!("hint.{h}.title"), c), r.cx(), r.y + 12, 16, cols(cls), Align::Center);
    let mut y = r.y + 42;
    for l in lines {
        font.draw(cv, &l, r.x + 20, y, INK, Some(EDGE), Align::Left, 1.0);
        y += 19;
    }
    let done = ui.minor(cv, a, cls, "hintok", r.cx() - 80, r.y + r.h - 44, &t("hint.ok"), true) || ui.key(Key::Enter);
    done.then_some(Act::HintDone(h))
}

/// Where a hint's plate stands (its top) and what of the screen it points at: the defense's lessons over the field,
/// clear of the bar, the buttons and the trials they tell of; the rest over the lower half.
fn hint_spot(h: u8, cls: Class, live: Option<&crate::defense::Live>) -> (i32, Option<(At, Rect)>) {
    use crate::defense::BAR;
    use crate::game::hint as k;
    let y0 = crate::render::H - BAR;
    // the bottom bar's cards, 60 apart from 10; the Foundry's casting after them
    let cards = live.map_or(0, |l| l.d.buildable().len() as i32);
    match h {
        k::BUILD => (140, Some((At::BottomLeft, Rect::new(4, y0 + 4, 12 + 60 * cards, BAR - 8)))),
        k::ARMY if cls == Class::Foundry => (140, Some((At::BottomLeft, Rect::new(14 + 60 * cards, y0 + 2, 230, BAR - 4)))),
        k::CHARGE => (140, Some((At::BottomRight, Rect::new(780, y0 + 4, 174, 68)))),
        k::TRADER => (140, Some((At::BottomRight, Rect::new(780, y0 + 68, 174, 36)))),
        k::TRIALS => (140, Some((At::TopLeft, Rect::new(4, 45, 264, 58)))),
        k::DEFENSE | k::BROKEN | k::UPGRADE | k::RUIN | k::ARMY => (140, None),
        _ => (330, None),
    }
}

/// «Are you sure?»: what will happen, yes or no (Enter — yes, Esc — no).
fn confirm(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, q: Ask) -> Option<Act> {
    let r = Rect::new(270, 170, 420, 200);
    plate(ui, cv, a, cls, r);
    heading(cv, a, &t("ask.title"), 480, r.y + 18, 24, cols(cls), Align::Center);
    let key = match q {
        Ask::Surrender => "ask.surrender",
        Ask::ToMenu => "ask.menu",
        Ask::Quit => "ask.quit",
    };
    let mut y = r.y + 64;
    for l in a.fonts["text16"].wrap(&t(key), r.w - 48) {
        text(cv, a, &l, r.cx(), y, INK, Align::Center);
        y += 20;
    }
    let mut act = None;
    let (yes, no) = match cls {
        Class::Foundry => (
            ui.tag(cv, a, "askyes", r.x + 40, r.y + r.h - 54, &t("ask.yes"), "rust", true),
            ui.tag(cv, a, "askno", r.x + r.w - 170, r.y + r.h - 54, &t("ask.no"), "steel", true),
        ),
        Class::Swarm => (
            ui.chitin(cv, a, "askyes", Rect::new(r.x + 30, r.y + r.h - 56, 160, 38), &t("ask.yes"), "blood", true, false),
            ui.chitin(cv, a, "askno", Rect::new(r.x + r.w - 190, r.y + r.h - 56, 160, 38), &t("ask.no"), "chitin", true, false),
        ),
    };
    if yes || ui.key(Key::Enter) {
        act = Some(Act::Confirmed(q));
    } else if no {
        act = Some(Act::CloseOverlay);
    }
    act
}

impl Game {
    /// The rows of the roster on top: the Inspect overlay's, else the army's.
    pub fn roster_items(&self) -> Vec<SheetItem> {
        if self.overlays.last() == Some(&Overlay::Inspect) {
            if let Some((_, items)) = &self.inspect {
                return items.clone();
            }
        }
        self.run.as_ref().map(army_items).unwrap_or_default()
    }
}

fn settings(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, s: &crate::game::Settings) -> Option<Act> {
    let r = Rect::new(230, 26, 500, 488);
    plate(ui, cv, a, cls, r);
    heading(cv, a, &t("settings.title"), 480, r.y + 18, 24, cols(cls), Align::Center);
    let mut act = None;
    let lx = r.x + 36;
    let cx = r.x + 300;
    let mut y = r.y + 64;
    // the loudness: the whole game's, the music's, the battle's and the interface's under it — ten notches each,
    // arrows either side
    let sliders = [("settings.volume", s.volume), ("settings.vol.music", s.music_vol), ("settings.vol.battle", s.battle_vol), ("settings.vol.ui", s.ui_vol)];
    for (i, (k, v)) in sliders.into_iter().enumerate() {
        text(cv, a, &t(k), lx, y + 2, INK, Align::Left);
        if arrow(ui, cv, a, &format!("vol{i}-"), cx - 30, y, true) {
            act = Some(Act::Volume(i as u8, -1));
        }
        for n in 0..10 {
            let on = (n as u8) < v;
            let c = if !on {
                [52, 44, 60, 255]
            } else if cls == Class::Foundry {
                [240, 170, 70, 255]
            } else {
                [150, 230, 70, 255]
            };
            cv.fill(cx + n * 12, y + 3, 9, 14, [14, 10, 18, 255]);
            cv.fill(cx + n * 12 + 1, y + 4, 7, 12, c);
        }
        if arrow(ui, cv, a, &format!("vol{i}+"), cx + 124, y, false) {
            act = Some(Act::Volume(i as u8, 1));
        }
        y += 32;
    }
    y += 6;
    let on_off = |b: bool| if b { t("settings.on") } else { t("settings.off") };
    let lang = crate::text::langs().into_iter().find(|(c, _)| *c == s.lang).map_or_else(|| t("lang.name"), |(_, n)| n);
    let rows: [(&str, String, Act); 6] = [
        ("settings.screen", if s.fullscreen { t("settings.full") } else { t("settings.window") }, Act::Fullscreen),
        ("settings.camera", t(&format!("cam.{}", s.cam_level())), Act::Camera),
        ("settings.scale", if s.ui_scale == 0 { t("settings.auto") } else { format!("×{}", s.ui_scale) }, Act::UiScale),
        ("settings.speed", format!("×{}", s.speed), Act::Speed),
        ("settings.hints", on_off(s.hints), Act::Hints),
        ("settings.lang", lang, Act::Lang),
    ];
    for (i, (k, v, a2)) in rows.into_iter().enumerate() {
        text(cv, a, &t(k), lx, y + 2, INK, Align::Left);
        let row = Rect::new(cx - 30, y - 4, 174, 28);
        let (over, kk) = ui.hot(&format!("set{i}"), row);
        cell(ui, cv, a, cls, row, if over { "hover" } else { "normal" });
        if kk > 0.01 {
            cv.glow(row.cx() as f32, row.cy() as f32, 80.0, [255, 200, 120], 0.06 * kk);
        }
        text(cv, a, &v, row.cx(), y + 2, GOLD, Align::Center);
        if ui.clicked(row) {
            ui.sound("toggle");
            act = Some(a2);
        }
        y += 34;
    }
    let done = match cls {
        Class::Foundry => ui.tag(cv, a, "done", r.cx() - 60, r.y + r.h - 58, &t("settings.done"), "brass", true),
        Class::Swarm => ui.chitin(cv, a, "done", Rect::new(r.cx() - 90, r.y + r.h - 58, 180, 42), &t("settings.done"), "acid", true, false),
    };
    if done {
        act = Some(Act::CloseOverlay);
    }
    act
}

fn arrow(ui: &mut Ui, cv: &mut Image, a: &Assets, id: &str, x: i32, y: i32, left: bool) -> bool {
    let r = Rect::new(x, y, 20, 20);
    let (_, k) = ui.hot(id, r);
    ui.put(cv, a, if left { "foundry/arrow_left" } else { "foundry/arrow_right" }, x, y, 1.0);
    if k > 0.01 {
        cv.glow((x + 10) as f32, (y + 10) as f32, 14.0, [255, 220, 160], 0.25 * k);
    }
    let hit = ui.clicked(r);
    if hit {
        ui.sound("click");
    }
    hit
}

// ---------------------------------------------------------------- the army: every body, its full sheet

/// A damage type's word and glyph.
fn dmg_word(d: Dmg) -> (String, &'static str) {
    match d {
        Dmg::Pierce => (t("dmg.pierce"), "glyph/dmg:кол"),
        Dmg::Slash => (t("dmg.slash"), "glyph/dmg:руб"),
        Dmg::Blunt => (t("dmg.blunt"), "glyph/dmg:дроб"),
        Dmg::Fire => (t("dmg.fire"), "glyph/dmg:огонь"),
        Dmg::Cold => (t("dmg.cold"), "glyph/dmg:холод"),
        Dmg::Shock => (t("dmg.shock"), "glyph/dmg:молния"),
        Dmg::Poison => (t("dmg.poison"), "glyph/dmg:яд"),
        Dmg::Acid => (t("dmg.acid"), "glyph/dmg:кисл"),
    }
}

/// An armor type's word.
fn armor_word(a: sim::model::ArmorType) -> String {
    use sim::model::ArmorType as A;
    t(match a {
        A::None => "at.none",
        A::Soft => "at.soft",
        A::Leather => "at.leather",
        A::Chain => "at.chain",
        A::Plate => "at.plate",
        A::Cast => "at.cast",
        A::Chitin => "at.chitin",
        A::HeavyChitin => "at.heavychitin",
        A::Bone => "at.bone",
        A::Wood => "at.wood",
        A::Stone => "at.stone",
        A::Iron => "at.iron",
        A::Flame => "at.flame",
    })
}

/// «+2», «−1» or nothing: a blow's bonus as the sheet writes it.
fn plus(b: i32) -> String {
    match b {
        0 => String::new(),
        b if b > 0 => format!("+{b}"),
        b => format!("-{}", -b),
    }
}

/// A trait's name and what it does, its numbers in.
pub fn trait_words(tr: &sim::model::Trait) -> (String, String) {
    use sim::model::Trait as T;
    let n = |k: &str, l: &str| (t(k), t(l));
    match *tr {
        T::Zaslon => n("tr.zaslon", "tr.zaslon.l"),
        T::Probivnoy => n("tr.probivnoy", "tr.probivnoy.l"),
        T::Caster => n("tr.caster", "tr.caster.l"),
        T::Pitanie => n("tr.pitanie", "tr.pitanie.l"),
        T::Zamykanie => n("tr.zamykanie", "tr.zamykanie.l"),
        T::ZharGorna => n("tr.zhar", "tr.zhar.l"),
        T::Navodka => n("tr.navodka", "tr.navodka.l"),
        T::Naladka => n("tr.naladka", "tr.naladka.l"),
        T::NoAttack => n("tr.noattack", "tr.noattack.l"),
        T::FireResist75 => n("tr.fireresist", "tr.fireresist.l"),
        T::Mindless => n("tr.mindless", "tr.mindless.l"),
        T::PoisonImmune => n("tr.poisonimmune", "tr.poisonimmune.l"),
        T::Unstoppable => n("tr.unstoppable", "tr.unstoppable.l"),
        T::Fear { die, radius } => (t("tr.fear"), tf("tr.fear.l", &[("d", &die), ("r", &radius)])),
        T::Leader => n("tr.leader", "tr.leader.l"),
        T::Staya => n("tr.staya", "tr.staya.l"),
        T::Devour => n("tr.devour", "tr.devour.l"),
        T::Stroy => n("tr.stroy", "tr.stroy.l"),
        T::Flyer => n("tr.flyer", "tr.flyer.l"),
        T::Venom { die } => (t("tr.venom"), tf("tr.venom.l", &[("d", &die)])),
        T::BurstAcid { die } => (t("tr.burstacid"), tf("tr.burstacid.l", &[("d", &die)])),
        T::Charge => n("tr.charge", "tr.charge.l"),
        T::Thorns { die } => (t("tr.thorns"), tf("tr.thorns.l", &[("d", &die)])),
        T::CurlUp => n("tr.curlup", "tr.curlup.l"),
        T::Leap => n("tr.leap", "tr.leap.l"),
        T::TwinBlades => n("tr.twinblades", "tr.twinblades.l"),
        T::Glow => n("tr.glow", "tr.glow.l"),
        T::HiveMind => n("tr.hivemind", "tr.hivemind.l"),
        T::Grows => n("tr.grows", "tr.grows.l"),
        T::Infects => n("tr.infects", "tr.infects.l"),
        T::Changeling => n("tr.changeling", "tr.changeling.l"),
        T::Viviparous => n("tr.viviparous", "tr.viviparous.l"),
        T::Spitter => n("tr.spitter", "tr.spitter.l"),
        T::Midges => n("tr.midges", "tr.midges.l"),
        T::Cloud => n("tr.cloud", "tr.cloud.l"),
        T::Spinner => n("tr.spinner", "tr.spinner.l"),
        T::Honey => n("tr.honey", "tr.honey.l"),
        T::Buds => n("tr.buds", "tr.buds.l"),
        T::Chirr => n("tr.chirr", "tr.chirr.l"),
        T::ThirdStage => n("tr.thirdstage", "tr.thirdstage.l"),
        T::Hungry { left } => (t("tr.hungry"), tf("tr.hungry.l", &[("n", &left)])),
        T::Mimic => n("tr.mimic", "tr.mimic.l"),
        T::Puppeteer => n("tr.puppeteer", "tr.puppeteer.l"),
        T::Puppet => n("tr.puppet", "tr.puppet.l"),
        T::Mirage => n("tr.mirage", "tr.mirage.l"),
        T::Ghost => n("tr.ghost", "tr.ghost.l"),
        T::Tesla => n("tr.tesla", "tr.tesla.l"),
        T::Trophies => n("tr.trophies", "tr.trophies.l"),
        T::Wall => n("tr.wall", "tr.wall.l"),
        T::Building => n("tr.building", "tr.building.l"),
        T::Siege => n("tr.siege", "tr.siege.l"),
        T::Raider => n("tr.raider", "tr.raider.l"),
        T::Sergeant => n("tr.sergeant", "tr.sergeant.l"),
        T::Alpha => n("tr.alpha", "tr.alpha.l"),
        T::Ossuary => n("tr.ossuary", "tr.ossuary.l"),
        T::Metamorph => n("tr.metamorph", "tr.metamorph.l"),
        T::Contagion => n("tr.contagion", "tr.contagion.l"),
        T::Grounded => n("tr.grounded", "tr.grounded.l"),
        T::Set { e } => (t(&format!("set.{}", e.key())), t(&format!("set.{}.l", e.key()))),
        T::HotArmor => n("tr.hotarmor", "tr.hotarmor.l"),
        T::Blazing => n("tr.blazing", "tr.blazing.l"),
        T::Oily => n("tr.oily", "tr.oily.l"),
        T::Slimy => n("tr.slimy", "tr.slimy.l"),
        T::Stubborn => n("tr.stubborn", "tr.stubborn.l"),
        T::Boss => n("tr.boss", "tr.boss.l"),
        T::DryChitin => n("tr.drychitin", "tr.drychitin.l"),
        T::TowerShield => n("tr.towershield", "tr.towershield.l"),
        T::Pierce => n("tr.pierce", "tr.pierce.l"),
        T::Sparks => n("tr.sparks", "tr.sparks.l"),
        T::Torch => n("tr.torch", "tr.torch.l"),
        T::Reach => n("tr.reach", "tr.reach.l"),
        T::Splash => n("tr.splash", "tr.splash.l"),
        T::Ricochet => n("tr.ricochet", "tr.ricochet.l"),
        T::Bulwark => n("tr.bulwark", "tr.bulwark.l"),
        T::Banner => n("tr.banner", "tr.banner.l"),
        T::Chalice => n("tr.chalice", "tr.chalice.l"),
        T::Crush => n("tr.crush", "tr.crush.l"),
        T::Bell => n("tr.bell", "tr.bell.l"),
        T::LoadedDice => n("tr.loadeddice", "tr.loadeddice.l"),
        T::Hourglass => n("tr.hourglass", "tr.hourglass.l"),
        T::Flare => n("tr.flare", "tr.flare.l"),
        T::ShedPlates => n("tr.shedplates", "tr.shedplates.l"),
        T::Chain => n("tr.chain", "tr.chain.l"),
        T::Whirl => n("tr.whirl", "tr.whirl.l"),
        T::Rubble => n("tr.rubble", "tr.rubble.l"),
        T::Lob => n("tr.lob", "tr.lob.l"),
        T::Escort => n("tr.escort", "tr.escort.l"),
        T::Rally => n("tr.rally", "tr.rally.l"),
        T::MindWard => n("tr.mindward", "tr.mindward.l"),
        T::Belch => n("tr.belch", "tr.belch.l"),
        T::AcidBlood => n("tr.acidblood", "tr.acidblood.l"),
        T::PlagueBlood => n("tr.plagueblood", "tr.plagueblood.l"),
        T::Cocoon => n("tr.cocoon", "tr.cocoon.l"),
        T::Shockwave => n("tr.shockwave", "tr.shockwave.l"),
        T::Ambush => n("tr.ambush", "tr.ambush.l"),
        T::Regen => n("tr.regen", "tr.regen.l"),
        T::Ripen => n("tr.ripen", "tr.ripen.l"),
        T::Heirs => n("tr.heirs", "tr.heirs.l"),
        T::Foundlings => n("tr.foundlings", "tr.foundlings.l"),
        T::DeathCry => n("tr.deathcry", "tr.deathcry.l"),
        T::Muddle => n("tr.muddle", "tr.muddle.l"),
        T::PsiWard => n("tr.psiward", "tr.psiward.l"),
        T::Tribute => n("tr.tribute", "tr.tribute.l"),
        T::Sacrifice => n("tr.sacrifice", "tr.sacrifice.l"),
        T::Stomach => n("tr.stomach", "tr.stomach.l"),
        T::Pack => n("tr.pack", "tr.pack.l"),
        T::Rot => n("tr.rot", "tr.rot.l"),
        T::Rust => n("tr.rust", "tr.rust.l"),
        T::Spores => n("tr.spores", "tr.spores.l"),
        T::Carriers => n("tr.carriers", "tr.carriers.l"),
        T::Undying => n("tr.undying", "tr.undying.l"),
        T::Husk => n("tr.husk", "tr.husk.l"),
        T::Leech => n("tr.leech", "tr.leech.l"),
        T::Bodyguard => n("tr.bodyguard", "tr.bodyguard.l"),
        T::PsiBolt => n("tr.psibolt", "tr.psibolt.l"),
        T::Reload => n("tr.reload", "tr.reload.l"),
        T::Prayer => n("tr.prayer", "tr.prayer.l"),
        T::Undead => n("tr.undead", "tr.undead.l"),
        T::Reassemble => n("tr.reassemble", "tr.reassemble.l"),
        T::Paralyze => n("tr.paralyze", "tr.paralyze.l"),
        T::Hunt => n("tr.hunt", "tr.hunt.l"),
        T::Wild => n("tr.wild", "tr.wild.l"),
        T::Raised => n("tr.raised", "tr.raised.l"),
        T::ShieldWall => n("tr.shieldwall", "tr.shieldwall.l"),
        T::GiantBane => n("tr.giantbane", "tr.giantbane.l"),
        T::Pavise => n("tr.pavise", "tr.pavise.l"),
        T::Martyr => n("tr.martyr", "tr.martyr.l"),
        T::Duel => n("tr.duel", "tr.duel.l"),
        T::Hollow => n("tr.hollow", "tr.hollow.l"),
        T::Bloodlust => n("tr.bloodlust", "tr.bloodlust.l"),
        T::Incorporeal => n("tr.incorporeal", "tr.incorporeal.l"),
        T::Drain => n("tr.drain", "tr.drain.l"),
        T::BoneShield => n("tr.boneshield", "tr.boneshield.l"),
        T::Hamstring => n("tr.hamstring", "tr.hamstring.l"),
        T::Rage => n("tr.rage", "tr.rage.l"),
        T::Peck => n("tr.peck", "tr.peck.l"),
        T::Roots => n("tr.roots", "tr.roots.l"),
        // the Foundry's weapons
        T::Gatling => n("tr.gatling", "tr.gatling.l"),
        T::Saw => n("tr.saw", "tr.saw.l"),
        T::Sweep => n("tr.sweep", "tr.sweep.l"),
        // the modules that change how the battle moves, the Forge's weakness, the Architect's builds
        T::Anchor => n("tr.anchor", "tr.anchor.l"),
        T::Breaker => n("tr.breaker", "tr.breaker.l"),
        T::Reflector => n("tr.reflector", "tr.reflector.l"),
        T::Spring => n("tr.spring", "tr.spring.l"),
        T::SawLegs => n("tr.sawlegs", "tr.sawlegs.l"),
        T::Tracks => n("tr.tracks", "tr.tracks.l"),
        T::Gasnet => n("tr.gasnet", "tr.gasnet.l"),
        T::Signal => n("tr.signal", "tr.signal.l"),
        T::Keystone => n("tr.keystone", "tr.keystone.l"),
        // the frame pools'
        T::Smokestack => n("tr.smokestack", "tr.smokestack.l"),
        T::Greedy => n("tr.greedy", "tr.greedy.l"),
        T::Hotshot => n("tr.hotshot", "tr.hotshot.l"),
        T::Spares => n("tr.spares", "tr.spares.l"),
        // the rare modules and the cores
        T::Nozzles => n("tr.nozzles", "tr.nozzles.l"),
        T::Bounce => n("tr.bounce", "tr.bounce.l"),
        T::Firestorm => n("tr.firestorm", "tr.firestorm.l"),
        T::Mill => n("tr.mill", "tr.mill.l"),
        T::Dome => n("tr.dome", "tr.dome.l"),
        T::Poker => n("tr.poker", "tr.poker.l"),
        T::FireCore => n("tr.firecore", "tr.firecore.l"),
        T::VoltCore => n("tr.voltcore", "tr.voltcore.l"),
        T::BombCore => n("tr.bombcore", "tr.bombcore.l"),
        T::Build { b } => (
            tf("tr.build", &[("name", &t(&format!("find.{}", b.key())))]),
            tf("tr.build.l", &[("what", &t(&format!("find.{}.l", b.key())))]),
        ),
        // the swarm's grafts
        T::VenomSilk => n("tr.venomsilk", "tr.venomsilk.l"),
        T::Avenge => n("tr.avenge", "tr.avenge.l"),
        T::Hush => n("tr.hush", "tr.hush.l"),
        T::Pop => n("tr.pop", "tr.pop.l"),
        T::Gluttony => (t("tr.gluttony"), tf("tr.gluttony.l", &[("n", &sim::battle::GORGE)])),
        T::SporeWind => n("tr.sporewind", "tr.sporewind.l"),
        T::PlagueMarrow => n("tr.plaguemarrow", "tr.plaguemarrow.l"),
        // what the artifacts give a body: their own habit, awoken — its stronger one, a pair made — the pair's
        T::Spark => n("tr.spark", "tr.spark.l"),
        T::Drum => n("tr.drum", "tr.drum.l"),
        T::Shackle => n("tr.shackle", "tr.shackle.l"),
        T::Lone => n("tr.lone", "tr.lone.l"),
        T::Spyglass => n("tr.spyglass", "tr.spyglass.l"),
        T::Tar => n("tr.tar", "tr.tar.l"),
        T::Censer => (t("tr.censer"), tf("tr.censer.l", &[("n", &sim::battle::SMOKE)])),
        T::Trap => n("tr.trap", "tr.trap.l"),
        T::Awake { a } => (tf("tr.awake", &[("name", &t(&format!("art.{}", a.key())))]), t(&format!("art.{}.w", a.key()))),
        T::Bond { p } => (tf("tr.bond", &[("name", &t(&format!("pair.{}", p.key())))]), t(&format!("pair.{}.l", p.key()))),
        // the leaders' paths' summits
        T::Fury => n("tr.fury", "tr.fury.l"),
        T::SecondHeart => n("tr.secondheart", "tr.secondheart.l"),
        T::Grid => n("tr.grid", "tr.grid.l"),
        T::Prototype => n("tr.prototype", "tr.prototype.l"),
        T::Frenzy => n("tr.frenzy", "tr.frenzy.l"),
        T::Junk => n("tr.junk", "tr.junk.l"),
        T::Loopholes => n("tr.loopholes", "tr.loopholes.l"),
        T::Guild => n("tr.guild", "tr.guild.l"),
        T::CarrionBrood => n("tr.carrionbrood", "tr.carrionbrood.l"),
        T::Reborn => n("tr.reborn", "tr.reborn.l"),
        T::Abyss => n("tr.abyss", "tr.abyss.l"),
        T::BellyBrood => n("tr.bellybrood", "tr.bellybrood.l"),
        T::Pestilence => n("tr.pestilence", "tr.pestilence.l"),
        T::Rebirth => n("tr.rebirth", "tr.rebirth.l"),
        T::Thrall => n("tr.thrall", "tr.thrall.l"),
        T::Seasoned => n("tr.seasoned", "tr.seasoned.l"),
        T::Knows { k } => {
            let who = sim::model::KNOWN.get(k as usize).map(|key| sim::data::unit(key).name.to_string()).unwrap_or_default();
            (t("tr.knows"), tf("tr.knows.l", &[("u", &who)]))
        }
    }
}

/// What an ability does, its numbers in.
pub fn ability_line(ab: &Ability) -> String {
    let hit = |die: u32, bonus: i32| format!("1–{die}{}", plus(bonus));
    match *ab {
        Ability::Volley { every, die, bonus, dmg } => tf("ab.volley.l", &[("e", &every), ("h", &hit(die, bonus)), ("t", &dmg_word(dmg).0)]),
        Ability::Repair { every, amount } => tf("ab.repair.l", &[("e", &every), ("n", &amount)]),
        Ability::Bolt { every, die, bonus, dmg, range } => tf("ab.bolt.l", &[("e", &every), ("h", &hit(die, bonus)), ("t", &dmg_word(dmg).0), ("r", &range)]),
        Ability::Flail => t("ab.flail.l"),
        Ability::Plates(n) => tf("ab.plates.l", &[("n", &n)]),
        Ability::PointBlank => t("ab.pointblank.l"),
        Ability::Intercept => t("ab.intercept.l"),
        Ability::Flash { every } => tf("ab.flash.l", &[("e", &every)]),
        Ability::Spit { every, die } => tf("ab.spit.l", &[("e", &every), ("d", &die)]),
        Ability::Brood { every, n } => tf("ab.brood.l", &[("e", &every), ("n", &n)]),
        Ability::Mark { every } => tf("ab.mark.l", &[("e", &every)]),
        Ability::Overload { every } => tf("ab.overload.l", &[("e", &every)]),
        Ability::Fireball { every, die, bonus, range } => tf("ab.fireball.l", &[("e", &every), ("h", &hit(die, bonus)), ("r", &range)]),
        Ability::Quake { every, die, bonus, .. } => tf("ab.quake.l", &[("e", &every), ("h", &hit(die, bonus))]),
        Ability::Augment => t("ab.augment.l"),
        Ability::Tinker { every } => tf("ab.tinker.l", &[("e", &every)]),
        Ability::Hurl { every, range } => tf("ab.hurl.l", &[("e", &every), ("r", &range)]),
        Ability::Blueprint { n } => tf("ab.blueprint.l", &[("n", &n)]),
        Ability::Lay { every } => tf("ab.lay.l", &[("e", &every)]),
        Ability::Swap { every } => tf("ab.swap.l", &[("e", &every)]),
        Ability::Capture { every } => tf("ab.capture.l", &[("e", &every), ("r", &sim::battle::CAPTURE_REACH)]),
        Ability::Swallow { every } => tf("ab.swallow.l", &[("e", &every)]),
        Ability::Pandemic { n } => tf("ab.pandemic.l", &[("n", &n)]),
        Ability::Raise { every, n } => tf("ab.raise.l", &[("e", &every), ("n", &n)]),
        Ability::Call { every, n } => tf("ab.call.l", &[("e", &every), ("n", &n)]),
        Ability::Turret { die, range } => tf("ab.turret.l", &[("h", &hit(die, 0)), ("r", &range)]),
        Ability::Claw { every } => tf("ab.claw.l", &[("e", &every)]),
        Ability::Rockets { every, die, bonus, range } => tf("ab.rockets.l", &[("e", &every), ("h", &hit(die, bonus)), ("r", &range)]),
        Ability::Harpoon { every, range } => tf("ab.harpoon.l", &[("e", &every), ("r", &range)]),
        Ability::Piledriver { every } => tf("ab.piledriver.l", &[("e", &every)]),
        Ability::Magnet { every, repel } => {
            let mut l = tf("ab.magnet.l", &[("e", &every)]);
            if repel {
                l += &t("ab.magnet.repel");
            }
            l
        }
        Ability::Lightning { n } => tf("ab.lightning.l", &[("n", &n)]),
        Ability::Discharge { every, radius } => tf("ab.discharge.l", &[("e", &every), ("r", &radius)]),
        Ability::Firewall { cells } => tf("ab.firewall.l", &[("n", &cells)]),
        Ability::Blades { every } => tf("ab.blades.l", &[("e", &every)]),
        Ability::Whistle { every, die, radius } => tf("ab.whistle.l", &[("e", &every), ("d", &die), ("r", &radius)]),
        Ability::Breath { every, die } => tf("ab.breath.l", &[("e", &every), ("h", &hit(die, 0))]),
        Ability::Bomb { every, die, bonus } => tf("ab.bomb.l", &[("e", &every), ("h", &hit(die, bonus))]),
        Ability::Grease { every } => tf("ab.grease.l", &[("e", &every)]),
        Ability::Weld { every, amount } => tf("ab.weld.l", &[("e", &every), ("n", &amount)]),
        Ability::OilTank { every } => tf("ab.oiltank.l", &[("e", &every)]),
        Ability::Hoist { n } => tf("ab.hoist.l", &[("n", &n)]),
    }
}

/// One row of a roster and its sheet: a body as it goes into battle, how many of it, what it is, what it does and
/// carries; in battle — how it stands now.
#[derive(Clone)]
pub struct SheetItem {
    pub t: Template,
    pub n: usize,
    pub kind: String,
    pub broken: bool,
    /// Its modules (with levels) or its breed's mutations: (name, what it does, icon).
    pub carried: Vec<(String, String, Option<String>)>,
    /// How it stands in the battle now (health left, fallen), if seen in a battle.
    pub state: Option<(String, [u8; 3])>,
    /// Its side in a battle (0 — ours), for the list's colour.
    pub foe: bool,
}

impl SheetItem {
    /// A body seen from outside a run (an enemy, a recruit, a leader's start): its kind from what it is.
    pub fn of(body: &Template, n: usize, foe: bool) -> SheetItem {
        let kind = if body.has(sim::model::Trait::Leader) {
            t("sheet.leader")
        } else if body.golem {
            t("sheet.golem")
        } else {
            t("sheet.creature")
        };
        SheetItem { t: body.clone(), n, kind, broken: false, carried: vec![], state: None, foe }
    }

    /// Every line of the sheet: abilities, traits, then what it carries.
    pub fn lines(&self) -> Vec<(String, String, Option<String>)> {
        let mut lines = vec![];
        for ab in &self.t.abilities {
            lines.push((ability_name(ab), ability_line(ab), None));
        }
        // a habit the body has more than once (a swarm mutation's level) — once, with its level
        let mut seen: Vec<sim::model::Trait> = vec![];
        for tr in &self.t.traits {
            if seen.contains(tr) {
                continue;
            }
            seen.push(*tr);
            let (mut nm, l) = trait_words(tr);
            // a mutation of the same name tells it below, level by level
            if self.carried.iter().any(|(c, _, _)| *c == nm || c.starts_with(&format!("{nm} "))) {
                continue;
            }
            let lv = self.t.level(*tr);
            if lv > 1 {
                nm = format!("{nm} {}", t(&format!("lvl.{}", lv.min(3))));
            }
            lines.push((nm, l, None));
        }
        lines.extend(self.carried.iter().cloned());
        lines
    }
}

/// Bodies grouped by name for a roster: the same body once, with how many.
pub fn grouped(ts: &[Template], foe: bool) -> Vec<SheetItem> {
    let mut out: Vec<SheetItem> = vec![];
    for t in ts {
        match out.iter_mut().find(|it| it.t.name == t.name && it.t.hp == t.hp) {
            Some(it) => it.n += 1,
            None => out.push(SheetItem::of(t, 1, foe)),
        }
    }
    out
}

/// The army's rows: a golem (or the leader) a row; the swarm a row a kind (how many of it) — broken ones apart.
pub fn army_rows(run: &Run) -> Vec<(usize, usize)> {
    let mut gs: Vec<(usize, usize)> = vec![];
    for (i, m) in run.army.iter().enumerate() {
        if run.class == Class::Swarm && !run.is_leader(m) {
            if let Some(g) = gs.iter_mut().find(|(j, _)| run.army[*j].t.name == m.t.name && run.army[*j].broken == m.broken && !run.is_leader(&run.army[*j])) {
                g.1 += 1;
                continue;
            }
        }
        gs.push((i, 1));
    }
    gs
}

/// The army as a roster: each row's body as it goes into battle, with its modules or its breed's mutations.
pub fn army_items(run: &Run) -> Vec<SheetItem> {
    army_rows(run)
        .into_iter()
        .map(|(i, n)| {
            let m = &run.army[i];
            let b = run.body(m);
            let kind = if run.is_leader(m) {
                t("sheet.leader")
            } else if m.t.golem {
                t("sheet.golem")
            } else {
                t("sheet.creature")
            };
            SheetItem { t: b, n, kind, broken: m.broken, carried: sheet_lines(run, m), state: None, foe: false }
        })
        .collect()
}

/// What a member carries: its modules (with levels) or the swarm's mutations (with levels).
pub fn sheet_lines(run: &Run, m: &sim::run::Member) -> Vec<(String, String, Option<String>)> {
    let mut lines = vec![];
    if run.class == Class::Foundry {
        for (j, k) in m.mods.iter().enumerate() {
            let lv = t(&format!("lvl.{}", m.level(j)));
            lines.push((format!("{} {lv}", t(&format!("find.{k}"))), t(&format!("find.{k}.l")), Some(format!("module/{k}"))));
        }
    } else {
        // the swarm's mutations, each at its level: what every level up to it adds
        let lead = run.is_leader(m);
        for (k, lv) in &run.mutations {
            let Some(mu) = sim::data::mutation(k).filter(|mu| mu.personal == lead) else { continue };
            let name = if mu.max() > 1 { format!("{} {}", t(&format!("find.{k}")), t(&format!("lvl.{lv}"))) } else { t(&format!("find.{k}")) };
            let what: Vec<String> = (1..=*lv).map(|n| if n == 1 { t(&format!("find.{k}.l")) } else { t(&format!("find.{k}.l{n}")) }).collect();
            lines.push((name, what.join(" · "), Some(format!("swarm/{k}"))));
        }
    }
    lines
}

/// How many rows of a roster's list show at once.
pub const ARMY_ROWS: usize = 9;

/// A roster, as in the strategy games of old: every body down the left (the wheel scrolls), the one picked — its
/// whole sheet on the right. The army's own adds its artifacts under the list.
#[allow(clippy::too_many_arguments)]
fn roster(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, title: &str, items: &[SheetItem], sel: usize, top: usize, sheet_top: usize, run: Option<&Run>) -> Option<Act> {
    let r = Rect::new(24, 24, 912, 492);
    plate(ui, cv, a, cls, r);
    heading(cv, a, title, 480, r.y + 10, 24, cols(cls), Align::Center);
    let mut act = None;
    let sel = sel.min(items.len().saturating_sub(1));
    let font = &a.fonts["text16"];
    let list = Rect::new(r.x + 18, r.y + 54, 286, ARMY_ROWS as i32 * 40);
    let (over_list, _) = ui.hot("armylist", list);
    if over_list && ui.wheel != 0 {
        act = Some(Act::ArmyScroll(-ui.wheel));
    }
    let top = top.min(items.len().saturating_sub(ARMY_ROWS));
    for (k, it) in items.iter().enumerate().skip(top).take(ARMY_ROWS) {
        let row = Rect::new(list.x, list.y + (k - top) as i32 * 40, list.w, 36);
        let (over, kk) = ui.hot(&format!("arow{k}"), row);
        let picked = k == sel;
        cell(ui, cv, a, cls, row, if picked { "hover" } else { "normal" });
        if kk > 0.01 || picked {
            cv.glow(row.cx() as f32, row.cy() as f32, 120.0, if cls == Class::Foundry { [255, 190, 110] } else { [150, 230, 70] }, if picked { 0.12 } else { 0.06 * kk });
        }
        let mut pic = Image::clear(44, 34);
        small(&mut pic, a, &it.t, 22, 32, it.foe, it.broken);
        cv.blit(&pic, row.x + 4, row.y + 1, false, 1.0);
        let name = if it.t.has(sim::model::Trait::Leader) { format!("{} · {}", it.t.name, t("sheet.leader")) } else { it.t.name.to_string() };
        let col = if it.broken || it.state.as_ref().is_some_and(|s| s.1 == RED) {
            MUTED
        } else if it.foe {
            [240, 150, 130]
        } else if picked {
            GOLD
        } else {
            INK
        };
        let shown = font.wrap(&name, row.w - 110).into_iter().next().unwrap_or_default();
        font.draw(cv, &shown, row.x + 52, row.y + 10, col, Some(EDGE), Align::Left, 1.0);
        let right = if it.broken { t("card.broken") } else if it.n > 1 { tf("card.count", &[("n", &it.n)]) } else { String::new() };
        font.draw(cv, &right, row.x + row.w - 8, row.y + 10, if it.broken { RED } else { GOLD }, Some(EDGE), Align::Right, 1.0);
        if over && ui.clicked(row) {
            act = Some(Act::ArmySel(k));
        }
    }
    if items.len() > ARMY_ROWS {
        let bar = Rect::new(list.x + list.w + 6, list.y, 6, list.h);
        cv.fill(bar.x, bar.y, bar.w, bar.h, [20, 16, 22, 200]);
        let h = (bar.h as usize * ARMY_ROWS / items.len()).max(16) as i32;
        let y = bar.y + ((bar.h - h) as usize * top / (items.len() - ARMY_ROWS)) as i32;
        cv.fill(bar.x, y, bar.w, h, [200, 170, 110, 255]);
        let total: usize = items.iter().map(|i| i.n).sum();
        text(cv, a, &tf("army.count", &[("n", &total)]), list.x, list.y + list.h + 4, MUTED, Align::Left);
    }
    // the army's artifacts under the list
    if let Some(run) = run {
        let ay = r.y + r.h - 44;
        text(cv, a, &t("army.artifacts"), list.x, ay + 8, MUTED, Align::Left);
        if run.artifacts.is_empty() {
            text(cv, a, &t("army.none"), list.x + 120, ay + 8, PALE, Align::Left);
        }
        let step = if run.artifacts.len() > 8 { 26 } else { 36 };
        for (i, art) in run.artifacts.iter().enumerate() {
            let (x, y) = (list.x + 120 + i as i32 * step, ay);
            artifact_icon(ui, cv, a, *art, x, y, 2);
            // awoken: a gold line under it
            if run.awake(*art) {
                cv.fill(x + 4, y + 33, 24, 2, [GOLD[0], GOLD[1], GOLD[2], 255]);
            }
            if ui.hot(&format!("aa{i}"), Rect::new(x, y, step.min(32), 32)).0 {
                ui.tooltip(artifact_tip(run, *art));
            }
        }
    }
    if let Some(it) = items.get(sel) {
        let sr = Rect::new(r.x + 330, r.y + 50, r.w - 348, r.h - 104);
        sheet(ui, cv, a, cls, it, sr, sheet_top);
        if ui.hot("armysheet", sr).0 && ui.wheel != 0 {
            act = Some(Act::SheetScroll(-ui.wheel));
        }
    }
    if ui.minor(cv, a, cls, "close", r.x + r.w - 190, r.y + r.h - 44, &t("army.close"), true) {
        act = Some(Act::CloseOverlay);
    }
    act
}

/// One body's whole sheet: its picture, name and kind; its numbers (as it goes into battle); in battle how it stands
/// now; everything it does and carries (the wheel goes down a long one).
fn sheet(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, it: &SheetItem, r: Rect, skip: usize) {
    let font = &a.fonts["text16"];
    let b = &it.t;
    cv.fill(r.x, r.y, r.w, r.h, [10, 8, 12, 110]);
    let pr = Rect::new(r.x + 8, r.y + 8, 132, 132);
    cv.fill(pr.x, pr.y, pr.w, pr.h, [16, 12, 18, 255]);
    cv.shadow(pr.cx() as f32, (pr.y + pr.h - 14) as f32, 50.0, 8.0);
    let mut pic = Image::clear(pr.w, pr.h);
    portrait(ui, &mut pic, a, b, pr.w / 2, pr.h - 12, if it.broken { 0.5 } else { 1.0 }, it.foe);
    cv.blit(&pic, pr.x, pr.y, false, 1.0);
    let title = if it.foe {
        [240, 150, 130]
    } else if cls == Class::Foundry {
        [255, 214, 150]
    } else {
        ACID2
    };
    a.fonts["title16"].draw(cv, &b.name, r.x + 152, r.y + 12, title, Some(EDGE), Align::Left, 1.0);
    let mut sub = format!("{} · {}", it.kind, armor_word(b.armor_type));
    if it.n > 1 {
        sub = format!("{sub} · {}", tf("card.count", &[("n", &it.n)]));
    }
    if it.broken {
        sub = format!("{sub} · {}", t("card.broken"));
    }
    font.draw(cv, &sub, r.x + 152, r.y + 34, if it.broken { RED } else { MUTED }, Some(EDGE), Align::Left, 1.0);
    let (dw, dg) = dmg_word(b.dmg);
    let blow = if b.die == 0 || b.has(sim::model::Trait::NoAttack) { t("card.nohit") } else { format!("1–{}{} · {dw}", b.die, plus(b.bonus)) };
    let morale = if b.has(sim::model::Trait::Mindless) { "—".to_string() } else { b.morale.to_string() };
    let stats: [(&str, String, String); 8] = [
        ("glyph/здоровье", t("sheet.hp"), b.hp.to_string()),
        ("glyph/броня", t("sheet.armor"), b.armor.to_string()),
        (dg, t("sheet.hit"), blow),
        ("glyph/дальность", t("sheet.range"), b.range.to_string()),
        ("glyph/скорость", t("sheet.speed"), b.speed.to_string()),
        ("glyph/инициатива", t("sheet.init"), b.init.to_string()),
        ("glyph/дух", t("sheet.morale"), morale),
        ("glyph/размер", t("sheet.size"), b.size.to_string()),
    ];
    for (k, (g, word, v)) in stats.iter().enumerate() {
        let (col, row) = ((k % 2) as i32, (k / 2) as i32);
        let x = r.x + 152 + col * 196;
        let y = r.y + 58 + row * 22;
        ui.icon(cv, a, g, x, y, 1, 1.0);
        font.draw(cv, word, x + 22, y, MUTED, Some(EDGE), Align::Left, 1.0);
        font.draw(cv, v, x + 190, y, INK, Some(EDGE), Align::Right, 1.0);
    }
    let lines = it.lines();
    let mut y = r.y + 152;
    match &it.state {
        // in battle: how it stands now, where «what it does» would begin
        Some((s, c)) => font.draw(cv, s, r.x + 10, y, *c, Some(EDGE), Align::Left, 1.0),
        None => font.draw(cv, &t("sheet.does"), r.x + 10, y, cols(cls).0, Some(EDGE), Align::Left, 1.0),
    }
    y += 22;
    if lines.is_empty() {
        font.draw(cv, &t("sheet.nothing"), r.x + 10, y, PALE, Some(EDGE), Align::Left, 1.0);
    }
    let bottom = r.y + r.h - 6;
    let skip = skip.min(lines.len().saturating_sub(1));
    if skip > 0 {
        font.draw(cv, &tf("sheet.above", &[("n", &skip)]), r.x + r.w - 10, y - 22, MUTED, Some(EDGE), Align::Right, 1.0);
    }
    for (k, (nm, l, icon)) in lines.iter().enumerate().skip(skip) {
        if y + 18 > bottom {
            font.draw(cv, &tf("sheet.below", &[("n", &(lines.len() - k))]), r.x + r.w - 10, bottom - 16, MUTED, Some(EDGE), Align::Right, 1.0);
            break;
        }
        let mut x = r.x + 10;
        if let Some(ic) = icon {
            ui.icon(cv, a, ic, x, y, 1, 1.0);
            x += 22;
        }
        let nw = font.width(nm);
        font.draw(cv, nm, x, y, GOLD, Some(EDGE), Align::Left, 1.0);
        let rest = r.x + r.w - 10 - (x + nw + 12);
        let parts = font.wrap(l, rest.max(80));
        for (p, part) in parts.iter().enumerate() {
            if y + 18 > bottom {
                break;
            }
            font.draw(cv, part, x + nw + 12, y, INK, Some(EDGE), Align::Left, 1.0);
            if p + 1 < parts.len() {
                y += 18;
            }
        }
        y += 20;
    }
}

/// What a key of the unlocks is: a leader, a module, a mutation, an artifact or an event.
enum Unlock {
    Leader(Class, usize),
    Building,
    Module,
    Mutation,
    Artifact(Artifact),
    Event,
}

fn unlock_kind(key: &str) -> Unlock {
    for cls in [Class::Foundry, Class::Swarm] {
        if let Some(i) = cls.leader_keys().iter().position(|k| *k == key) {
            return Unlock::Leader(cls, i);
        }
    }
    if sim::data::defense().buildings.iter().any(|b| b.key == key) {
        return Unlock::Building;
    }
    if sim::data::finds().modules.iter().any(|m| m.key == key) {
        return Unlock::Module;
    }
    if sim::data::finds().mutations.iter().any(|m| m.key == key) {
        return Unlock::Mutation;
    }
    match Artifact::ALL.iter().find(|a| a.key() == key) {
        Some(&art) => Unlock::Artifact(art),
        None => Unlock::Event,
    }
}

/// A key of the unlocks in words.
pub fn unlock_name(key: &str) -> String {
    match unlock_kind(key) {
        Unlock::Leader(cls, i) => t(&format!("leader.{}.{i}.name", ci(cls))),
        Unlock::Building => t(&format!("bld.{key}")),
        Unlock::Module | Unlock::Mutation => t(&format!("find.{key}")),
        Unlock::Artifact(art) => t(&format!("art.{}", art.key())),
        Unlock::Event => t(&format!("event.{key}.title")),
    }
}

/// A key of the unlocks as a chip: its icon, its name; what it does under the mouse. Its width.
fn unlock_chip(ui: &mut Ui, cv: &mut Image, a: &Assets, key: &str, x: i32, y: i32, on: bool) -> i32 {
    let kind = unlock_kind(key);
    let name = unlock_name(key);
    let font = &a.fonts["text16"];
    let w = 26 + font.width(&name) + 10;
    let r = Rect::new(x, y, w, 22);
    cv.fill(r.x, r.y, r.w, r.h, if on { [30, 24, 30, 220] } else { [14, 12, 16, 200] });
    let alpha = if on { 1.0 } else { 0.4 };
    match &kind {
        Unlock::Leader(..) => ui.icon(cv, a, "glyph/дух", x + 4, y + 2, 2, alpha),
        Unlock::Building => ui.icon(cv, a, "glyph/стена", x + 4, y + 2, 2, alpha),
        Unlock::Module => ui.icon(cv, a, &format!("module/{key}"), x + 4, y + 3, 1, alpha),
        Unlock::Mutation => ui.icon(cv, a, &format!("swarm/{key}"), x + 4, y + 3, 1, alpha),
        Unlock::Artifact(art) => {
            artifact_icon(ui, cv, a, *art, x + 4, y + 3, 1);
            if !on {
                cv.fill(x + 4, y + 3, 16, 16, [14, 12, 16, 150]);
            }
        }
        Unlock::Event => ui.icon(cv, a, "glyph/выбор", x + 4, y + 2, 2, alpha),
    }
    font.draw(cv, &name, x + 26, y + 3, if on { INK } else { PALE }, Some(EDGE), Align::Left, 1.0);
    if ui.hot(&format!("unl:{key}"), r).0 {
        let what = match kind {
            Unlock::Leader(cls, i) => (t(&format!("unlock.leader.{}", ci(cls))), t(&format!("leader.{}.{i}.rule", ci(cls)))),
            Unlock::Building => (t("unlock.building"), t(&format!("bld.{key}.l"))),
            Unlock::Module => (t("unlock.module"), t(&format!("find.{key}.l"))),
            Unlock::Mutation => (t("unlock.mutation"), t(&format!("find.{key}.l"))),
            Unlock::Artifact(art) => (t("unlock.artifact"), art_line(art)),
            Unlock::Event => (t("unlock.event"), String::new()),
        };
        let mut tip = vec![(name, GOLD), (what.0, MUTED)];
        if !what.1.is_empty() {
            tip.push((what.1, INK));
        }
        ui.tooltip(tip);
    }
    w
}

/// What the runs have opened and what is still shut: the experience, the levels of Heat, the steps — each with what
/// it opens, the shut ones dark.
fn unlocks(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, profile: &crate::game::Profile) -> Option<Act> {
    let r = Rect::new(90, 30, 780, 480);
    plate(ui, cv, a, cls, r);
    heading(cv, a, &t("unlocks.title"), 480, r.y + 18, 24, cols(cls), Align::Center);
    let u = sim::data::unlocks();
    let mut line = tf("unlocks.xp", &[("n", &profile.xp)]);
    if let Some(next) = u.next(profile.xp) {
        line = format!("{line} · {}", tf("unlocks.next", &[("n", &(next.xp - profile.xp))]));
    } else {
        line = format!("{line} · {}", t("unlocks.all"));
    }
    a.fonts["title16"].draw(cv, &line, 480, r.y + 54, GOLD, Some(EDGE), Align::Center, 1.0);
    let heat = |c: usize| if profile.heat_open[c] > 0 { roman(profile.heat_open[c]) } else { t("unlocks.heat.none") };
    let hl = format!("{} · {}", tf("unlocks.heat.0", &[("n", &heat(0))]), tf("unlocks.heat.1", &[("n", &heat(1))]));
    text(cv, a, &hl, 480, r.y + 76, [255, 140, 70], Align::Center);
    if ui.hot("unl:heat", Rect::new(r.x + 100, r.y + 74, r.w - 200, 20)).0 {
        ui.tooltip(vec![(t("unlocks.heat.how"), INK)]);
    }
    if profile.best.iter().any(|b| b.score > 0) {
        let bl = tf("unlocks.best", &[("a", &profile.best[0].score), ("b", &profile.best[1].score)]);
        text(cv, a, &bl, r.x + r.w - 24, r.y + 20, GOLD, Align::Right);
        if ui.hot("unl:best", Rect::new(r.x + r.w - 24 - a.fonts["text16"].width(&bl), r.y + 18, a.fonts["text16"].width(&bl), 20)).0 {
            ui.tooltip(vec![(t("unlocks.best.how"), INK)]);
        }
    }
    cv.fill(r.x + 20, r.y + 100, r.w - 40, 1, [180, 140, 70, 255]);
    let (x0, x1) = (r.x + 110, r.x + r.w - 24);
    let mut y = r.y + 112;
    for tier in &u.tiers {
        let on = profile.xp >= tier.xp;
        let label = tf("unlocks.tier", &[("n", &tier.xp)]);
        a.fonts["title16"].draw(cv, &label, r.x + 92, y + 3, if on { GOLD } else { PALE }, Some(EDGE), Align::Right, 1.0);
        if !on {
            ui.icon(cv, a, "glyph/прикован", r.x + 22, y + 4, 1, 0.8);
        }
        let mut x = x0;
        for key in &tier.open {
            let w = 26 + a.fonts["text16"].width(&unlock_name(key)) + 10;
            if x + w > x1 && x > x0 {
                x = x0;
                y += 26;
            }
            x += unlock_chip(ui, cv, a, key, x, y, on) + 6;
        }
        y += 34;
    }
    if ui.minor(cv, a, cls, "back", r.cx() - 60, r.y + r.h - 56, &t("unlocks.back"), true) {
        Some(Act::CloseOverlay)
    } else {
        None
    }
}

fn about(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class) -> Option<Act> {
    let r = Rect::new(170, 70, 620, 400);
    plate(ui, cv, a, cls, r);
    heading(cv, a, &t("about.title"), 480, r.y + 18, 24, cols(cls), Align::Center);
    para(cv, a, &t("about.body"), r.x + 34, r.y + 66, r.w - 68, INK);
    if ui.minor(cv, a, cls, "back", r.cx() - 60, r.y + r.h - 60, &t("about.back"), true) {
        Some(Act::CloseOverlay)
    } else {
        None
    }
}
