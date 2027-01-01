//! The lull after a boss on the screen (docs/DEFENSE.md, «Затишье»): over the field gone dark, the deeds of the night —
//! a card each, the shifts till dawn — and a deed's own page: the sortie (its event, the squad, its options, what came
//! of it), the scouting (two roads), the Foundry's workshop, the swarm's molt. The building shift and the night's
//! trader are the field and the trader's stall themselves.

use crate::assets::{Align, Assets};
use crate::defense::{Act, Live, Page, Panel};
use crate::gfx::Image;
use crate::text::{t, t_of, tf};
use crate::ui::{self, At, Key, Rect, Ui, EDGE, GOLD, INK, MUTED, PALE, RED};
use sim::defense::Shift;
use sim::run::{Class, EventOut, Find, Reward, Target};

fn ci(c: Class) -> usize {
    match c {
        Class::Foundry => 0,
        Class::Swarm => 1,
    }
}

fn cols(c: Class) -> ([u8; 3], [u8; 3]) {
    match c {
        Class::Foundry => ui::TITLE_F,
        Class::Swarm => ui::TITLE_S,
    }
}

fn accent(c: Class) -> [u8; 3] {
    match c {
        Class::Foundry => [240, 170, 90],
        Class::Swarm => [170, 220, 110],
    }
}

/// The evening: the field gone dark under the panel (from `top` down).
pub fn dusk(cv: &mut Image, top: i32) {
    let (x, y, w, h) = cv.all();
    cv.fill(x, y + top, w, h - top, [8, 12, 34, 214]);
}

/// A deed's word: `lull.<key>` — the workshop's and the rest's the class's own (the Foundry's workshop, the swarm's
/// molt).
pub fn deed_word(s: Shift, c: Class, tail: &str) -> String {
    let own = matches!(s, Shift::Workshop | Shift::Rest);
    let key = if own { format!("lull.{}.{}{tail}", s.key(), ci(c)) } else { format!("lull.{}{tail}", s.key()) };
    t(&key)
}

fn deed_icon(s: Shift, c: Class) -> &'static str {
    match (s, c) {
        (Shift::Build, _) => "glyph/стена",
        (Shift::Sortie, _) => "glyph/убийство",
        (Shift::Scout, _) => "glyph/дальность",
        (Shift::Workshop, Class::Foundry) => "glyph/модуль",
        (Shift::Workshop, Class::Swarm) => "glyph/личинка",
        (Shift::Night, _) => "glyph/выбор",
        (Shift::Rest, Class::Foundry) => "glyph/ремонт",
        (Shift::Rest, Class::Swarm) => "glyph/здоровье",
    }
}

/// Why a deed cannot be taken now.
fn why_not(l: &Live, s: Shift) -> String {
    let left = l.d.lull.as_ref().map_or(0, |x| x.left);
    if left == 0 {
        return t("lull.no.left");
    }
    match s {
        Shift::Sortie => t(&format!("lull.no.sortie.{}", ci(l.class()))),
        Shift::Scout => t("lull.no.scout"),
        Shift::Workshop => t(&format!("lull.no.workshop.{}", ci(l.class()))),
        _ => String::new(),
    }
}

/// The lull's panel over the dark field: the page open.
pub fn panel(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live) -> Option<Act> {
    l.d.lull.as_ref()?;
    ui.at(cv, At::Middle);
    let act = match l.page {
        Page::Deeds => deeds(ui, cv, a, l),
        Page::Sortie => sortie(ui, cv, a, l),
        Page::Scout => scout(ui, cv, a, l),
        Page::Workshop => match l.class() {
            Class::Foundry => crate::screens::workshop(ui, cv, a, &l.d.run, l.held),
            Class::Swarm => molt(ui, cv, a, l),
        },
    };
    ui.at(cv, At::Middle);
    act
}

/// A button on the sill: the page's way back (left), the dawn (right).
fn back(ui: &mut Ui, cv: &mut Image, a: &Assets, cls: Class, id: &str, label: &str) -> bool {
    crate::screens::on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, id, 14, 484, label, true))
}

