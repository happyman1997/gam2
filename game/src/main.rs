// A shipped Windows build opens as a game, without a console window beside it (a debug build keeps its console).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! gam2: the game — the menu, the class and the leader, the map of the frontiers, the endless defense of the base
//! against the waves with its lulls, sorties, trader and growth (game.rs, screens.rs, defense.rs; the defense itself
//! is sim::defense) — drawn with the game's pixel art at 960×540, scaled by a whole factor. The tech demo's battle (the Inventor's start against the Devourer's) stays for
//! the tools below.
//!
//!   cargo run -p game --release                       the game, full screen (Esc pause, F11 or Alt+Enter a window;
//!                                                     in battle Space pause, Tab speed, End to the end, C camera)
//!   cargo run -p game --release -- --screens dir      every screen to a PNG (1920×1080), no window needed
//!   cargo run -p game --release -- --shot 120 a.png   frame 120 of the demo battle to a PNG (×2)
//!   cargo run -p game --release -- --strip out.png    a strip of frames across the demo battle, for a look
//!   cargo run -p game --release -- --frames dir 2     every 2nd frame of the demo battle to dir/0000.png…
//!   cargo run -p game --release -- --cues cues.json   the demo battle's sounds with their frames
//!   cargo run -p game --release -- --video sound.json 184 142 | ffmpeg -f rawvideo -pix_fmt rgb24 -s 1920x1080 -r 60 -i - …
//!                                                     battles 184 and 142 as a 60 fps video with a camera (see video.rs)

mod assets;
mod camera;
mod defense;
mod game;
mod lull;
#[cfg(feature = "audio")]
mod audio;
mod gfx;
mod playback;
mod render;
mod screens;
mod shots;
mod text;
mod ui;
mod video;
#[cfg(feature = "window")]
mod window;

use std::path::Path;

pub struct Demo {
    pub assets: assets::Assets,
    pub rec: playback::Record,
    pub sparks: (Vec<playback::Number>, Vec<playback::Effect>),
    pub cues: Vec<playback::Cue>,
    pub view: render::View,
    #[cfg(feature = "audio")]
    pub audio: Option<audio::Audio>,
}

impl Demo {
    pub fn new(seed: u64) -> Result<Self, String> {
        let assets = assets::Assets::load()?;
        let rec = playback::record(seed);
        let sparks = rec.sparks();
        let cues = rec.cues();
        Ok(Demo {
            assets,
            rec,
            sparks,
            cues,
            view: render::View { frame: 0.0, speed: 1, paused: false, hover: None, end: None, place: None, picked: None, fresh: vec![] },
            #[cfg(feature = "audio")]
            audio: None,
        })
    }

    pub fn restart(&mut self, seed: u64) {
        self.load(playback::record(seed));
    }

    /// A battle to play back from its start.
    pub fn load(&mut self, rec: playback::Record) {
        self.rec = rec;
        self.sparks = self.rec.sparks();
        self.cues = self.rec.cues();
        self.view.frame = 0.0;
        self.view.paused = false;
    }

    /// One tick of 1/24 s; the sounds whose moment it passed are played (at most a few a tick, and one of a kind,
    /// so a fast-forwarded swarm stays a sound and not a wall of noise).
    pub fn tick(&mut self) {
        if self.view.paused {
            return;
        }
        let before = self.view.frame as i32;
        self.view.frame = (self.view.frame + self.view.speed as f32).min((self.rec.frames() + 24) as f32);
        let now = self.view.frame as i32;
        #[cfg(feature = "audio")]
        if let Some(a) = &mut self.audio {
            let swarm_alive = self.rec.units.iter().enumerate().any(|(i, u)| !u.machine && self.rec.state_at(i, now).alive);
            a.bed(swarm_alive && now < self.rec.frames());
            let mut played: Vec<&str> = vec![];
            for c in self.cues.iter().filter(|c| c.frame > before && c.frame <= now) {
                if played.contains(&c.name) || played.len() >= 4 {
                    continue;
                }
                a.play(c.name, c.gain, c.x);
                played.push(c.name);
            }
        }
        #[cfg(not(feature = "audio"))]
        let _ = (before, now);
    }

    /// A sound of the interface (a button, a key).
    pub fn ui_sound(&mut self, _name: &str) {
        #[cfg(feature = "audio")]
        if let Some(a) = &mut self.audio {
            a.play_ui(_name);
        }
    }

    pub fn draw(&self, cv: &mut gfx::Image) {
        render::draw(cv, &self.assets, &self.rec, &self.sparks, &self.view);
    }
}

/// A fatal error, said where the player sees it: a shipped Windows build has no console, so a message box too —
/// not a game that silently does not open.
pub fn fatal(msg: &str) -> ! {
    eprintln!("{msg}");
    message_box(msg);
    std::process::exit(1);
}

#[cfg(windows)]
fn message_box(text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut std::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (t, c) = (wide(text), wide("gam2"));
    // SAFETY: both strings are NUL-terminated UTF-16 that outlive the call; no owner window. 0x10: the error icon.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), 0x10);
    }
}

#[cfg(not(windows))]
fn message_box(_text: &str) {}

fn scaled(cv: &gfx::Image, k: i32) -> gfx::Image {
    let mut out = gfx::Image::new(cv.w * k, cv.h * k);
    for y in 0..out.h {
        for x in 0..out.w {
            out.px[(y * out.w + x) as usize] = cv.get(x / k, y / k);
        }
    }
    out
}

fn main() {
    // a panic in a build without a console: the player gets its text in a box, to send to us
    #[cfg(all(windows, not(debug_assertions)))]
    std::panic::set_hook(Box::new(|info| message_box(&format!("Игра упала с ошибкой:\n\n{info}"))));
    let args: Vec<String> = std::env::args().collect();
    let seed = args.iter().position(|a| a == "--seed").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok()).unwrap_or(184);
    let mut demo = match Demo::new(seed) {
        Ok(d) => d,
        Err(e) => fatal(&format!("Не загрузились ресурсы игры (папка assets рядом с game.exe):\n{e}")),
    };
    if let Some(i) = args.iter().position(|a| a == "--shot") {
        let f: f32 = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let path = args.get(i + 2).cloned().unwrap_or_else(|| "shot.png".into());
        demo.view.frame = if f < 0.0 { (demo.rec.frames() + 24) as f32 } else { f };
        let mut cv = gfx::Image::new(render::W, render::H);
        demo.draw(&mut cv);
        scaled(&cv, 2).save(Path::new(&path)).expect("save");
        println!("{path}: frame {} of {}, rounds {}, winner {:?}", demo.view.frame, demo.rec.frames(), demo.rec.rounds.len(), demo.rec.outcome.winner);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--strip") {
        let path = args.get(i + 1).cloned().unwrap_or_else(|| "strip.png".into());
        let total = demo.rec.frames() + 24;
        let picks: Vec<i32> = (0..6).map(|k| k * (total - 1) / 5).collect();
        let mut strip = gfx::Image::new(render::W * 2, render::H * 3);
        for (n, &fr) in picks.iter().enumerate() {
            demo.view.frame = fr as f32;
            let mut cv = gfx::Image::new(render::W, render::H);
            demo.draw(&mut cv);
            strip.blit(&cv, (n as i32 % 2) * render::W, (n as i32 / 2) * render::H, false, 1.0);
        }
        strip.save(Path::new(&path)).expect("save");
        println!("{path}: frames {picks:?}, rounds {}, winner {:?}", demo.rec.rounds.len(), demo.rec.outcome.winner);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--cues") {
        // the battle's sounds with their frames (24 fps), as JSON — to mix a soundtrack for a video
        let path = args.get(i + 1).cloned().unwrap_or_else(|| "cues.json".into());
        let v: Vec<serde_json::Value> = demo.cues.iter().map(|c| serde_json::json!({"frame": c.frame, "name": c.name, "gain": c.gain, "x": c.x})).collect();
        std::fs::write(&path, serde_json::to_string(&v).unwrap()).expect("write");
        println!("{path}: {} cues", v.len());
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--video") {
        let path = args.get(i + 1).cloned().unwrap_or_else(|| "sound.json".into());
        let seeds: Vec<u64> = args[i + 2..].iter().map_while(|s| s.parse().ok()).collect();
        video::run(&mut demo, if seeds.is_empty() { &[184, 142] } else { &seeds }, &path);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--leaders") {
        // each leader's own thing in a battle, at its moment (shots.rs)
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| "screens".into());
        shots::leaders(demo, &dir);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--defense") {
        // the defense's screen, each class, to PNGs (shots.rs), at the window's size if asked: 3440x1440
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| "screens".into());
        if let Some((w, h)) = args.get(i + 2).and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
            shots::size(w, h);
        }
        shots::defense(demo, &dir);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--screens") {
        // every screen of the game to a PNG (shots.rs)
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| "screens".into());
        // and the window's size, if asked: 2560x1440
        if let Some((w, h)) = args.get(i + 2).and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
            shots::size(w, h);
        }
        shots::run(demo, &dir);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--frames") {
        // every `step`-th frame of the whole battle at ×1, for a GIF
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| "frames".into());
        let step: i32 = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(2);
        std::fs::create_dir_all(&dir).expect("dir");
        let total = demo.rec.frames() + 24;
        let mut n = 0;
        for fr in (0..total).step_by(step as usize) {
            demo.view.frame = fr as f32;
            let mut cv = gfx::Image::new(render::W, render::H);
            demo.draw(&mut cv);
            cv.save(&Path::new(&dir).join(format!("{n:04}.png"))).expect("save");
            n += 1;
        }
        println!("{dir}: {n} frames");
        return;
    }
    #[cfg(feature = "window")]
    window::run(demo);
    #[cfg(not(feature = "window"))]
    eprintln!("собрано без окна: --shot N file.png или --strip file.png");
}

/// A test that keeps its settings and saves under a folder of its own: the folder is its thread's (`game::data_dir`),
/// for as long as the guard lives. It was the process's APPDATA, which one test set under another's feet (a hint read
/// was kept where the other looked for nothing), and then under a lock the four longest tests took turns on — 54 s of
/// the game's tests, where they now run side by side.
#[cfg(test)]
pub(crate) fn appdata(dir: &std::path::Path) -> game::DataDirGuard {
    game::DataDirGuard::set(dir)
}

#[cfg(test)]
mod tests {
    use crate::{camera, gfx, playback, render};
    use sim::data;

    /// Every start army against every other on a few seeds: the playback, its sounds and numbers, the camera and
    /// the drawing of a spread of frames go through without a panic.
    #[test]
    fn battles_play_back() {
        // GAME_FUZZ=N plays N seeds of every pair and draws every 3rd frame (slow; for a hunt, not for CI)
        let deep: u64 = std::env::var("GAME_FUZZ").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        let assets = crate::assets::Assets::load().expect("assets");
        let armies = [
            data::start_otets(), data::start_izobretatel(), data::start_manyak(), data::start_zodchiy(),
            data::start_matka(), data::start_razum(), data::start_pozhiratel(), data::start_kukushka(),
        ];
        let fr = camera::Frame::fit(1366, 768).over(render::FW, render::FH);
        for (i, a) in armies.iter().enumerate() {
            for (j, b) in armies.iter().enumerate() {
                for seed in 0..deep.max(2) {
                    let rec = playback::record_of(seed * 1000 + (i * 8 + j) as u64, a, b);
                    let sparks = rec.sparks();
                    let _ = rec.cues();
                    let total = rec.frames() + 24;
                    let mut cv = gfx::Image::new(render::W, render::H);
                    let mut view = render::View { frame: 0.0, speed: 1, paused: false, hover: None, end: None, place: None, picked: None, fresh: vec![] };
                    let n = if deep > 0 { total / 3 } else { 16 };
                    for k in 0..n {
                        let f = k as f32 * total as f32 / n as f32 + 0.37;
                        view.frame = f;
                        render::draw(&mut cv, &assets, &rec, &sparks, &view);
                        let _ = camera::target(&rec, f.min((rec.frames() - 1) as f32), &fr);
                    }
                }
            }
        }
    }