// ---------------------------------------------------------------- the deeds

fn deeds(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live) -> Option<Act> {
    let d = &l.d;
    let lull = d.lull.as_ref()?;
    let cls = l.class();
    ui::heading(cv, a, &t("lull.title"), 480, 56, 24, cols(cls), Align::Center);
    let sub = if lull.left > 0 { tf("lull.sub", &[("n", &lull.left)]) } else { t("lull.sub.none") };
    ui::text(cv, a, &sub, 480, 88, accent(cls), Align::Center);
    // the shifts: a lamp each, lit while left
    let all = sim::data::defense().lull.shifts as i32;
    for i in 0..all {
        let x = 480 - all * 14 + i * 28 + 6;
        let lit = i < lull.left as i32;
        cv.fill(x - 1, 109, 18, 10, [0, 0, 0, 255]);
        cv.fill(x, 110, 16, 8, if lit { [255, 196, 90, 255] } else { [60, 54, 64, 255] });
    }
    let mut act = None;
    let (cw, ch, gap) = (282, 148, 14);
    let x0 = 480 - (3 * cw + 2 * gap) / 2;
    let font = &a.fonts["text16"];
    for (i, &s) in Shift::ALL.iter().enumerate() {
        let r = Rect::new(x0 + (i % 3) as i32 * (cw + gap), 128 + (i / 3) as i32 * (ch + gap) + ui.rise(i), cw, ch);
        let done = lull.has(s);
        let can = d.can_shift(s);
        // a deed done opens again where it has something to show
        let again = done && !matches!(s, Shift::Rest) && (s != Shift::Night || d.shop.is_some());
        let on = can || again;
        let state = if done { "hi" } else if can { "normal" } else { "locked" };
        let (over, _, hit) = ui.card(cv, a, cls, &format!("lull{i}"), r, state, on);
        ui.icon(cv, a, deed_icon(s, cls), r.x + 12, r.y + 12, 2, if on || done { 1.0 } else { 0.4 });
        a.fonts["title16"].draw(cv, &deed_word(s, cls, ""), r.x + 54, r.y + 18, if on || done { GOLD } else { PALE }, Some(EDGE), Align::Left, 1.0);
        a.fonts["title16"].draw(cv, &(i + 1).to_string(), r.x + r.w - 14, r.y + 12, if on { MUTED } else { PALE }, Some(EDGE), Align::Right, 1.0);
        let mut y = r.y + 52;
        for line in font.wrap(&deed_word(s, cls, ".l"), r.w - 28).into_iter().take(3) {
            font.draw(cv, &line, r.x + 14, y, if on || done { INK } else { MUTED }, Some(EDGE), Align::Left, 1.0);
            y += 19;
        }
        let state_line = if done {
            Some((if again { t("lull.done.open") } else { t("lull.done") }, [150, 210, 150]))
        } else if !can {
            Some((why_not(l, s), RED))
        } else {
            None
        };
        if let Some((s_line, c)) = state_line {
            font.draw(cv, &s_line, r.x + 14, r.y + r.h - 26, c, Some(EDGE), Align::Left, 1.0);
        }
        if over && can {
            ui.tooltip(vec![(deed_word(s, cls, ""), GOLD), (t("lull.takes"), MUTED)]);
        }
        if on && (hit || ui.key(Key::Digit(i as u8 + 1))) {
            act = Some(if done { Act::Open(s) } else { Act::Shift(s) });
        }
    }
    // the leader's growth still to choose; the field; the dawn
    if !d.growth.is_empty() {
        let label = t("lull.grow");
        if crate::screens::on_sill(ui, cv, At::BottomLeft, |ui, cv| ui.minor(cv, a, cls, "lull_grow", 230, 484, &label, true)) {
            act = Some(Act::Panel(Panel::Growth));
        }
    }
    if back(ui, cv, a, cls, "lull_field", &t("lull.field")) {
        act = Some(Act::Field);
    }
    let dawn = if lull.left > 0 { t("lull.dawn.early") } else { t("lull.dawn") };
    if crate::screens::on_sill(ui, cv, At::BottomRight, |ui, cv| ui.action(cv, a, cls, "lull_dawn", 652, 478, &dawn, true)) || ui.key(Key::Enter) {
        act = Some(Act::Dawn);
    }
    act
}

// ---------------------------------------------------------------- the sortie

/// What came of a sortie, in lines (each good or bad).
fn said(l: &Live, out: &EventOut) -> Vec<(String, bool)> {
    let c = ci(l.class());
    let mut v = vec![];
    if let Some(lucky) = out.lucky {
        v.push((t(if lucky { "lull.lucky" } else { "lull.unlucky" }), lucky));
    }
    for art in &out.got {
        v.push((tf("event.got", &[("name", &t(&format!("art.{}", art.key())))]), true));
    }
    for art in &out.woke {
        v.push((tf("rewards.awoke", &[("name", &t(&format!("art.{}", art.key())))]), true));
    }
    for b in &out.cursed {
        v.push((tf("event.cursed", &[("name", &t(&format!("burden.{}", b.key())))]), false));
    }
    if let Some(b) = out.cured {
        v.push((tf("event.cured", &[("name", &t(&format!("burden.{}", b.key())))]), true));
    }
    if out.hurt > 0 {
        v.push((tf(&format!("lull.hurt.{c}"), &[("n", &out.hurt)]), false));
    }
    if out.lost > 0 {
        v.push((tf(&format!("lull.lost.{c}"), &[("n", &out.lost)]), false));
    }
    for r in &out.rewards {
        match r {
            Reward::Find(_) => v.push((t("lull.find"), true)),
            Reward::Growth(_) => v.push((t("lull.growth"), true)),
        }
    }
    if v.is_empty() {
        v.push((t("event.done"), true));
    }
    v
}