    /// Each faction of the world sounds its own (its blows, its dead, its omen as the battle begins), against the
    /// golems and against the swarm alike; and every sound a battle names is in the sound set.
    #[test]
    fn the_world_has_its_voices() {
        let sfx: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(crate::assets::dir().join("sfx/sfx.json")).unwrap()).unwrap();
        // (faction, its blow and omen, its dying: one of them at least)
        for (key, want, dying) in [("order", ["steel", "chime"], &["man_down"][..]), ("graveyard", ["bones", "wail"], &["undead_down"][..]),
                                   ("thicket", ["growl", "howl"], &["beast_down", "caw"][..])] {
            let f = data::faction(key).unwrap();
            let army: Vec<_> = f.units.iter().flat_map(|(k, n)| std::iter::repeat_n(data::unit(k), *n as usize * 2)).collect();
            for (start, golems) in [(data::start_otets(), true), (data::start_matka(), false)] {
                let mut heard = std::collections::BTreeSet::new();
                for seed in 0..3 {
                    let rec = playback::record_of(seed, &start, &army);
                    let cues = rec.cues();
                    for c in &cues {
                        assert!(sfx.get(c.name).is_some(), "no sound {}", c.name);
                        heard.insert(c.name);
                    }
                    // the end is heard from the player's side, the left
                    let won = rec.outcome.winner == Some(0);
                    assert_eq!(cues.last().map(|c| c.name), Some(if won { "win" } else { "lose" }));
                }
                for w in want {
                    assert!(heard.contains(w), "{key}: no {w} in {heard:?}");
                }
                assert!(dying.iter().any(|d| heard.contains(d)), "{key}: none of {dying:?} in {heard:?}");
                // against golems nobody of the swarm is on the field: no death of theirs may sound like one
                assert!(!golems || !heard.contains("squish") && !heard.contains("bite"), "{key} sounds as the swarm does: {heard:?}");
            }
        }
    }
}

#[cfg(test)]
mod flow {
    use crate::game::{Game, Screen};
    use crate::screens::Act;
    use crate::{gfx, render};
    use sim::run::Class;

    fn settle(g: &mut Game) {
        for _ in 0..12 {
            g.step_fade(0.05);
        }
    }

    fn frame(g: &mut Game) {
        frame_at(g, render::W, render::H);
    }

    /// A frame on an interface canvas of cw×ch (a bigger screen's).
    fn frame_at(g: &mut Game, cw: i32, ch: i32) {
        let mut field = if g.on_field() { gfx::Image::new(render::FW, render::FH) } else { gfx::Image::new(cw, ch) };
        let mut hud = gfx::Image::clear(cw, ch);
        if g.on_field() {
            let d = &g.demo;
            render::draw_field(&mut field, &d.assets, &d.rec, &d.sparks, &d.view);
        } else {
            g.draw_bg(&mut field);
        }
        g.draw_ui(&mut hud);
        g.ui.end(0.05);
    }