fn sortie(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live) -> Option<Act> {
    let d = &l.d;
    let lull = d.lull.as_ref()?;
    let id = lull.sortie?;
    let ev = sim::data::events().get(id)?;
    let key = ev.key.as_str();
    let cls = l.class();
    let c = ci(cls);
    let mut act = None;
    let scene = Rect::new(30, 56, 290, 206);
    ui::plate(ui, cv, a, cls, scene);
    crate::screens::event_scene(ui, cv, a, key, cls, scene.inset(14));
    let x = 342;
    ui::heading(cv, a, &format!("{} · {}", t("lull.sortie"), t(&format!("event.{key}.title"))), x, 58, 24, cols(cls), Align::Left);
    let mut y = ui::para(cv, a, &t_of(&format!("event.{key}.body"), c), x, 94, 588, INK) + 10;
    let font = &a.fonts["text16"];
    match &lull.sortie_done {
        None => {
            // the squad, under the scene
            let sq = Rect::new(30, 270, 290, 196);
            ui::plate(ui, cv, a, cls, sq);
            let odds = d.sortie_odds(&l.squad, l.brood);
            let ok = d.squad_ok(&l.squad, l.brood);
            match cls {
                Class::Foundry => {
                    let head = tf("lull.squad.0", &[("n", &l.squad.len()), ("p", &odds)]);
                    font.draw(cv, &head, sq.x + 14, sq.y + 10, if ok { GOLD } else { MUTED }, Some(EDGE), Align::Left, 1.0);
                    let golems = d.squad_golems();
                    for (k, &m) in golems.iter().enumerate().take(6) {
                        let row = Rect::new(sq.x + 10, sq.y + 34 + k as i32 * 22, sq.w - 20, 21);
                        let inside = l.squad.contains(&m);
                        let (over, _) = ui.hot(&format!("sq{m}"), row);
                        cv.fill(row.x, row.y, row.w, row.h, if inside { [70, 46, 26, 230] } else if over { [40, 32, 30, 220] } else { [22, 18, 22, 200] });
                        cv.fill(row.x + 4, row.y + 5, 11, 11, [0, 0, 0, 255]);
                        if inside {
                            cv.fill(row.x + 6, row.y + 7, 7, 7, [255, 200, 90, 255]);
                        }
                        let mb = &d.run.army[m];
                        let n = d.run.army[..m].iter().filter(|x| x.t.name == mb.t.name).count() + 1;
                        let name = format!("{} {n}", crate::text::name(&mb.t.name));
                        font.draw(cv, &name, row.x + 22, row.y + 1, if inside { GOLD } else { INK }, Some(EDGE), Align::Left, 1.0);
                        if !mb.mods.is_empty() {
                            font.draw(cv, &tf("def.mods", &[("n", &mb.mods.len())]), row.x + row.w - 6, row.y + 1, MUTED, Some(EDGE), Align::Right, 1.0);
                        }
                        if ui.clicked(row) {
                            act = Some(Act::Squad(m));
                        }
                    }
                    if golems.len() > 6 {
                        font.draw(cv, &tf("army.more", &[("n", &(golems.len() - 6))]), sq.x + 14, sq.y + sq.h - 24, MUTED, Some(EDGE), Align::Left, 1.0);
                    }
                }
                Class::Swarm => {
                    let head = tf("lull.squad.1", &[("n", &d.brood_size(l.brood)), ("p", &odds)]);
                    font.draw(cv, &head, sq.x + 14, sq.y + 10, GOLD, Some(EDGE), Align::Left, 1.0);
                    for b in 1..=3u8 {
                        let row = Rect::new(sq.x + 10, sq.y + 36 + (b as i32 - 1) * 34, sq.w - 20, 30);
                        let on = l.brood == b;
                        let (over, _) = ui.hot(&format!("brood{b}"), row);
                        cv.fill(row.x, row.y, row.w, row.h, if on { [50, 70, 26, 230] } else if over { [34, 40, 28, 220] } else { [20, 22, 18, 200] });
                        let label = tf(&format!("lull.brood.{b}"), &[("n", &d.brood_size(b))]);
                        font.draw(cv, &label, row.x + 12, row.y + 6, if on { GOLD } else { INK }, Some(EDGE), Align::Left, 1.0);
                        if ui.clicked(row) {
                            act = Some(Act::Brood(b));
                        }
                    }
                    // the swarm's own way: what it has become decides it
                    let way = t(&format!("sortie.way.{}", d.sortie_way(&[])));
                    let mut cs = way.chars();
                    let way: String = cs.next().map(|f| f.to_lowercase().chain(cs).collect()).unwrap_or_default();
                    for (k, ln) in font.wrap(&tf("lull.way", &[("way", &way)]), sq.w - 28).into_iter().take(2).enumerate() {
                        font.draw(cv, &ln, sq.x + 14, sq.y + 146 + 19 * k as i32, MUTED, Some(EDGE), Align::Left, 1.0);
                    }
                }
            }
            if !ok {
                ui::text(cv, a, &t(&format!("lull.squad.need.{c}")), x, y, RED, Align::Left);
                y += 24;
            }
            // the options: the event's own, then the squad's way
            let opts = d.sortie_options(&l.squad, l.brood);
            let own = ev.options.len();
            for (o, fx) in opts.iter().enumerate() {
                let can = d.sortie_can(o, &l.squad, l.brood);
                let words = if o < own { t_of(&format!("event.{key}.{o}"), c) } else { t(&format!("sortie.way.{}", d.sortie_way(&l.squad))) };
                let line = crate::screens::fx_line(cls, fx);
                let lines = font.wrap(&line, 540);
                let h = 36 + 18 * lines.len() as i32;
                if y + h > 520 {
                    break;
                }
                let r = Rect::new(x, y, 588, h);
                let state = if !can { "locked" } else if o == own { "rare" } else { "normal" };
                let (_, _, hit) = ui.card(cv, a, cls, &format!("so{o}"), r, state, can);
                a.fonts["title16"].draw(cv, &format!("{}", o + 1), r.x + 16, r.y + 9, if can { GOLD } else { PALE }, Some(EDGE), Align::Left, 1.0);
                font.draw(cv, &words, r.x + 40, r.y + 8, if can { INK } else { MUTED }, Some(EDGE), Align::Left, 1.0);
                let fc = if !can { PALE } else if o == own { [255, 180, 110] } else { MUTED };
                for (k, ln) in lines.iter().enumerate() {
                    font.draw(cv, ln, r.x + 40, r.y + 27 + 18 * k as i32, fc, Some(EDGE), Align::Left, 1.0);
                }
                if can && (hit || ui.key(Key::Digit(o as u8 + 1))) {
                    act = Some(Act::Sortie(o));
                }
                y += h + 6;
            }
        }
        Some((_, out)) => {
            for (line, good) in said(l, out) {
                for w in font.wrap(&line, 588) {
                    ui::text(cv, a, &w, x, y, if good { GOLD } else { RED }, Align::Left);
                    y += 20;
                }
            }
            if !d.finds.is_empty() {
                if let Some(x2) = finds(ui, cv, a, l, x, y + 10) {
                    act = Some(x2);
                }
            }
        }
    }
    if back(ui, cv, a, cls, "lull_back", &t("lull.back")) {
        act = Some(Act::Page(Page::Deeds));
    }
    act
}