    /// The canvas grows to the screen's proportions at a whole factor (STEAM.md): 1440p — 1280×720 at ×2, 16:10 —
    /// 960×600, 21:9 — 1720×720; the battlefield widens round the battle. On a grown canvas the screens draw (a
    /// monkey at 21:9 and 16:10), the bars reach the edges and what stands at an edge answers the mouse there.
    #[test]
    fn the_canvas_grows_with_the_screen() {
        use crate::camera::Frame;
        for (w, h, s, cw, ch) in [(1920, 1080, 2, 960, 540), (3840, 2160, 4, 960, 540), (2560, 1440, 2, 1280, 720), (1920, 1200, 2, 960, 600), (2560, 1600, 2, 1280, 800), (3440, 1440, 2, 1720, 720), (1366, 768, 1, 1366, 768)] {
            let fr = Frame::fit(w, h);
            assert_eq!((fr.hud_scale, fr.cw, fr.ch), (s, cw, ch), "{w}×{h}");
            assert_eq!((fr.fw, fr.fh), (cw, ch), "{w}×{h}: the background as big as the canvas");
            assert!(fr.hud_x0 >= 0 && fr.hud_y0 >= 0 && fr.hud_x0 < s && fr.hud_y0 < s, "{w}×{h}: the canvas fills the output");
        }
        // a smaller interface (the settings): the canvas grows the more
        assert_eq!((Frame::scaled(1920, 1080, 1).cw, Frame::scaled(1920, 1080, 1).ch), (1920, 1080));
        // the field: 21:9 wider, 16:10 taller, the battle in the middle
        let f = Frame::fit(3440, 1440).over(render::FW, render::FH);
        assert_eq!((f.fw, f.fh, f.fx0, f.fy0), (2580, 1080, 330, 0));
        let f = Frame::fit(1920, 1200).over(render::FW, render::FH);
        assert_eq!((f.fw, f.fh, f.fx0, f.fy0), (1920, 1200, 0, 60));
        assert_eq!(Frame::fit(1920, 1080).over(render::FW, render::FH).fw, render::FW);

        let tmp = std::env::temp_dir().join(format!("gam2-wide-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut g = Game::new(crate::Demo::new(184).unwrap());
        g.settings.hints = false;
        g.apply(Act::StartDefense(Class::Foundry, 1));
        g.pending_def = Some((Class::Foundry, 1, 3));
        settle(&mut g);
        let (cw, ch) = (1720, 720);
        let click = |g: &mut Game, x: i32, y: i32| {
            g.ui.mouse_at(x, y);
            frame_at(g, cw, ch);
            g.ui.mouse_down();
            g.ui.mouse_up();
            frame_at(g, cw, ch);
        };
        frame_at(&mut g, cw, ch);
        // the first building's card stands at the bar's left end: (10, 446) of the layout pressed to the bottom-left
        // corner
        click(&mut g, 10 + 28, ch - render::H + 446 + 40);
        assert!(g.live.as_deref().unwrap().placing.is_some(), "the building's card at the canvas's left edge did not answer");
        g.live.as_deref_mut().unwrap().placing = None;
        // the middle of the layout where the middle of the canvas is: the pause's «resume»
        g.key(crate::ui::Key::Esc);
        frame_at(&mut g, cw, ch);
        assert!(matches!(g.overlays.last(), Some(crate::game::Overlay::Pause)));
        for _ in 0..10 {
            frame_at(&mut g, cw, ch);
        }
        click(&mut g, (cw - render::W) / 2 + 450, (ch - render::H) / 2 + 162);
        assert!(g.overlays.is_empty(), "the pause's button in the middle of the canvas did not answer");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A monkey on a grown canvas: 400 random clicks and keys, every frame drawn at that size. One test a canvas, so
    /// the three run side by side (together they were the game's longest test, 28 s).
    fn monkey_on(cw: i32, ch: i32) {
        let tmp = std::env::temp_dir().join(format!("gam2-wide-{cw}-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut x: u64 = 0x2545_F491_4F6C_DD1D;
        let mut rnd = move |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n.max(1)
        };
        {
            let mut g = Game::new(crate::Demo::new(184).unwrap());
            for _ in 0..400 {
                match rnd(10) {
                    0..=6 => {
                        g.ui.mouse_at(rnd(cw as u64) as i32, rnd(ch as u64) as i32);
                        frame_at(&mut g, cw, ch);
                        g.ui.mouse_down();
                        g.ui.mouse_up();
                    }
                    7 => g.key(crate::ui::Key::Enter),
                    8 => g.key(crate::ui::Key::Esc),
                    _ => g.ui.alt = !g.ui.alt,
                }
                if matches!(g.screen, Screen::Defense) {
                    for _ in 0..rnd(6) {
                        g.tick();
                    }
                }
                g.step_fade(0.05);
                frame_at(&mut g, cw, ch);
                g.quit = false;
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_monkey_on_21_9() {
        monkey_on(1720, 720);
    }

    #[test]
    fn a_monkey_on_16_10() {
        monkey_on(960, 600);
    }

    #[test]
    fn a_monkey_on_1440p() {
        monkey_on(1280, 720);
    }

    /// A monkey at the keyboard and the mouse: random clicks all over the screen, random keys, battles wound to their
    /// end now and then — thousands of frames from the menu on, every screen drawn. Nothing may panic, and the game
    /// must keep moving (`GAME_MONKEY=N` runs N monkeys, each a few thousand frames).
    #[test]
    #[ignore]
    fn monkey() {
        use crate::ui::Key;
        let tmp = std::env::temp_dir().join(format!("gam2-monkey-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let runs: u64 = std::env::var("GAME_MONKEY").ok().and_then(|s| s.parse().ok()).unwrap_or(2);
        let keys = [
            Key::Enter,
            Key::Space,
            Key::Tab,
            Key::End,
            Key::R,
            Key::C,
            Key::Digit(1),
            Key::Digit(2),
            Key::Digit(3),
            Key::Digit(4),
            Key::ZoomIn,
            Key::ZoomOut,
            Key::Help,
        ];
        for seed in 0..runs {
            let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut rnd = move |n: u64| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x % n.max(1)
            };
            let mut g = Game::new(crate::Demo::new(184).unwrap());
            // every other monkey with the first-time hints on
            if seed % 2 == 1 {
                g.settings.hints = true;
                g.settings.hints_seen = 0;
            }
            let mut screens = std::collections::BTreeMap::new();
            let mut last_run = None;
            for _ in 0..3000 {
                if let Some(r) = g.the_run() {
                    if last_run != Some(r.seed) {
                        last_run = Some(r.seed);
                        eprintln!("monkey {seed}: a defense of {:?}, leader {}, seed {}", r.class, r.leader, r.seed);
                    }
                }
                *screens.entry(format!("{:?}", std::mem::discriminant(&g.screen))).or_insert(0) += 1;
                match rnd(100) {
                    0..=69 => {
                        g.ui.mouse_at(rnd(960) as i32, rnd(540) as i32);
                        // the battlefield's point under it (the defense builds and picks by it)
                        g.field_mouse = Some((rnd(1920) as f32, rnd(1080) as f32));
                        frame(&mut g);
                        g.ui.mouse_down();
                        g.ui.mouse_up();
                    }
                    70..=79 => g.key(keys[rnd(keys.len() as u64) as usize]),
                    80..=83 => g.key(Key::Esc),
                    // the right button (a look closer), Alt, the wheel
                    84..=88 => {
                        g.ui.mouse_at(rnd(960) as i32, rnd(540) as i32);
                        frame(&mut g);
                        g.ui.rmouse_down();
                        g.ui.rmouse_up();
                    }
                    89..=90 => g.ui.alt = !g.ui.alt,
                    91..=92 => g.ui.wheel = rnd(5) as i32 - 2,
                    _ => {
                        g.ui.mouse_at(rnd(960) as i32, rnd(540) as i32);
                    }
                }
                // the defense goes on by its ticks: a few at a time, now and then many (a wave, the core's fall)
                if matches!(g.screen, Screen::Defense) {
                    for _ in 0..if rnd(20) == 0 { 400 } else { rnd(6) } {
                        g.tick();
                    }
                }
                g.step_fade(0.05);
                frame(&mut g);
                if g.quit {
                    g.quit = false;
                }
            }
            eprintln!("monkey {seed}: {} screens, {:?}", screens.len(), screens);
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// What the defenses open: a profile at the start shuts the leaders of the later steps (not to be chosen, by the
    /// mouse or the keys); a defense takes the level of Heat chosen and the shut keys with it; a held one gives its
    /// experience, opens what it reaches and the next level of Heat; the overlay of the unlocks shows and closes.
    #[test]
    fn the_unlocks_and_the_heat() {
        use crate::game::{Overlay, Profile};
        use crate::ui::Key;
        let tmp = std::env::temp_dir().join(format!("gam2-unlocks-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut g = Game::new(crate::Demo::new(184).unwrap());
        g.profile = Profile::default();
        let shut = g.profile.locked();
        assert!(shut.iter().any(|k| k == "manyak"), "the Maniac is open at the start");
        // the Maniac (third) by a click and by its key: not chosen
        g.screen = Screen::Leaders { class: Class::Foundry, chosen: 2 };
        frame(&mut g);
        assert!(matches!(g.screen, Screen::Leaders { chosen, .. } if chosen != 2), "a shut leader stays chosen");
        g.ui.keys.push(Key::Digit(3));
        frame(&mut g);
        assert!(matches!(g.screen, Screen::Leaders { chosen, .. } if chosen != 2), "a shut leader chosen by its key");
        // no Heat open yet: the selector does nothing
        g.apply(Act::Heat(1));
        assert_eq!(g.profile.heat[0], 0);
        g.profile.heat_open[0] = 2;
        g.apply(Act::Heat(1));
        g.apply(Act::Heat(1));
        g.apply(Act::Heat(1));
        assert_eq!(g.profile.heat[0], 2, "Heat past what is open");
        frame(&mut g);
        g.apply(Act::Heat(-1));
        assert_eq!(g.profile.heat[0], 1);
        g.apply(Act::StartDefense(Class::Foundry, 1));
        g.pending_def = Some((Class::Foundry, 1, 5));
        settle(&mut g);
        let r = g.the_run().unwrap();
        assert_eq!(r.heat, 1);
        assert_eq!(r.locked, shut);
        // a held defense (Сход broken, 15 waves): its experience, what it opened, the next level of Heat (above the highest
        // open, 2? no — it went at 1)
        g.live.as_deref_mut().unwrap().d_mut().broken = 15;
        g.live.as_deref_mut().unwrap().d_mut().won = true;
        g.finish_defense();
        settle(&mut g);
        assert!(matches!(g.screen, Screen::End));
        let e = g.ending.clone().expect("no ending");
        let u = sim::data::unlocks();
        assert_eq!(e.xp, u.xp.battle * 15 + u.xp.boss * 3 + u.xp.win + u.xp.heat);
        assert_eq!(g.profile.xp, e.xp);
        assert!(e.opened.iter().any(|k| k == "manyak"), "{:?}", e.opened);
        assert_eq!(e.heat_up, None, "a win below the highest level opened the next");
        frame(&mut g);
        // the unlocks from the end screen, then closed
        g.apply(Act::Unlocks);
        assert!(matches!(g.overlays.last(), Some(Overlay::Unlocks)));
        frame(&mut g);
        g.apply(Act::CloseOverlay);
        assert!(g.overlays.is_empty());
        // a win at the highest level opens the next
        g.apply(Act::ToMenu);
        settle(&mut g);
        g.profile.heat[0] = 2;
        g.apply(Act::StartDefense(Class::Foundry, 0));
        g.pending_def = Some((Class::Foundry, 0, 5));
        settle(&mut g);
        assert_eq!(g.the_run().unwrap().heat, 2);
        g.live.as_deref_mut().unwrap().d_mut().broken = 15;
        g.live.as_deref_mut().unwrap().d_mut().won = true;
        g.finish_defense();
        settle(&mut g);
        assert_eq!(g.ending.as_ref().unwrap().heat_up, Some(3));
        assert_eq!(g.profile.heat_open, [3, 0]);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A defense put away and taken up again: fought over without a picture, it comes to the same place (the same
    /// round, waves, money, buildings, every body where it was and as hurt); from the menu, «Продолжить» goes through
    /// the waiting screen to the picture, stopped; given up, the defense is forgotten.
    #[test]
    fn a_defense_is_put_away_and_taken_up() {
        use crate::defense::{Live, Panel};
        use sim::defense::Defense;
        let print = |d: &Defense| {
            format!("{} {} {} {} {} {:?}", d.bt.round, d.broken, d.wave, d.run.money, d.buildings.len(), d.bt.units.iter().map(|u| (u.x, u.y, u.hp, u.alive)).collect::<Vec<_>>())
        };
        for cls in [Class::Swarm, Class::Foundry] {
            let mut g = Game::new(crate::Demo::new(184).unwrap());
            g.settings.hints = false;
            frame(&mut g);
            g.apply(Act::StartDefense(cls, 0));
            g.pending_def = Some((cls, 0, 5));
            settle(&mut g);
            g.demo.view.speed = 4;
            // the bot's orders at every stop (the defense's own record keeps them) until two waves are broken
            for _ in 0..40_000 {
                g.tick();
                let l = g.live.as_deref_mut().expect("no defense");
                if g.demo.view.paused {
                    if let Some(k) = l.d.growth.first().cloned() {
                        l.order(sim::defense::Order::Grow { key: k });
                    }
                    l.panel = Panel::None;
                    l.d_mut().bot();
                    g.demo.view.paused = false;
                }
                if l.d.broken >= 2 || l.d.over {
                    break;
                }
            }
            let l = g.live.as_deref().unwrap();
            assert!(l.d.broken >= 2 && !l.d.over, "{cls:?}: the defense did not get to its second wave");
            let s = l.saved();
            assert!(!s.orders.is_empty(), "{cls:?}: no orders kept");
            let again = Live::resume(&s, &std::sync::atomic::AtomicU32::new(0));
            assert_eq!(print(&again.d), print(&l.d), "{cls:?}: fought over, the defense came elsewhere");
            // to the menu (put away on the way) and back
            g.apply(Act::ToMenu);
            settle(&mut g);
            assert!(matches!(g.screen, Screen::Menu) && g.live.is_none());
            let wave = g.def_save.as_ref().expect("not put away").wave;
            assert_eq!(wave, s.wave);
            assert!(g.def_state.is_some(), "{cls:?}: its state not put away");
            // put away under rules since changed: its state is taken up all the same
            g.def_save.as_mut().unwrap().v = crate::defense::SAVE_V - 1;
            frame(&mut g);
            g.apply(Act::ContinueDefense);
            settle(&mut g);
            assert!(matches!(g.screen, Screen::Defense));
            let t = std::time::Instant::now();
            while g.live.is_none() {
                frame(&mut g);
                g.tick();
                assert!(t.elapsed().as_secs() < 60, "{cls:?}: never taken up");
            }
            frame(&mut g);
            let l = g.live.as_deref().unwrap();
            assert!(g.demo.view.paused, "{cls:?}: taken up running");
            assert!(l.shown_broken == again.d.broken && l.d.broken >= again.d.broken, "{cls:?}: taken up with other waves broken");
            assert_eq!(l.d.bt.round, s.round + 1, "{cls:?}: the picture begins a round on from the save");
            // given up: forgotten
            g.apply(Act::Ask(crate::game::Ask::Surrender));
            g.apply(Act::Confirmed(crate::game::Ask::Surrender));
            settle(&mut g);
            assert!(matches!(g.screen, Screen::End) && g.def_save.is_none(), "{cls:?}: given up, not forgotten");
            // orders of other rules and no state: not taken up, forgotten, back to the menu
            let stale = crate::defense::Saved { v: 0, ..s.clone() };
            assert!(Live::take_up(&stale, None, &std::sync::atomic::AtomicU32::new(0)).is_none());
            g.go(Screen::Menu);
            settle(&mut g);
            g.def_save = Some(stale);
            g.apply(Act::ContinueDefense);
            let t = std::time::Instant::now();
            while !matches!(g.screen, Screen::Menu) || g.resuming.is_some() || g.next.is_some() {
                frame(&mut g);
                g.tick();
                g.step_fade(0.1);
                assert!(t.elapsed().as_secs() < 60, "{cls:?}: a save it cannot take up never let go");
            }
            assert!(g.def_save.is_none() && g.live.is_none(), "{cls:?}: a save it cannot take up kept");
        }
    }

    /// The defense's state on the disk: squeezed (a late swarm's tens of megabytes of JSON), read back as it was
    /// written; a state of another defense (another seed), or none, is not taken for this one.
    #[test]
    fn the_state_put_away_is_read_back_as_it_was() {
        let mut d = sim::defense::Defense::with_log(Class::Swarm, 0, 9);
        while d.broken < 1 && !d.over {
            d.bot();
            d.step();
        }
        let dir = std::env::temp_dir().join(format!("gam2-state-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("defense.state");
        crate::game::write_state_at(&path, 9, &d);
        let back = crate::game::read_state_at(&path, 9).expect("not read back");
        assert_eq!(serde_json::to_string(&back).unwrap(), serde_json::to_string(&d).unwrap());
        let json = serde_json::to_string(&(9u64, &d)).unwrap().len() as u64;
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size * 5 < json, "not squeezed: {size} of {json}");
        assert!(crate::game::read_state_at(&path, 10).is_none(), "another defense's state taken");
        assert!(!path.with_extension("state.tmp").exists(), "the half-written file left");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(crate::game::read_state_at(&path, 9).is_none());
    }

    /// The map of the frontiers: the leaders' screen goes to it; a player with nothing held has the first frontier
    /// alone (a shut one asked for is not given); holding it opens the ones it leads to, the end of the defense says
    /// so, and the next defense stands on the frontier chosen — its land on the field. Every frontier has its words.
    #[test]
    fn the_map_of_the_frontiers() {
        let start = sim::data::frontiers().start.clone();
        for f in &sim::data::frontiers().frontiers {
            assert!(crate::text::has(&format!("front.{}", f.key)) && crate::text::has(&format!("front.{}.l", f.key)), "{}: no words", f.key);
        }
        let mut g = Game::new(crate::Demo::new(186).unwrap());
        g.settings.hints = false;
        g.profile = crate::game::Profile::default();
        assert_eq!(g.profile.fronts_open(), vec![start.as_str()]);
        g.screen = Screen::Leaders { class: Class::Foundry, chosen: 1 };
        frame(&mut g);
        g.apply(Act::ToMap(Class::Foundry, 1));
        settle(&mut g);
        assert!(matches!(g.screen, Screen::Map { leader: 1, .. }), "the leaders' screen did not go to the map");
        for _ in 0..4 {
            frame(&mut g);
        }
        // a shut frontier asked for: the first one instead
        g.apply(Act::PickFront("brod".into()));
        g.apply(Act::StartDefense(Class::Foundry, 1));
        g.pending_def = Some((Class::Foundry, 1, 5));
        settle(&mut g);
        assert_eq!(g.live.as_deref().expect("no defense").d.front, start);
        // held: the ones it leads to open, the end says so
        let hold = crate::defense::HOLD;
        let next = sim::data::frontier(&start).unwrap().next.clone();
        // taken as Сход, the 15th wave, breaks in the picture (the defense not yet over)
        {
            let l = g.live.as_deref_mut().unwrap();
            l.d_mut().broken = hold;
            l.d_mut().won = true;
            l.shown_broken = hold;
        }
        g.tick();
        assert!(g.profile.fronts.get(&start).is_some_and(|f| f.held), "not taken as its 15th wave broke");
        assert_eq!(g.live.as_deref().unwrap().front_taken.as_ref(), Some(&next), "the wave's account does not say what opened");
        g.finish_defense();
        let f = g.profile.fronts.get(&start).copied().unwrap_or_default();
        assert!(f.held && f.best == hold, "the first frontier not held: {f:?}");
        let (key, best, taken, opened) = g.ending.as_ref().and_then(|e| e.front.clone()).expect("the end says nothing of the frontier");
        assert!(key == start && best == hold && taken && opened == next, "the end: {key} {best} {taken} {opened:?}");
        for _ in 0..4 {
            frame(&mut g);
        }
        // the next defense on a frontier opened: its land on the field
        let water = sim::data::frontiers().frontiers.iter().find(|f| next.contains(&f.key) && f.terrain.iter().any(|p| p.kind == sim::data::Land::Water)).expect("no water past the first frontier");
        g.screen = Screen::Map { class: Class::Swarm, leader: 0 };
        frame(&mut g);
        g.apply(Act::PickFront(water.key.clone()));
        g.apply(Act::StartDefense(Class::Swarm, 0));
        g.pending_def = Some((Class::Swarm, 0, 6));
        settle(&mut g);
        let l = g.live.as_deref().expect("no defense");
        assert_eq!(l.d.front, water.key);
        assert!(l.d.bt.land().contains(&sim::battle::WATER), "no water on the field");
        assert_eq!(l.saved().front, water.key, "the save forgets the frontier");
        for _ in 0..6 {
            frame(&mut g);
        }
    }

    /// Наследие: a defense's end keeps its legacy for its leader (the swarm's first mutation), the map shows it, and
    /// the next defense of the leader taken with it is born with it — the save too; another leader's is not taken.
    #[test]
    fn a_legacy_goes_on() {
        let mut g = Game::new(crate::Demo::new(187).unwrap());
        g.settings.hints = false;
        g.profile = crate::game::Profile::default();
        g.apply(Act::StartDefense(Class::Swarm, 0));
        g.pending_def = Some((Class::Swarm, 0, 5));
        settle(&mut g);
        let key = {
            let l = g.live.as_deref_mut().expect("no defense");
            let k = sim::data::pool(l.d.run.leader_key()).find(|m| m.on.is_none()).unwrap().key.clone();
            assert!(l.d_mut().run.mutate(&k));
            k
        };
        g.finish_defense();
        assert_eq!(g.profile.legacies(Class::Swarm, 0), std::slice::from_ref(&key));
        assert_eq!(g.ending.as_ref().and_then(|e| e.legacy.clone()), Some(key.clone()));
        for _ in 0..4 {
            frame(&mut g);
        }
        g.screen = Screen::Map { class: Class::Swarm, leader: 0 };
        for _ in 0..4 {
            frame(&mut g);
        }
        g.apply(Act::PickLegacy(Some(key.clone())));
        // another leader: not taken
        g.apply(Act::StartDefense(Class::Swarm, 1));
        g.pending_def = Some((Class::Swarm, 1, 6));
        settle(&mut g);
        assert!(g.live.as_deref().unwrap().d.run.mutations.is_empty(), "another leader took the legacy");
        g.apply(Act::StartDefense(Class::Swarm, 0));
        g.pending_def = Some((Class::Swarm, 0, 7));
        settle(&mut g);
        let l = g.live.as_deref().unwrap();
        assert_eq!(l.d.run.mutations, vec![(key.clone(), 1)], "not born with its strain");
        assert_eq!(l.saved().legacy.as_deref(), Some(key.as_str()), "the save forgets the legacy");
    }

    /// Прогрессия фракций: a building forked from its panel; a way shut until its trial is met — the end opens it, the
    /// map takes it, the next defense of its hero goes by it and its save keeps it; another hero's way is not taken.
    #[test]
    fn a_fork_and_a_way() {
        use crate::defense::Act as DAct;
        let mut g = Game::new(crate::Demo::new(191).unwrap());
        g.settings.hints = false;
        g.profile = crate::game::Profile::default();
        // a shut way asked for: none
        g.apply(Act::PickWay(Some("w_forge".into())));
        g.apply(Act::StartDefense(Class::Foundry, 0));
        g.pending_def = Some((Class::Foundry, 0, 5));
        settle(&mut g);
        assert!(g.live.as_deref().unwrap().d.run.way.is_empty(), "a shut way taken");
        // a tower forked from its panel
        {
            let l = g.live.as_deref_mut().unwrap();
            l.d_mut().run.money += 500;
            let (x, y) = (0..sim::battle::ZONE).flat_map(|x| (0..30).map(move |y| (x, y))).find(|&(x, y)| l.d.can_build("bashnya", x, y)).unwrap();
            assert!(l.order(sim::defense::Order::Build { key: "bashnya".into(), x, y }));
        }
        let b = g.live.as_deref().unwrap().d.buildings.len() - 1;
        g.defense_act(DAct::Pick(Some(b)));
        for _ in 0..3 {
            frame(&mut g);
        }
        g.defense_act(DAct::Fork(b, 1));
        assert_eq!(g.live.as_deref().unwrap().d.fork_of(b), "mortira");
        for _ in 0..3 {
            frame(&mut g);
        }
        // the Colossus's kills: the trial met, the way open
        g.live.as_deref_mut().unwrap().d_mut().deeds.leader_kills = 1000;
        g.finish_defense();
        assert!(g.profile.way_open("w_forge"), "the trial met opened nothing");
        assert_eq!(g.ending.as_ref().map(|e| e.ways.clone()), Some(vec!["w_forge".to_string()]));
        for _ in 0..4 {
            frame(&mut g);
        }
        g.screen = Screen::Map { class: Class::Foundry, leader: 0 };
        for _ in 0..4 {
            frame(&mut g);
        }
        g.apply(Act::PickWay(Some("w_forge".into())));
        // another hero: not his
        g.apply(Act::StartDefense(Class::Foundry, 1));
        g.pending_def = Some((Class::Foundry, 1, 6));
        settle(&mut g);
        assert!(g.live.as_deref().unwrap().d.run.way.is_empty(), "another hero took the way");
        g.apply(Act::StartDefense(Class::Foundry, 0));
        g.pending_def = Some((Class::Foundry, 0, 7));
        settle(&mut g);
        let l = g.live.as_deref().unwrap();
        assert_eq!(l.d.run.way, "w_forge");
        assert!(l.d.can_cast("mekhanik") || l.d.run.money < l.d.cast_price("mekhanik"), "the forge did not wake");
        assert_eq!(l.saved().way.as_deref(), Some("w_forge"), "the save forgets the way");
        for _ in 0..3 {
            frame(&mut g);
        }
    }

    /// The defense on the screen, from the leaders' screen to its end: the field drawn with its bars, a building put
    /// down and standing in the picture the next round, a wave broken stopping the picture, the record's window kept
    /// short however long the battle, the core's fall ending it on its own screen with the profile's experience.
    #[test]
    fn a_defense_on_the_screen() {
        use crate::defense::{Act as DAct, Panel};
        use sim::defense::Order;
        let tmp = std::env::temp_dir().join(format!("gam2-defense-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        for (cls, leader) in [(Class::Foundry, 0), (Class::Swarm, 0)] {
            let mut g = Game::new(crate::Demo::new(184).unwrap());
            g.settings.hints = false;
            frame(&mut g);
            g.apply(Act::StartDefense(cls, leader));
            // (one seed: the same defense every time, its core falling within the test's ticks)
            g.pending_def = Some((cls, leader, 9));
            settle(&mut g);
            assert!(matches!(g.screen, Screen::Defense), "{cls:?}: no defense screen");
            assert!(g.on_field());
            frame(&mut g);
            // a building put down beside the core: in the sim at once, in the picture from the next round
            let l = g.live.as_deref_mut().expect("no defense");
            let key = l.d.buildable().into_iter().find(|b| !b.core && !b.mine && b.leader.is_none()).expect("nothing to build").key.clone();
            l.d_mut().run.money += 100;
            let core = l.d.bt.units[l.d.core()].clone();
            let spot = (-2..8).flat_map(|dx| (-3..6).map(move |dy| (dx, dy))).map(|(dx, dy)| (core.x + dx, core.y + dy)).find(|&(x, y)| l.d.can_build(&key, x, y));
            let (x, y) = spot.unwrap_or_else(|| panic!("{cls:?}: no room for {key} by the core"));
            assert!(l.order(Order::Build { key: key.clone(), x, y }), "{cls:?}: {key} not built");
            let unit = l.d.buildings.last().unwrap().unit;
            g.demo.view.speed = 4;
            let (mut stops, mut most, mut drawn_with, mut shown) = (0, 0, false, 0);
            for step in 0..40_000 {
                g.tick();
                if step % 40 == 0 {
                    frame(&mut g);
                }
                if matches!(g.screen, Screen::End) || g.next.is_some() {
                    break;
                }
                most = most.max(g.demo.rec.rounds.len());
                if !drawn_with && unit < g.demo.rec.units.len() && g.demo.rec.state_at(unit, g.demo.view.frame as i32).present {
                    drawn_with = g.demo.rec.units[unit].building.as_deref() == Some(key.as_str());
                }
                let l = g.live.as_deref_mut().unwrap();
                if g.demo.view.paused {
                    // a wave broken: the picture waits, its account up; the growth chosen, the lull's dawn, then on
                    // (the lull begun after its boss, on a field clear later, stops with no wave of its own)
                    if l.shown_broken > shown {
                        stops += 1;
                        shown = l.shown_broken;
                    } else {
                        assert!(l.d.lull.is_some(), "{cls:?}: a stop with no wave broken and no lull");
                    }
                    assert!(l.told.is_some(), "{cls:?}: a stop with no account");
                    frame(&mut g);
                    let l = g.live.as_deref_mut().unwrap();
                    if l.panel == Panel::Growth {
                        let k = l.d.growth[0].clone();
                        g.defense_act(DAct::Grow(k));
                    }
                    let l = g.live.as_deref_mut().unwrap();
                    if l.panel == Panel::Trader {
                        l.panel = Panel::None;
                    }
                    if l.d.lull.is_some() {
                        assert_eq!(l.panel, Panel::Lull, "{cls:?}: the lull came with its panel shut");
                        g.defense_act(DAct::Dawn);
                    }
                    g.demo.view.paused = false;
                }
            }
            settle(&mut g);
            assert!(matches!(g.screen, Screen::End), "{cls:?}: the core never fell");
            assert!(drawn_with, "{cls:?}: {key} never in the picture as a building");
            assert!(most <= 5, "{cls:?}: the record's window grew to {most} rounds");
            let l = g.live.as_deref().unwrap();
            assert_eq!(stops as u32, l.d.broken, "{cls:?}: a stop for each wave broken");
            assert!(g.ending.as_ref().is_some_and(|e| e.xp > 0), "{cls:?}: no experience (broken {}, wave {}, round {}, over {})", l.d.broken, l.d.wave, l.d.bt.round, l.d.over);
            frame(&mut g);
            g.apply(Act::ToMenu);
            settle(&mut g);
            assert!(g.live.is_none(), "{cls:?}: the defense outlived the menu");
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The lull after a boss on the screen: the picture stops with the lull's panel up and stays stopped (the pause
    /// and the speed do not start it); put away in the lull and taken up, it opens again where it was; the deeds by
    /// their acts — the sortie with its squad and what came of it, the rest, the field and back — each once, three
    /// shifts; the dawn shuts it and the waves come again.
    #[test]
    fn the_lull_on_the_screen() {
        use crate::defense::{Act as DAct, Live, Page, Panel};
        use sim::defense::{Defense, Order, Shift};
        let print = |d: &Defense| {
            format!("{} {} {} {} {} {:?} {:?}", d.bt.round, d.broken, d.wave, d.run.money, d.buildings.len(), d.lull.as_ref().map(|l| (l.left, l.taken.clone())), d.bt.units.iter().map(|u| (u.x, u.y, u.hp, u.alive)).collect::<Vec<_>>())
        };
        for cls in [Class::Foundry, Class::Swarm] {
            let mut g = Game::new(crate::Demo::new(184).unwrap());
            g.settings.hints = false;
            frame(&mut g);
            g.apply(Act::StartDefense(cls, 0));
            g.pending_def = Some((cls, 0, 5));
            settle(&mut g);
            g.demo.view.speed = 4;
            // the bot every round (as the sim's tests have it) until the boss is broken and the lull begins
            let (mut lulled, mut last) = (false, 0);
            for _ in 0..200_000 {
                g.tick();
                let l = g.live.as_deref_mut().expect("no defense");
                if l.d.over {
                    break;
                }
                if !g.demo.view.paused {
                    if l.d.bt.round != last && l.d.lull.is_none() {
                        last = l.d.bt.round;
                        l.d_mut().bot();
                    }
                    continue;
                }
                if let Some(k) = l.d.growth.first().cloned() {
                    l.order(Order::Grow { key: k });
                }
                if l.d.lull.is_some() {
                    lulled = true;
                    break;
                }
                l.panel = Panel::None;
                l.d_mut().bot();
                g.demo.view.paused = false;
            }
            let l = g.live.as_deref().unwrap();
            assert!(lulled, "{cls:?}: no lull before the core fell (round {}, waves broken {}, over {})", l.d.bt.round, l.d.broken, l.d.over);
            frame(&mut g);
            let l = g.live.as_deref().unwrap();
            assert_eq!(l.panel, Panel::Lull, "{cls:?}: the lull's panel not up");
            // after the first boss (and the waves that came over it, if it stood past its hold)
            assert!(l.d.broken >= 5, "{cls:?}: a lull after {} waves", l.d.broken);
            let round = l.d.bt.round;
            // stopped for good: the pause and the speed do not start it, the rounds do not pass
            g.defense_act(DAct::Pause);
            g.defense_act(DAct::Speed);
            for _ in 0..200 {
                g.tick();
            }
            frame(&mut g);
            let l = g.live.as_deref().unwrap();
            assert!(g.demo.view.paused && l.d.bt.round == round, "{cls:?}: the lull went on by itself");
            // the sortie: its page, a squad, an option, what came of it
            if l.d.can_shift(Shift::Sortie) {
                g.defense_act(DAct::Shift(Shift::Sortie));
                let l = g.live.as_deref().unwrap();
                assert!(l.panel == Panel::Lull && l.page == Page::Sortie, "{cls:?}: the sortie's page not open");
                frame(&mut g);
                let l = g.live.as_deref().unwrap();
                let n = l.d.sortie_options(&l.squad, l.brood).len();
                let o = (0..n).rev().find(|&o| l.d.sortie_can(o, &l.squad, l.brood)).expect("no option to take");
                g.defense_act(DAct::Sortie(o));
                let l = g.live.as_deref().unwrap();
                assert!(l.d.lull.as_ref().unwrap().sortie_done.is_some(), "{cls:?}: the sortie never went");
                frame(&mut g);
                g.defense_act(DAct::TakeFind(usize::MAX, None));
                g.defense_act(DAct::Page(Page::Deeds));
            }
            // put away in the lull and taken up: the lull again, its panel up
            let l = g.live.as_deref().unwrap();
            let s = l.saved();
            let again = Live::resume(&s, &std::sync::atomic::AtomicU32::new(0));
            assert_eq!(print(&again.d), print(&l.d), "{cls:?}: fought over, the lull came elsewhere");
            assert_eq!(again.panel, Panel::Lull, "{cls:?}: taken up in the lull with its panel shut");
            // the same through the menu: put away, «Продолжить», the lull where it was, the picture stopped
            g.apply(Act::ToMenu);
            settle(&mut g);
            frame(&mut g);
            g.apply(Act::ContinueDefense);
            settle(&mut g);
            let t = std::time::Instant::now();
            while g.live.is_none() {
                frame(&mut g);
                g.tick();
                assert!(t.elapsed().as_secs() < 60, "{cls:?}: never taken up");
            }
            for _ in 0..30 {
                g.tick();
            }
            frame(&mut g);
            let l = g.live.as_deref().unwrap();
            assert!(l.d.lull.is_some() && l.panel == Panel::Lull && g.demo.view.paused, "{cls:?}: taken up out of the lull");
            assert_eq!(print(&l.d), print(&again.d), "{cls:?}: taken up, the lull went on");
            if cls == Class::Foundry {
                workshop_by_the_mouse(&mut g);
            }
            let l = g.live.as_deref().unwrap();
            // the rest, the field and back
            let left = l.d.lull.as_ref().unwrap().left;
            g.defense_act(DAct::Shift(Shift::Rest));
            let l = g.live.as_deref().unwrap();
            assert_eq!(l.d.lull.as_ref().unwrap().left, left - 1, "{cls:?}: the rest took no shift");
            assert!(!l.d.can_shift(Shift::Rest), "{cls:?}: the rest twice");
            g.defense_act(DAct::Field);
            frame(&mut g);
            let l = g.live.as_deref().unwrap();
            assert!(l.panel == Panel::None && l.field, "{cls:?}: the field not shown");
            g.defense_act(DAct::Page(Page::Deeds));
            let l = g.live.as_deref().unwrap();
            assert_eq!(l.panel, Panel::Lull);
            // the dawn: the lull over, the picture on, the next wave coming
            g.defense_act(DAct::Dawn);
            let l = g.live.as_deref().unwrap();
            assert!(l.d.lull.is_none() && l.panel == Panel::None && !g.demo.view.paused, "{cls:?}: the dawn did not end the lull");
            let wave = l.d.wave;
            for _ in 0..100_000 {
                g.tick();
                let l = g.live.as_deref_mut().unwrap();
                if l.d.wave > wave || l.d.over {
                    break;
                }
                if g.demo.view.paused {
                    l.panel = Panel::None;
                    g.demo.view.paused = false;
                }
            }
            let l = g.live.as_deref().unwrap();
            assert!(l.d.wave > wave, "{cls:?}: no wave after the dawn");
        }
    }

    /// The Foundry's workshop in the lull, by the mouse: a module picked up and put into another golem's free cell,
    /// then melted into another module of that golem (+1 level, for its metal).
    fn workshop_by_the_mouse(g: &mut Game) {
        use crate::defense::{Act as DAct, Page};
        use sim::run::{Find, Offer, Target, MELT};
        let module = |k: &str| Offer { key: k.into(), units: vec![], price: 0, find: Find::Module(k.into()) };
        let golems = |g: &Game| {
            let r = &g.live.as_deref().unwrap().d.run;
            (0..r.army.len()).filter(|&i| r.army[i].t.golem || !r.army[i].mods.is_empty()).collect::<Vec<usize>>()
        };
        // two golems of the ten shown: the second with room for two more modules
        let (x, y, k1, k2) = {
            let gs = golems(g);
            let r = &mut g.live.as_deref_mut().unwrap().d_mut().run;
            let keys: Vec<String> = sim::data::finds().modules.iter().filter(|f| !f.core).map(|f| f.key.clone()).collect();
            let shown = &gs[..gs.len().min(10)];
            let y = *shown.iter().find(|&&i| r.cells(&r.army[i]) >= r.army[i].mods.len() + 2).expect("no golem with two free cells");
            let (x, k1) = shown.iter().filter(|&&i| i != y).find_map(|&i| keys.iter().find(|k| r.fits(i, k) && r.fits(y, k)).map(|k| (i, k.clone()))).expect("no module for two golems");
            assert!(r.take_find(&module(&k1), Some(&Target::Member(x))));
            let k2 = keys.iter().find(|k| **k != k1 && r.fits(y, k)).expect("no second module").clone();
            assert!(r.take_find(&module(&k2), Some(&Target::Member(y))));
            r.money += 10;
            (x, y, k1, k2)
        };
        // the workshop's shift taken: its page open
        g.defense_act(DAct::Shift(sim::defense::Shift::Workshop));
        assert_eq!(g.live.as_deref().unwrap().page, Page::Workshop, "the workshop's page not open");
        for _ in 0..14 {
            frame(g);
        }
        // where a cell is on the screen (as the workshop lays the golems out)
        let cell = |g: &Game, member: usize, j: usize| {
            let gs = golems(g);
            let n = gs.iter().position(|&i| i == member).unwrap() as i32;
            let (th, gap, cell_y) = if gs.len() > 8 { (58, 6, 20) } else { (72, 8, 30) };
            (36 + (n % 2) * 312 + 70 + j as i32 * 42 + 18, 116 + (n / 2) * (th + gap) + cell_y + 18)
        };
        let click = |g: &mut Game, (px, py): (i32, i32)| {
            g.ui.mouse_at(px, py);
            frame(g);
            g.ui.mouse_down();
            g.ui.mouse_up();
            frame(g);
        };
        let run = |g: &Game| g.live.as_deref().unwrap().d.run.clone();
        let r = run(g);
        let (from, to) = (r.army[x].mods.iter().position(|k| *k == k1).unwrap(), r.army[y].mods.len());
        let money = r.money;
        let at = cell(g, x, from);
        click(g, at);
        assert!(g.live.as_deref().unwrap().held.is_some(), "the module not picked up");
        let at = cell(g, y, to);
        click(g, at);
        let r = run(g);
        assert!(!r.army[x].mods.contains(&k1) && r.army[y].mods.contains(&k1), "{k1} did not move: {:?}", r.army[y].mods);
        // the moved one melted into the other
        let (j, k) = (r.army[y].mods.iter().position(|m| *m == k1).unwrap(), r.army[y].mods.iter().position(|m| *m == k2).unwrap());
        let lv = r.army[y].level(k);
        let (at_from, at_into) = (cell(g, y, j), cell(g, y, k));
        click(g, at_from);
        click(g, at_into);
        let r = run(g);
        assert!(!r.army[y].mods.contains(&k1), "{k1} not melted: {:?}", r.army[y].mods);
        let k = r.army[y].mods.iter().position(|m| *m == k2).unwrap();
        assert_eq!(r.army[y].level(k), lv + 1);
        assert_eq!(r.money, money - MELT);
        g.defense_act(DAct::Page(Page::Deeds));
    }

    /// The music follows the screen: the menus' on the menus, each class's own under its defense, a boss's while one
    /// stands, the lull's in the lull, silence under the end's sting.
    #[test]
    fn the_music_follows_the_screen() {
        let mut g = Game::new(crate::Demo::new(188).unwrap());
        g.settings.hints = false;
        assert_eq!(g.mood(), Some("menu"));
        for (cls, want) in [(Class::Foundry, "foundry"), (Class::Swarm, "swarm")] {
            g.apply(Act::StartDefense(cls, 1));
            g.pending_def = Some((cls, 1, 5));
            settle(&mut g);
            assert!(g.live.is_some(), "no defense");
            assert_eq!(g.mood(), Some(want));
            // a boss's wave on the field
            {
                let d = g.live.as_deref_mut().unwrap().d_mut();
                while !d.boss_standing() && d.bt.round < 3000 && !d.over {
                    d.bot();
                    d.step();
                }
                assert!(d.boss_standing(), "no boss came");
            }
            assert_eq!(g.mood(), Some("boss"));
            g.live.as_deref_mut().unwrap().panel = crate::defense::Panel::Lull;
            assert_eq!(g.mood(), Some("lull"));
            g.finish_defense();
            settle(&mut g);
            assert!(matches!(g.screen, Screen::End));
            assert_eq!(g.mood(), None, "music over the end's sting");
            g.back_to_menu();
            settle(&mut g);
            assert_eq!(g.mood(), Some("menu"));
        }
    }

    /// The first defense teaches itself: its lessons come up one at a time as what each tells of first happens — the
    /// core and the waves, then the buildings, at once; the wave's account as it shows; the rest only a while after
    /// the last one read; none with the hints off. Each has its title and words for both classes.
    #[test]
    fn the_first_defense_teaches_itself() {
        use crate::game::{hint, Overlay, HINTS, LESSON_GAP};
        use crate::text::has;
        use crate::ui::Key;
        for h in 0..HINTS {
            for c in 0..2 {
                for k in [format!("hint.{h}"), format!("hint.{h}.title")] {
                    assert!(has(&k) || has(&format!("{k}.{c}")), "{k}: no words for class {c}");
                }
            }
        }
        let tmp = std::env::temp_dir().join(format!("gam2-lessons-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut g = Game::new(crate::Demo::new(187).unwrap());
        g.settings.hints = false;
        g.apply(Act::StartDefense(Class::Foundry, 1));
        g.pending_def = Some((Class::Foundry, 1, 5));
        settle(&mut g);
        assert!(g.live.is_some(), "no defense");
        g.settings.hints = true;
        g.settings.hints_seen = 0;
        let read = |g: &mut Game| -> Option<u8> {
            frame(g);
            let h = match g.overlays.last() {
                Some(Overlay::Hint(h)) => Some(*h),
                _ => None,
            };
            if h.is_some() {
                g.key(Key::Enter);
                frame(g);
            }
            h
        };
        assert_eq!(read(&mut g), Some(hint::DEFENSE));
        assert_eq!(read(&mut g), Some(hint::BUILD), "the buildings not right after");
        assert_eq!(read(&mut g), None, "a lesson before its moment");
        // the first wave's account: its lesson (and the trader's, if he came with it) at once
        g.demo.view.speed = 4;
        let mut came = vec![];
        for i in 0..40_000 {
            g.demo.view.paused = false;
            g.tick();
            if i % 24 == 0 || g.live.as_deref().is_some_and(|l| l.told.is_some()) {
                while let Some(h) = read(&mut g) {
                    came.push(h);
                }
            }
            if came.contains(&hint::BROKEN) {
                break;
            }
        }
        assert!(came.contains(&hint::BROKEN), "no lesson on the wave's account: {came:?}");
        assert!(came.iter().all(|h| [hint::BROKEN, hint::TRADER].contains(h)), "more than the account's: {came:?}");
        // money for a level: nothing until a while has gone by, then a lesson
        if let Some(l) = g.live.as_deref_mut() {
            l.told = None;
            l.d_mut().run.money = 2000;
        }
        assert_eq!(read(&mut g), None, "a lesson right after another");
        g.hint_shut -= LESSON_GAP;
        let next = read(&mut g);
        assert!(next.is_some_and(|h| [hint::UPGRADE, hint::RUIN, hint::ARMY].contains(&h)), "no lesson after a while: {next:?}");
        // hints off: none
        g.settings.hints = false;
        g.settings.hints_seen = 0;
        assert_eq!(read(&mut g), None, "a lesson with the hints off");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// First-time hints: one comes up over a screen it has, Enter (or Esc) puts it away for good, and with the hints
    /// off none comes; F1 opens the help from anywhere and closes it again; Alt names the icons.
    #[test]
    fn the_help_and_the_hints() {
        use crate::game::{hint, Overlay, Settings};
        use crate::ui::Key;
        let tmp = std::env::temp_dir().join(format!("gam2-hints-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut g = Game::new(crate::Demo::new(184).unwrap());
        g.settings.hints = true;
        g.settings.hints_seen = 0;
        g.screen = Screen::Leaders { class: Class::Foundry, chosen: 0 };
        settle(&mut g);
        frame(&mut g);
        assert_eq!(g.overlays.last(), Some(&Overlay::Hint(hint::LEADERS)), "no hint over the leaders");
        // under the hint the screen does not answer: a click on the second leader chooses nobody
        g.ui.mouse_at(14 + 236 + 100, 250);
        frame(&mut g);
        g.ui.mouse_down();
        g.ui.mouse_up();
        frame(&mut g);
        assert!(matches!(g.screen, Screen::Leaders { chosen: 0, .. }), "a click went through the hint");
        g.key(Key::Enter);
        frame(&mut g);
        assert!(g.overlays.is_empty(), "Enter did not put the hint away");
        assert!(matches!(g.screen, Screen::Leaders { .. }) && g.next.is_none(), "Enter went through the hint to the screen");
        for _ in 0..5 {
            frame(&mut g);
        }
        assert!(g.overlays.is_empty(), "the hint came back");
        assert_ne!(Settings::load().hints_seen & (1 << hint::LEADERS), 0, "the hint read is not kept");
        // Esc puts one away the same
        g.settings.hints_seen = 0;
        frame(&mut g);
        assert_eq!(g.overlays.last(), Some(&Overlay::Hint(hint::LEADERS)));
        g.key(Key::Esc);
        frame(&mut g);
        assert!(g.overlays.is_empty(), "Esc did not put the hint away");
        assert_ne!(g.settings.hints_seen & (1 << hint::LEADERS), 0);
        // hints off: none
        g.settings.hints = false;
        g.settings.hints_seen = 0;
        frame(&mut g);
        assert!(g.overlays.is_empty(), "a hint with the hints off");
        // F1: the help, its tabs, F1 again — closed; over the pause too
        g.key(Key::Help);
        frame(&mut g);
        assert_eq!(g.overlays.last(), Some(&Overlay::Help));
        g.apply(Act::HelpTab(3));
        assert_eq!(g.help_tab, 3);
        frame(&mut g);
        g.key(Key::Help);
        frame(&mut g);
        assert!(g.overlays.is_empty(), "F1 did not close the help");
        g.overlays.push(Overlay::Pause);
        g.key(Key::Help);
        frame(&mut g);
        assert_eq!(g.overlays, vec![Overlay::Pause, Overlay::Help]);
        g.key(Key::Esc);
        frame(&mut g);
        assert_eq!(g.overlays, vec![Overlay::Pause], "Esc closed more than the help");
        g.overlays.clear();
        // Alt: the icons get their names (the interface drawn differs) — over a defense
        g.apply(Act::StartDefense(Class::Foundry, 1));
        g.pending_def = Some((Class::Foundry, 1, 3));
        settle(&mut g);
        let hud = |g: &mut Game| {
            let mut hud = gfx::Image::clear(render::W, render::H);
            g.draw_ui(&mut hud);
            g.ui.end(0.05);
            hud
        };
        settle(&mut g);
        let plain = hud(&mut g);
        g.ui.alt = true;
        let named = hud(&mut g);
        g.ui.alt = false;
        assert!(plain.px != named.px, "Alt named nothing on the defense");
        // every glyph the screens draw has its name, and every find's icon
        let src = include_str!("screens.rs");
        let mut keys: Vec<String> = src.split('"').filter(|p| p.starts_with("glyph/") && p.len() > 6).map(String::from).collect();
        let finds = sim::data::finds();
        keys.extend(finds.modules.iter().map(|m| format!("module/{}", m.key)));
        keys.extend(finds.mutations.iter().map(|m| format!("swarm/{}", m.key)));
        assert!(keys.len() > 30);
        for k in &keys {
            let w = crate::screens::icon_label(k);
            assert!(w.as_deref().is_some_and(|w| !w.is_empty() && !w.contains('.')), "no name for {k}: {w:?}");
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The settings by the mouse: each loudness on its own, the hints off and on again (from the start), the language
    /// (only Russian yet: it stays); all of it kept for the next game.
    #[test]
    fn the_settings() {
        use crate::game::{Overlay, Settings};
        let tmp = std::env::temp_dir().join(format!("gam2-settings-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut g = Game::new(crate::Demo::new(184).unwrap());
        g.screen = Screen::Menu;
        g.overlays.push(Overlay::Settings);
        settle(&mut g);
        let click = |g: &mut Game, x: i32, y: i32| {
            g.ui.mouse_at(x, y);
            frame(g);
            g.ui.mouse_down();
            g.ui.mouse_up();
            frame(g);
        };
        let (all, music, battle, ui) = (g.settings.volume, g.settings.music_vol, g.settings.battle_vol, g.settings.ui_vol);
        // the music's slider: its right arrow (up from its start); the battle's: its left arrow; the interface's: its
        // left arrow twice
        click(&mut g, 654 + 10, 122 + 10);
        click(&mut g, 510, 154 + 10);
        click(&mut g, 510, 186 + 10);
        click(&mut g, 510, 186 + 10);
        assert_eq!((g.settings.volume, g.settings.music_vol, g.settings.battle_vol, g.settings.ui_vol), (all, music + 1, battle - 1, ui - 2));
        // the hints: off, then on — every one of them again
        g.settings.hints = true;
        g.settings.hints_seen = 0b101;
        click(&mut g, 587, 364);
        assert!(!g.settings.hints);
        click(&mut g, 587, 364);
        assert!(g.settings.hints);
        assert_eq!(g.settings.hints_seen, 0);
        // the language: Russian, English, Russian again (the lines are the process's: held from the other tests)
        let held = crate::text::LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        click(&mut g, 587, 402);
        assert_eq!(g.settings.lang, "en");
        assert_eq!(crate::text::t("lang.name"), "English");
        click(&mut g, 587, 402);
        assert_eq!(g.settings.lang, crate::text::BASE);
        assert_eq!(crate::text::t("lang.name"), "Русский");
        drop(held);
        assert_eq!(g.overlays.last(), Some(&Overlay::Settings), "a click closed the settings");
        let kept = Settings::load();
        assert_eq!((kept.music_vol, kept.battle_vol, kept.ui_vol, kept.hints), (music + 1, battle - 1, ui - 2, true));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The battle's camera by the player: the wheel and + / − step its level (down to the whole field, kept in the
    /// settings, a note says it), C turns it off and back on at the same level; each level comes no closer than its
    /// own limit, the farthest shows the whole field.
    #[test]
    fn the_camera_zooms_out() {
        use crate::camera::{self, Frame};
        use crate::game::ZOOMS;
        use crate::ui::Key;
        let tmp = std::env::temp_dir().join(format!("gam2-zoom-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut g = Game::new(crate::Demo::new(184).unwrap());
        g.apply(Act::StartDefense(Class::Foundry, 1));
        g.pending_def = Some((Class::Foundry, 1, 3));
        settle(&mut g);
        for _ in 0..60 {
            g.tick();
        }
        frame(&mut g);
        assert!(g.on_field());
        g.settings.set_cam_level(2);
        // two notches of the wheel toward the player: farther twice
        g.ui.wheel = -2;
        frame(&mut g);
        assert_eq!(g.settings.cam_level(), 0, "two notches farther from «обычно» is the whole field");
        assert!(g.cam_note.is_some());
        // no farther than the whole field
        g.key(Key::ZoomOut);
        frame(&mut g);
        assert_eq!(g.settings.cam_level(), 0);
        g.key(Key::ZoomIn);
        frame(&mut g);
        g.key(Key::ZoomIn);
        frame(&mut g);
        g.key(Key::ZoomIn);
        frame(&mut g);
        assert_eq!(g.settings.cam_level(), 3);
        // C: off, and on again at the same level
        g.key(Key::C);
        frame(&mut g);
        assert_eq!(g.settings.cam_level(), 0);
        g.key(Key::C);
        frame(&mut g);
        assert_eq!(g.settings.cam_level(), 3);
        // kept for the next game
        assert_eq!(crate::game::Settings::load().cam_level(), 3);
        // under the pause the wheel does nothing
        g.overlays.push(crate::game::Overlay::Pause);
        g.ui.wheel = 1;
        frame(&mut g);
        assert_eq!(g.settings.cam_level(), 3);
        g.overlays.clear();
        // each level no closer than its limit, the farthest the whole field
        let rec = &g.demo.rec;
        let fr = Frame::fit(1920, 1080).over(crate::render::FW, crate::render::FH);
        // at 1080p the whole field is pixel for pixel; «обычно» as close as before the field grew (×3)
        assert_eq!(fr.zmin, 1.0);
        assert_eq!(fr.zbase * ZOOMS[2], 3.0);
        for f in (0..rec.frames()).step_by(7) {
            assert_eq!(camera::at_level(rec, f as f32, &fr, 0, &ZOOMS).z, fr.zmin);
            for l in 1..=4u8 {
                let c = camera::at_level(rec, f as f32, &fr, l, &ZOOMS);
                assert!(c.z >= fr.zmin - 1e-3 && c.z <= fr.zbase * ZOOMS[l as usize] + 1e-3, "level {l}: z {}", c.z);
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The army as in the strategy games of old: every body in the list (a swarm's kind a row, how many of it), a
    /// click picks one and shows its sheet, the wheel goes down a long list and down a long sheet; every trait and
    /// ability has its words.
    #[test]
    fn every_body_of_the_army_can_be_seen() {
        use crate::screens::{ability_line, army_rows, trait_words, ARMY_ROWS};
        use sim::model::{Ability, Dmg, Trait};
        use sim::run::{Find, Offer};
        // the words: none left as its key
        let traits = [
            Trait::Zaslon, Trait::Oblozhen, Trait::Probivnoy, Trait::Caster, Trait::Pitanie, Trait::Zamykanie, Trait::ZharGorna, Trait::Navodka,
            Trait::Naladka, Trait::NoAttack, Trait::FireResist75, Trait::Mindless, Trait::PoisonImmune, Trait::Unstoppable,
            Trait::Fear { die: 8, radius: 2 }, Trait::Leader, Trait::Staya, Trait::Devour, Trait::Stroy, Trait::Flyer,
            Trait::Venom { die: 4 }, Trait::BurstAcid { die: 4 }, Trait::Charge, Trait::Thorns { die: 3 }, Trait::CurlUp, Trait::Leap,
            Trait::TwinBlades, Trait::Glow, Trait::HiveMind, Trait::Grows, Trait::Infects, Trait::Changeling, Trait::Viviparous,
            Trait::Spitter, Trait::Midges, Trait::Cloud, Trait::Spinner, Trait::Honey, Trait::Buds, Trait::Chirr, Trait::Mimic,
            Trait::ThirdStage, Trait::Puppeteer, Trait::Puppet, Trait::Mirage, Trait::Ghost, Trait::Hungry { left: 12 },
            Trait::Tesla, Trait::Trophies, Trait::Wall, Trait::Metamorph, Trait::Contagion, Trait::Knows { k: 3 }, Trait::Grounded,
            Trait::DryChitin, Trait::HotArmor, Trait::Blazing, Trait::Oily, Trait::Slimy, Trait::Stubborn, Trait::Boss,
            Trait::Set { e: sim::model::Element::Fire }, Trait::Set { e: sim::model::Element::Volt }, Trait::Set { e: sim::model::Element::Iron },
            Trait::Set { e: sim::model::Element::Impact }, Trait::Set { e: sim::model::Element::Nest }, Trait::Set { e: sim::model::Element::Venom },
            Trait::Set { e: sim::model::Element::Wing }, Trait::Set { e: sim::model::Element::Shell },
            Trait::TowerShield, Trait::Pierce, Trait::Sparks, Trait::Torch, Trait::Reach, Trait::Splash, Trait::Ricochet, Trait::Bulwark,
            Trait::Banner, Trait::Chalice, Trait::Crush, Trait::Bell, Trait::LoadedDice, Trait::Hourglass, Trait::Flare, Trait::ShedPlates,
            Trait::Chain, Trait::Whirl, Trait::Rubble, Trait::Lob, Trait::Escort, Trait::Rally, Trait::MindWard, Trait::Belch,
            Trait::AcidBlood, Trait::PlagueBlood, Trait::Cocoon, Trait::Shockwave, Trait::Ambush, Trait::Regen,
            Trait::Ripen, Trait::Heirs, Trait::Foundlings, Trait::DeathCry, Trait::Muddle, Trait::PsiWard, Trait::Tribute, Trait::Sacrifice,
            Trait::Stomach, Trait::Pack, Trait::Rot, Trait::Rust, Trait::Spores, Trait::Carriers, Trait::Undying, Trait::Husk, Trait::Leech, Trait::Bodyguard, Trait::PsiBolt,
            Trait::Reload, Trait::Prayer, Trait::Undead, Trait::Reassemble, Trait::Paralyze, Trait::Hunt, Trait::Wild, Trait::Raised,
            Trait::ShieldWall, Trait::GiantBane, Trait::Pavise, Trait::Martyr, Trait::Duel, Trait::Hollow, Trait::Bloodlust,
            Trait::Incorporeal, Trait::Drain, Trait::BoneShield, Trait::Hamstring, Trait::Rage, Trait::Peck, Trait::Roots,
            Trait::Spark, Trait::Drum, Trait::Shackle, Trait::Lone, Trait::Spyglass, Trait::Tar, Trait::Censer, Trait::Trap,
            Trait::Siege, Trait::Raider, Trait::Sergeant, Trait::Alpha, Trait::Ossuary,
            Trait::Gatling, Trait::Saw, Trait::Sweep, Trait::VenomSilk, Trait::Avenge, Trait::Hush, Trait::Pop, Trait::Gluttony,
            Trait::SporeWind, Trait::PlagueMarrow, Trait::Anchor, Trait::Breaker, Trait::Reflector, Trait::Spring, Trait::SawLegs,
            Trait::Tracks, Trait::Gasnet, Trait::Signal, Trait::Keystone, Trait::Smokestack, Trait::Greedy, Trait::Hotshot,
            Trait::Spares, Trait::Nozzles, Trait::Bounce, Trait::Firestorm, Trait::Mill, Trait::Dome, Trait::Poker,
            Trait::FireCore, Trait::VoltCore, Trait::BombCore,
            Trait::Fury, Trait::SecondHeart, Trait::Grid, Trait::Prototype, Trait::Frenzy, Trait::Junk, Trait::Loopholes, Trait::Guild,
            Trait::CarrionBrood, Trait::Reborn, Trait::Abyss, Trait::BellyBrood, Trait::Pestilence, Trait::Rebirth, Trait::Thrall,
            Trait::Seasoned,
        ];
        let traits: Vec<Trait> = traits.into_iter().chain(sim::model::Build::ALL.map(|b| Trait::Build { b })).collect();
        // the artifacts: each awoken, each pair made — and every artifact's name, habit and awakening in words
        let relics = sim::model::Artifact::ALL.map(|a| Trait::Awake { a });
        let pairs = sim::model::Pair::ALL.map(|p| Trait::Bond { p });
        for a in sim::model::Artifact::ALL {
            for k in ["", ".l", ".c", ".w"] {
                let key = format!("art.{}{k}", a.key());
                assert_ne!(crate::text::t(&key), key, "no words for {key}");
            }
        }
        for tr in traits.iter().chain(&relics).chain(&pairs) {
            let (n, l) = trait_words(tr);
            assert!(!n.starts_with("tr.") && !l.starts_with("tr.") && !l.contains('{'), "{tr:?}: «{n}» «{l}»");
        }
        let abilities = [
            Ability::Volley { every: 3, die: 6, bonus: 1, dmg: Dmg::Fire }, Ability::Repair { every: 2, amount: 3 },
            Ability::Bolt { every: 2, die: 6, bonus: 0, dmg: Dmg::Shock, range: 1 }, Ability::Flail, Ability::Plates(3), Ability::PointBlank,
            Ability::Intercept, Ability::Flash { every: 3 }, Ability::Spit { every: 3, die: 4 }, Ability::Brood { every: 3, n: 2 },
            Ability::Mark { every: 2 }, Ability::Overload { every: 2 }, Ability::Fireball { every: 3, die: 4, bonus: 0, range: 5 },
            Ability::Quake { every: 3, die: 8, bonus: 2, radius: 1 }, Ability::Augment, Ability::Tinker { every: 3 },
            Ability::Hurl { every: 4, range: 6 }, Ability::Blueprint { n: 8 }, Ability::Lay { every: 2 }, Ability::Swap { every: 4 },
            Ability::Capture { every: 6 },
            Ability::Swallow { every: 3 }, Ability::Pandemic { n: 2 }, Ability::Raise { every: 3, n: 3 }, Ability::Call { every: 4, n: 2 },
            Ability::Turret { die: 4, range: 4 }, Ability::Claw { every: 3 }, Ability::Rockets { every: 4, die: 6, bonus: 0, range: 6 },
            Ability::Harpoon { every: 3, range: 5 }, Ability::Piledriver { every: 4 }, Ability::Magnet { every: 3, repel: false },
            Ability::Magnet { every: 2, repel: true }, Ability::Lightning { n: 3 }, Ability::Discharge { every: 3, radius: 1 },
            Ability::Firewall { cells: 3 }, Ability::Blades { every: 2 }, Ability::Whistle { every: 4, die: 7, radius: 2 },
            Ability::Breath { every: 2, die: 6 }, Ability::Bomb { every: 3, die: 6, bonus: 2 }, Ability::Grease { every: 2 },
            Ability::Weld { every: 2, amount: 3 }, Ability::OilTank { every: 3 }, Ability::Hoist { n: 1 },
        ];
        for ab in &abilities {
            let l = ability_line(ab);
            assert!(!l.starts_with("ab.") && !l.contains('{'), "{ab:?}: «{l}»");
        }
        // a swarm of many kinds: more rows than the list shows
        let tmp = std::env::temp_dir().join(format!("gam2-army-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut g = Game::new(crate::Demo::new(184).unwrap());
        g.apply(Act::StartDefense(Class::Swarm, 0));
        g.pending_def = Some((Class::Swarm, 0, 3));
        settle(&mut g);
        let run = &mut g.live.as_deref_mut().unwrap().d_mut().run;
        let bodies = sim::data::FORMS.iter().flat_map(|f| [sim::data::swarm(sim::data::Caste::Worker, *f), sim::data::swarm(sim::data::Caste::Soldier, *f)]).collect();
        run.recruit(&Offer { key: "x".into(), units: bodies, price: 0, find: Find::Units });
        let rows = army_rows(run);
        assert!(rows.len() > ARMY_ROWS);
        assert_eq!(rows.iter().map(|r| r.1).sum::<usize>(), run.army.len(), "a body missing from the list");
        g.apply(Act::Army);
        for _ in 0..12 {
            frame(&mut g);
        }
        // the second row clicked: its sheet
        g.ui.mouse_at(24 + 18 + 100, 24 + 54 + 40 + 18);
        frame(&mut g);
        g.ui.mouse_down();
        g.ui.mouse_up();
        frame(&mut g);
        assert_eq!(g.army_sel, 1);
        // the wheel over the list: down to its end and no farther
        for _ in 0..40 {
            g.ui.wheel = -1;
            frame(&mut g);
        }
        assert_eq!(g.army_top, rows.len() - ARMY_ROWS);
        // the wheel over the sheet: down its lines, no farther than its last
        let lines = crate::screens::army_items(g.the_run().unwrap())[1].lines().len();
        g.ui.mouse_at(600, 300);
        for _ in 0..20 {
            g.ui.wheel = -1;
            frame(&mut g);
        }
        assert_eq!(g.sheet_top, lines.saturating_sub(1));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Every body can be looked at closer: a right click on a road shows its enemy, on a leader — the leader and its
    /// army, on a recruit — the recruit; a click on a fighter in battle — every fighter with how it stands now (the
    /// battle waits under it); «Сдаться» and «В меню» ask first.
    #[test]
    fn everything_can_be_looked_at() {
        use crate::game::{Ask, Overlay};
        let tmp = std::env::temp_dir().join(format!("gam2-look-{}", std::process::id()));
        let _env = crate::appdata(&tmp);
        let mut g = Game::new(crate::Demo::new(184).unwrap());
        let rclick = |g: &mut Game, x: i32, y: i32| {
            g.ui.mouse_at(x, y);
            frame(g);
            g.ui.rmouse_down();
            g.ui.rmouse_up();
            frame(g);
        };
        // a leader and its army
        g.screen = Screen::Leaders { class: Class::Foundry, chosen: 0 };
        for _ in 0..10 {
            frame(&mut g);
        }
        rclick(&mut g, 14 + 236 + 100, 250);
        assert_eq!(g.overlays.last(), Some(&Overlay::Inspect), "no leader's sheet");
        let (title, items) = g.inspect.clone().unwrap();
        assert_eq!(title, crate::text::t("leader.0.1.name"));
        assert!(items[0].t.has(sim::model::Trait::Leader), "the leader not first");
        g.apply(Act::CloseOverlay);
        // over a defense: the army looked at, the battle waits under it
        g.apply(Act::StartDefense(Class::Foundry, 1));
        g.pending_def = Some((Class::Foundry, 1, 3));
        settle(&mut g);
        for _ in 0..40 {
            g.tick();
        }
        g.apply(Act::Army);
        frame(&mut g);
        assert_eq!(g.overlays.last(), Some(&Overlay::Army));
        let (round, f) = (g.live.as_deref().unwrap().d.bt.round, g.demo.view.frame);
        for _ in 0..40 {
            g.tick();
        }
        assert_eq!((g.live.as_deref().unwrap().d.bt.round, g.demo.view.frame), (round, f), "the battle went on under the army");
        g.apply(Act::CloseOverlay);
        // a fighter on the field, right-clicked: its side's roster, it picked, how it stands now
        g.demo.view.paused = false;
        g.demo.view.speed = 4;
        let mut found = None;
        for _ in 0..6000 {
            g.tick();
            let rec = &g.demo.rec;
            let f = (g.demo.view.frame as i32).clamp(0, rec.frames() - 1);
            let round = &rec.rounds[(f / crate::playback::FR) as usize];
            found = (0..round.before.len().min(rec.units.len())).find(|&id| {
                let (s, u) = (rec.state_at(id, f), &rec.units[id]);
                let (a, b) = (round.before[id], round.after[id]);
                // one standing still this round: where it is drawn is where it stands
                u.side == 1 && s.present && s.alive && u.building.is_none() && !u.wall && !u.cloud && !u.ghost && s.x > 1 && s.x < 30 && (a.x, a.y) == (b.x, b.y)
            });
            if found.is_some() {
                break;
            }
            g.demo.view.paused = false;
        }
        let u = found.expect("no enemy on the field");
        g.demo.view.paused = true;
        let rec = &g.demo.rec;
        let f = (g.demo.view.frame as i32).clamp(0, rec.frames() - 1);
        let round = &rec.rounds[(f / crate::playback::FR) as usize];
        // (drawn past the round's middle nearer where it walks to)
        let s = if f % crate::playback::FR >= crate::playback::FR / 2 { round.after[u] } else { round.before[u] };
        let s = crate::playback::State { hp: rec.state_at(u, f).hp, ..s };
        let c = |v: i32, fp: i32| v as f32 + fp as f32 / 2.0;
        g.field_mouse = Some((crate::playback::X0 + c(s.x, s.fp) * crate::playback::CW, crate::playback::Y0 + c(s.y, s.fp) * crate::playback::CH));
        rclick(&mut g, 480, 300);
        assert_eq!(g.overlays.last(), Some(&Overlay::Inspect), "a right click on an enemy showed nothing");
        let (title, items) = g.inspect.clone().unwrap();
        assert_eq!(title, crate::text::t("inspect.enemy"));
        let it = &items[g.army_sel];
        assert!(it.foe, "the enemy's row is not the enemy's");
        let (now, _) = it.state.clone().expect("the body looked at has no health shown");
        assert!(now.contains(&s.hp.max(0).to_string()), "«{now}»: not its health {}", s.hp);
        g.apply(Act::CloseOverlay);
        // to the menu asks first
        g.apply(Act::Ask(Ask::ToMenu));
        assert!(matches!(g.overlays.last(), Some(Overlay::Confirm(Ask::ToMenu))));
        frame(&mut g);
        g.key(crate::ui::Key::Enter);
        frame(&mut g);
        settle(&mut g);
        assert!(matches!(g.screen, Screen::Menu), "«yes» did not go to the menu");
        let _ = std::fs::remove_dir_all(&tmp);
    }

}

#[cfg(test)]
mod finds {
    /// Every find of finds.ron has its icon in the atlases and its words.
    #[test]
    fn every_find_has_an_icon_and_words() {
        let a = crate::assets::Assets::load().unwrap();
        let f = sim::data::finds();
        let keys = f.modules.iter().map(|m| ("module", &m.key)).chain(f.mutations.iter().map(|m| ("swarm", &m.key)));
        for (atlas, k) in keys {
            assert!(a.icons.contains_key(&format!("{atlas}/{k}")), "no icon {atlas}/{k}");
            for w in [format!("find.{k}"), format!("find.{k}.l")] {
                assert_ne!(crate::text::t(&w), w, "no words for {w}");
            }
        }
    }

    /// Пир: a body of the Devourer's swarm grown on the field is marked fed — drawn flushed with blood, not by a glyph
    /// over its head (`S_ON_BODY`); the Devourer not (his growth is his sprite).
    #[test]
    fn a_body_fed_at_the_feast_is_flushed_with_blood() {
        use sim::model::Trait;
        let mut d = sim::defense::Defense::new(sim::run::Class::Swarm, 2, 73);
        let of = |lead: bool| (0..d.bt.units.len()).find(|&u| {
            let v = &d.bt.units[u];
            v.side == 0 && v.present() && v.t.is_army() && v.t.has(Trait::Leader) == lead
        });
        let (body, lead) = (of(false).unwrap(), of(true).unwrap());
        let st = crate::playback::states(&d.bt);
        assert_eq!(st[body].flags & crate::playback::S_FED, 0, "hungry yet");
        d.bt.units[body].growth = 1;
        d.bt.units[lead].growth = 1;
        let st = crate::playback::states(&d.bt);
        assert_ne!(st[body].flags & crate::playback::S_FED, 0, "a fed body marked");
        assert_eq!(st[lead].flags & crate::playback::S_FED, 0, "the Devourer's growth is his sprite");
    }

    /// Everything the battle draws on and over its bodies is baked: each state's glyph, the body fire, every effect a
    /// cast or a blow shows, the Devourer at each stage in each pose, the elite's and the boss's ground; and each
    /// module a golem can wear has its layer over each pose its frame is drawn in.
    #[test]
    fn the_battle_art_is_all_there() {
        let a = crate::assets::Assets::load().unwrap();
        for (_, k) in crate::playback::STATUS_GLYPHS {
            assert!(a.icons.contains_key(k), "no glyph {k}");
        }
        for fx in ["burn-body", "fireball", "fire-breath", "ground-slam", "muzzle-shotgun", "acid-splash", "mana-burst", "devour-splash",
                   "small-explosion", "hit-spark", "zap-hit", "heal"] {
            assert!(a.fx.contains_key(fx), "no effect {fx}");
        }
        for stage in 0..4 {
            for pose in ["idle", "attack", "walk0", "walk1", "dead"] {
                assert!(a.sprites.contains_key(&format!("Пожиратель_{stage}_{pose}")), "no Devourer {stage} {pose}");
            }
        }
        assert!(a.grounds.iter().all(|g| g.is_some()), "an elite's or a boss's ground is missing");
        // the world's enemies: every fighter of every faction and its boss, four variants, every pose
        for f in &sim::data::rules().factions {
            for key in f.units.iter().map(|(k, _)| k).chain(std::iter::once(&f.boss)) {
                let name = sim::data::unit(key).name;
                for v in 0..4 {
                    for pose in ["idle", "attack", "walk0", "walk1", "dead"] {
                        assert!(a.sprites.contains_key(&format!("{name}_{v}_{pose}")), "no {name} {v} {pose}");
                    }
                }
            }
        }
        // the Architect's walls: four blocks and their rubble (a wall is drawn as a swarm body is, by its number)
        for k in 0..4 {
            for pose in ["idle", "dead"] {
                assert!(a.sprites.contains_key(&format!("Стена_{k}_{pose}")), "no wall {k} {pose}");
            }
        }
        // the defense's buildings: every level of every one, and its ruin (a core's own, any other its class's)
        for b in &sim::data::defense().buildings {
            for lv in 1..=sim::defense::MAX_LEVEL {
                let nm = crate::render::building_sprite(&b.key, lv, false);
                assert!(a.sprites.contains_key(&nm), "no building {nm}");
            }
            let nm = crate::render::building_sprite(&b.key, 1, true);
            assert!(a.sprites.contains_key(&nm), "no ruin {nm}");
        }
        // the modules drawn on frames: every module the run can put on a body (finds.ron, as `Run::fits` reads it — the
        // frames named, or any golem; the cast core is the bare breast and has none), seen at rest, at each level, on each size
        // of the body
        let bodies = ["strazh", "mudrets", "gorn", "orudie", "mekhanik", "kamenshchik", "otets_kolossa", "izobretatel", "manyak", "zodchiy"];
        let mut frames: Vec<(String, Vec<String>)> = vec![];
        for key in bodies {
            let t = sim::data::unit(key);
            let keys: Vec<String> = sim::data::finds()
                .modules
                .iter()
                .filter(|f| f.key != sim::data::CAST_CORE && if f.frames.is_empty() { t.golem } else { f.frames.iter().any(|x| x == key) })
                .map(|f| f.key.clone())
                .collect();
            if !keys.is_empty() {
                frames.push((t.name.to_string(), keys));
            }
        }
        assert!(frames.iter().any(|(f, _)| f == "Изобретатель") && frames.iter().any(|(f, _)| f == "Маньяк"));
        for (frame, keys) in &frames {
            let sizes: Vec<String> = a.sprites.keys().filter_map(|n| n.strip_prefix(&format!("{frame}_")).and_then(|r| r.strip_suffix("_idle")).map(String::from)).collect();
            assert!(!sizes.is_empty(), "no {frame} at all");
            for size in &sizes {
                for key in keys {
                    // a building module has its building unfolded too, for when the golem has deployed
                    let build = sim::data::finds().modules.iter().any(|f| &f.key == key && f.give.traits.iter().any(|t| matches!(t, sim::model::Trait::Build { .. })));
                    for lvl in 1..=3 {
                        let n = format!("mod/{frame}_{size}_{key}_{lvl}_idle");
                        assert!(a.sprites.contains_key(&n), "no layer {n}");
                        let d = format!("mod/{frame}_{size}_{key}_{lvl}_deploy");
                        assert!(!build || a.sprites.contains_key(&d), "no deployed building {d}");
                    }
                }
            }
        }
        // the leaders' own bodies (defense.ron, own_units): a golem in each of its poses at its size, a bug of the swarm
        // in its four variants
        for key in sim::data::defense().own_units.values().flatten() {
            let t = sim::data::unit(key);
            let poses: Vec<String> = if t.golem {
                ["idle", "attack", "broken", "walk0", "walk1", "walk2", "walk3"].iter().map(|p| format!("{}_{}_{p}", t.name, t.size)).collect()
            } else {
                (0..4).flat_map(|v| ["idle", "attack", "dead", "walk0", "walk1"].map(|p| format!("{}_{v}_{p}", t.name))).collect()
            };
            for n in poses {
                assert!(a.sprites.contains_key(&n), "no own body {n}");
            }
        }
        // a swarm leader's own grafts (`personal`): a layer over him in each pose, at each stage of the Devourer
        for mu in sim::data::finds().mutations.iter().filter(|m| m.personal) {
            let name = sim::data::unit(&mu.leader).name;
            let stages: Vec<String> = if name == "Пожиратель" { (0..4).map(|k| format!("{name}_{k}")).collect() } else { vec![name.to_string()] };
            for pre in &stages {
                for pose in ["idle", "attack", "walk0", "walk1", "dead"] {
                    let n = format!("mod/{pre}_{}_1_{pose}", mu.key);
                    assert!(a.sprites.contains_key(&n), "no layer {n}");
                }
            }
        }
    }
}

#[cfg(test)]
mod bench {
    /// What a frame costs: the field, the interface, the camera's composing at 1080p, 1440p and 4K
    /// (`cargo test --release -p game frame_cost -- --ignored --nocapture`); COMPOSE_DUMP=dir also writes the composed
    /// pictures, to compare a change of compose against.
    #[test]
    #[ignore]
    fn frame_cost() {
        use crate::{camera, gfx, render};
        use std::time::Instant;
        let demo = crate::Demo::new(184).unwrap();
        let mut field = gfx::Image::new(render::FW, render::FH);
        let (mut tf, mut th) = (0.0, 0.0);
        for k in 0..30 {
            let v = render::View { frame: 300.0 + k as f32, speed: 1, paused: false, hover: None, end: None, place: None, picked: None, fresh: vec![] };
            let t = Instant::now();
            render::draw_field(&mut field, &demo.assets, &demo.rec, &demo.sparks, &v);
            tf += t.elapsed().as_secs_f64();
            let t = Instant::now();
            let mut hud = gfx::Image::clear(render::W, render::H);
            render::draw_hud(&mut hud, &demo.assets, &demo.rec, &v);
            th += t.elapsed().as_secs_f64();
        }
        println!("field {:.1} ms, hud {:.1} ms", tf * 1000.0 / 30.0, th * 1000.0 / 30.0);
        let hud = gfx::Image::clear(render::W, render::H);
        for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            let fr = camera::Frame::fit(w, h).over(render::FW, render::FH);
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let cam = camera::target(&demo.rec, 300.0, &fr);
            let t = Instant::now();
            for _ in 0..30 {
                camera::compose(&field, &hud, cam, 1.0, &mut buf, &fr, 4);
            }
            println!("compose {w}x{h}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0 / 30.0);
        }
        // the composed pictures, to compare a rewrite of compose against (COMPOSE_DUMP=dir)
        if let Some(dir) = std::env::var_os("COMPOSE_DUMP") {
            let mut hud = gfx::Image::clear(render::W, render::H);
            let v = render::View { frame: 300.0, speed: 1, paused: false, hover: None, end: None, place: None, picked: None, fresh: vec![] };
            render::draw_hud(&mut hud, &demo.assets, &demo.rec, &v);
            let mut n = 0;
            for (w, h) in [(1920, 1080), (2560, 1440), (1366, 768), (1000, 700)] {
                let fr = camera::Frame::fit(w, h).over(render::FW, render::FH);
                for f in [0.0, 150.0, 300.0, 333.3] {
                    let mut cam = camera::target(&demo.rec, f, &fr);
                    cam.cx += 0.37;
                    for (ch, light) in [(4usize, 1.0f32), (3, 0.6)] {
                        let mut buf = vec![0u8; (w * h) as usize * ch];
                        camera::compose(&field, &hud, cam, light, &mut buf, &fr, ch);
                        std::fs::write(std::path::Path::new(&dir).join(format!("{n}.raw")), &buf).unwrap();
                        n += 1;
                    }
                }
            }
        }
    }
}