/// The finds to choose one of (a sortie's, the molt's), from `(x, y)`: a card each, and leaving them; a find with
/// several places to go asks where.
fn finds(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live, x: i32, y: i32) -> Option<Act> {
    let d = &l.d;
    let run = &d.run;
    let mut act = None;
    let (cw, gap) = (176, 12);
    let h = (520 - y - 34).clamp(150, 240);
    for (i, o) in d.finds.iter().enumerate() {
        let r = Rect::new(x + i as i32 * (cw + gap), y, cw, h);
        let (_, hit) = crate::screens::offer_card(ui, cv, a, run, &format!("lf{i}"), r, o, "normal", true);
        if hit {
            let targets = run.targets(o);
            act = Some(match (&o.find, targets.len()) {
                (Find::Module(_) | Find::Mutation(_), n) if n > 1 => Act::ChooseFind(i),
                _ => Act::TakeFind(i, targets.first().cloned()),
            });
        }
    }
    let skip = Rect::new(x, y + h + 6, 150, 26);
    let (over, k) = ui.hot("lf_skip", skip);
    cv.fill(skip.x, skip.y, skip.w, skip.h, [30, 24, 28, (200.0 + 40.0 * k) as u8]);
    a.fonts["text16"].draw(cv, &t("lull.skip"), skip.cx(), skip.y + 4, if over { GOLD } else { MUTED }, Some(EDGE), Align::Center, 1.0);
    if ui.clicked(skip) {
        act = Some(Act::TakeFind(usize::MAX, None));
    }
    // a find with several places to go: where
    if let Some(i) = l.taking {
        if let Some(o) = d.finds.get(i) {
            let targets = run.targets(o);
            let tr = Rect::new(300, 140, 360, 40 + targets.len() as i32 * 30);
            cv.fill(tr.x, tr.y, tr.w, tr.h, [10, 8, 12, 240]);
            cv.fill(tr.x, tr.y, tr.w, 2, [200, 150, 70, 255]);
            let head = t(if matches!(o.find, Find::Module(_)) { "target.module" } else { "target.mutation" });
            a.fonts["title16"].draw(cv, &head, tr.cx(), tr.y + 8, GOLD, Some(EDGE), Align::Center, 1.0);
            for (j, tg) in targets.iter().enumerate() {
                let row = Rect::new(tr.x + 10, tr.y + 34 + j as i32 * 30, tr.w - 20, 26);
                let name = match tg {
                    Target::Member(m) => {
                        let mb = &run.army[*m];
                        let n = run.army[..*m].iter().filter(|x| x.t.name == mb.t.name).count() + 1;
                        format!("{} {n} · {}", crate::text::name(&mb.t.name), tf("def.mods", &[("n", &mb.mods.len())]))
                    }
                    Target::Form(f) => f.clone(),
                };
                let (ov, _) = ui.hot(&format!("lf_tg{j}"), row);
                cv.fill(row.x, row.y, row.w, row.h, if ov { [60, 40, 28, 240] } else { [26, 20, 24, 220] });
                a.fonts["text16"].draw(cv, &name, row.x + 10, row.y + 4, if ov { GOLD } else { INK }, Some(EDGE), Align::Left, 1.0);
                if ui.clicked(row) {
                    act = Some(Act::TakeFind(i, Some(tg.clone())));
                }
            }
        }
    }
    act
}

// ---------------------------------------------------------------- the scouting

fn scout(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live) -> Option<Act> {
    let d = &l.d;
    let lull = d.lull.as_ref()?;
    let cls = l.class();
    ui::heading(cv, a, &t("lull.scout"), 480, 56, 24, cols(cls), Align::Center);
    ui::text(cv, a, &t("scout.sub"), 480, 88, accent(cls), Align::Center);
    let mut act = None;
    let font = &a.fonts["text16"];
    let rich = sim::data::defense().lull.rich;
    for (i, road) in lull.roads.iter().enumerate() {
        let r = Rect::new(480 - 380 + i as i32 * 392, 118 + ui.rise(i), 368, 330);
        let chosen = lull.road == i;
        let (over, _, hit) = ui.card(cv, a, cls, &format!("road{i}"), r, if chosen { "hi" } else { "normal" }, true);
        let label = t(if road.rich { "scout.away" } else { "scout.planned" });
        font.draw(cv, &label, r.cx(), r.y + 14, if chosen { GOLD } else { MUTED }, Some(EDGE), Align::Center, 1.0);
        ui::heading(cv, a, &t(&format!("faction.{}", road.faction)), r.cx(), r.y + 38, 24, cols(cls), Align::Center);
        let mut y = r.y + 84;
        let sky = if road.weather == sim::model::Weather::Clear { t("scout.clear") } else { t(&format!("weather.{}", road.weather.key())) };
        font.draw(cv, &tf("scout.sky", &[("w", &sky)]), r.x + 18, y, [170, 190, 240], Some(EDGE), Align::Left, 1.0);
        y += 20;
        if road.weather != sim::model::Weather::Clear {
            for ln in font.wrap(&t(&format!("weather.{}.l", road.weather.key())), r.w - 36).into_iter().take(3) {
                font.draw(cv, &ln, r.x + 18, y, MUTED, Some(EDGE), Align::Left, 1.0);
                y += 18;
            }
        }
        y += 8;
        let pay = if road.rich { tf("scout.rich", &[("n", &rich)]) } else { t("scout.plain") };
        font.draw(cv, &pay, r.x + 18, y, if road.rich { GOLD } else { INK }, Some(EDGE), Align::Left, 1.0);
        y += 28;
        for ln in font.wrap(&t(&format!("faction.{}.weak", road.faction)), r.w - 36).into_iter().take(5) {
            font.draw(cv, &ln, r.x + 18, y, [150, 210, 150], Some(EDGE), Align::Left, 1.0);
            y += 18;
        }
        if over {
            ui.tooltip(vec![(t(&format!("faction.{}", road.faction)), GOLD), (t(&format!("faction.{}.strong", road.faction)), RED), (t(&format!("faction.{}.weak", road.faction)), [150, 210, 150])]);
        }
        if hit || ui.key(Key::Digit(i as u8 + 1)) {
            act = Some(Act::Road(i));
        }
        // a right click: who walks that road — the faction's fighters, the most common first, its boss last
        if ui.rclicked(r) {
            act = Some(Act::Look(t(&format!("faction.{}", road.faction)), road_sheet(&road.faction), 0));
        }
    }
    if back(ui, cv, a, cls, "lull_back", &t("lull.back")) || ui.key(Key::Enter) {
        act = Some(Act::Page(Page::Deeds));
    }
    act
}

/// A faction's fighters as a roster: the most common first, the boss and his guard last.
pub fn road_sheet(faction: &str) -> Vec<crate::screens::SheetItem> {
    let Some(f) = sim::data::faction(faction) else { return vec![] };
    let mut units = f.units.clone();
    units.sort_by_key(|(k, w)| (std::cmp::Reverse(*w), k.clone()));
    let mut keys: Vec<&str> = units.iter().map(|(k, _)| k.as_str()).collect();
    keys.push(f.boss.as_str());
    for e in &f.escort {
        if !keys.contains(&e.as_str()) {
            keys.push(e.as_str());
        }
    }
    keys.into_iter().map(|k| crate::screens::SheetItem::of(&sim::data::unit(k), 1, true)).collect()
}

// ---------------------------------------------------------------- the molt

fn molt(ui: &mut Ui, cv: &mut Image, a: &Assets, l: &Live) -> Option<Act> {
    let d = &l.d;
    let lull = d.lull.as_ref()?;
    let cls = l.class();
    let run = &d.run;
    ui::heading(cv, a, &deed_word(Shift::Workshop, cls, ""), 480, 56, 24, cols(cls), Align::Center);
    ui::text(cv, a, &t("molt.sub"), 480, 88, accent(cls), Align::Center);
    let mut act = None;
    let font = &a.fonts["text16"];
    // the mutations: one digested, its biomass back
    let side = Rect::new(30, 116, 300, 360);
    ui::plate(ui, cv, a, cls, side);
    a.fonts["title16"].draw(cv, &t("molt.digest"), side.x + 14, side.y + 12, GOLD, Some(EDGE), Align::Left, 1.0);
    let note = if lull.digested { t("molt.digested") } else { t("molt.digest.l") };
    font.draw(cv, &note, side.x + 14, side.y + 34, MUTED, Some(EDGE), Align::Left, 1.0);
    for (k, (key, lv)) in run.mutations.iter().enumerate().take(9) {
        let row = Rect::new(side.x + 10, side.y + 62 + k as i32 * 32, side.w - 20, 28);
        let back = (*lv as i32 + i32::from(run.graft_on(key).is_some())) * sim::run::DIGEST;
        let on = !lull.digested;
        let (over, _) = ui.hot(&format!("mt{k}"), row);
        cv.fill(row.x, row.y, row.w, row.h, if on && over { [50, 62, 30, 236] } else { [22, 24, 20, 210] });
        let name = format!("{} {}", t(&format!("find.{key}")), crate::screens::roman(*lv));
        font.draw(cv, &name, row.x + 10, row.y + 5, if on { INK } else { MUTED }, Some(EDGE), Align::Left, 1.0);
        font.draw(cv, &format!("+{back}"), row.x + row.w - 10, row.y + 5, if on { GOLD } else { PALE }, Some(EDGE), Align::Right, 1.0);
        if over {
            ui.tooltip(vec![(t(&format!("find.{key}")), GOLD), (t(&format!("find.{key}.l")), INK)]);
        }
        if on && ui.clicked(row) {
            act = Some(Act::Digest(key.clone()));
        }
    }
    if run.mutations.is_empty() {
        font.draw(cv, &t("molt.none"), side.x + 14, side.y + 66, PALE, Some(EDGE), Align::Left, 1.0);
    }
    // three of the leader's pool: one taken
    a.fonts["title16"].draw(cv, &t("molt.take"), 352, 120, GOLD, Some(EDGE), Align::Left, 1.0);
    if d.finds.is_empty() {
        font.draw(cv, &t("molt.taken"), 352, 146, MUTED, Some(EDGE), Align::Left, 1.0);
    } else if let Some(x) = finds(ui, cv, a, l, 352, 146) {
        act = Some(x);
    }
    if back(ui, cv, a, cls, "lull_back", &t("lull.back")) {
        act = Some(Act::Page(Page::Deeds));
    }
    act
}
