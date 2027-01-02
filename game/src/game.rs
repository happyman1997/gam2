//! The game: the screens one after another — the menu, the class, the leader, the map of the frontiers, then the
//! defense (docs/DEFENSE.md) and its end — with the pause, the settings and the army over any of them. A screen is a
//! state here; how it looks is screens.rs (the defense's own: defense.rs, lull.rs). Between two screens the picture
//! dips through black for a moment.
//!
//! The defense is sim::defense (deterministic; put away on the way to the menu: «Продолжить» there takes it up
//! again). Its battle is played back by the same machinery as a battle's (playback.rs, render.rs).

use crate::ui::{Key, Ui};
use crate::Demo;
use serde::{Deserialize, Serialize};
use sim::run::{self, Class, Run};
use std::path::PathBuf;

/// The player's settings, kept between games (settings.json in the game's folder of the user's data).
#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    /// 0..=10: the whole game's; the music, the battle's sounds and the interface's under it, each 0..=10 of the whole.
    pub volume: u8,
    #[serde(default = "music_default")]
    pub music_vol: u8,
    #[serde(default = "full")]
    pub battle_vol: u8,
    #[serde(default = "full")]
    pub ui_vol: u8,
    /// The words' language (its file in assets/text).
    #[serde(default = "base_lang")]
    pub lang: String,
    pub fullscreen: bool,
    pub camera: bool,
    /// How close the battle's camera may come, 1..=4 (with `camera` off — the whole field); the last one kept.
    #[serde(default = "zoom_default")]
    pub zoom: u8,
    /// First-time hints on; which of them were seen (a bit each).
    #[serde(default = "yes")]
    pub hints: bool,
    #[serde(default)]
    pub hints_seen: u32,
    /// The interface's whole factor: 0 — the largest that fits.
    pub ui_scale: u8,
    /// The battle's speed at its start: 1, 2 or 4.
    pub speed: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            volume: 8,
            music_vol: MUSIC_DEFAULT,
            battle_vol: 10,
            ui_vol: 10,
            lang: base_lang(),
            fullscreen: true,
            camera: true,
            ui_scale: 0,
            speed: 1,
            zoom: ZOOM_DEFAULT,
            hints: true,
            hints_seen: 0,
        }
    }
}

/// The camera's levels: 0 — the whole field (half the screen's scale: the field is twice the screen's art each way),
/// then how close it may come, as many times the screen's own scale (the interface's canvas filling the window).
pub const ZOOMS: [f32; 5] = [0.5, 0.9, 1.5, 1.85, 2.25];
const ZOOM_DEFAULT: u8 = 2;

fn zoom_default() -> u8 {
    ZOOM_DEFAULT
}

fn yes() -> bool {
    true
}

/// The music a little under the battle at first: it plays under it all the time.
const MUSIC_DEFAULT: u8 = 7;

fn music_default() -> u8 {
    MUSIC_DEFAULT
}

fn full() -> u8 {
    10
}

fn base_lang() -> String {
    crate::text::BASE.into()
}

/// The first-time hints, a bit each in `Settings::hints_seen`: the leaders' screen, then the defense's lessons — they come up one at a time as what each tells of first
/// happens, so that the first defense teaches itself.
pub mod hint {
    pub const LEADERS: u8 = 0;
    /// The core and the waves; the buildings at the bottom (right after it).
    pub const DEFENSE: u8 = 1;
    pub const BUILD: u8 = 2;
    /// The first wave's account.
    pub const BROKEN: u8 = 3;
    /// Money enough for a level.
    pub const UPGRADE: u8 = 4;
    /// A building in ruins.
    pub const RUIN: u8 = 5;
    /// The Foundry's casting (a golem can be cast), the swarm's limit (full).
    pub const ARMY: u8 = 6;
    /// The charge and the call, once a wave is broken and the charge is ready.
    pub const CHARGE: u8 = 7;
    pub const TRADER: u8 = 8;
    pub const GROWTH: u8 = 9;
    pub const LULL: u8 = 10;
    /// The hero's trials, a way of his still shut.
    pub const TRIALS: u8 = 11;
}
pub const HINTS: u8 = 12;

/// Seconds between two of the defense's lessons that wait (all but the first two and those about a panel just open).
pub const LESSON_GAP: f32 = 20.0;

impl Settings {
    /// The camera's level now: 0 — the whole field (the camera off), 1..=4 — how close it may come.
    pub fn cam_level(&self) -> u8 {
        if self.camera {
            self.zoom.clamp(1, 4)
        } else {
            0
        }
    }

    /// The camera set to a level; 0 turns it off and keeps the last level for when it comes back on.
    pub fn set_cam_level(&mut self, l: u8) {
        self.camera = l > 0;
        if l > 0 {
            self.zoom = l.min(4);
        }
    }
}

#[cfg(test)]
thread_local! {
    /// A test's own folder for the player's things (`crate::appdata`).
    static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// A test's folder for the player's things, its thread's while it lives.
#[cfg(test)]
pub struct DataDirGuard(Option<PathBuf>);

#[cfg(test)]
impl DataDirGuard {
    pub fn set(dir: &std::path::Path) -> DataDirGuard {
        DataDirGuard(TEST_DIR.with(|d| d.replace(Some(dir.to_path_buf()))))
    }
}

#[cfg(test)]
impl Drop for DataDirGuard {
    fn drop(&mut self) {
        let old = self.0.take();
        TEST_DIR.with(|d| *d.borrow_mut() = old);
    }
}

/// Where the game keeps the player's things: %APPDATA%\gam2 on Windows (elsewhere ~/.local/share/gam2).
pub fn data_dir() -> PathBuf {
    #[cfg(test)]
    if let Some(d) = TEST_DIR.with(|d| d.borrow().clone()) {
        return d.join("gam2");
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("gam2")
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(data_dir().join("settings.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(data_dir());
        let _ = std::fs::write(data_dir().join("settings.json"), serde_json::to_string_pretty(self).unwrap_or_default());
    }
}

/// What the player has made of all the defenses (profile.json beside the settings): the experience that opens what was
/// shut (CONCEPT.md, «Открытия»), the levels of Heat each class has opened by winning (CONCEPT.md, «Жар»).
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub xp: u32,
    /// The highest level of Heat open for each class (0 — the Foundry, 1 — the swarm).
    #[serde(default)]
    pub heat_open: [u8; 2],
    /// The level last chosen for each class.
    #[serde(default)]
    pub heat: [u8; 2],
    #[serde(default)]
    pub runs: u32,
    #[serde(default)]
    pub wins: u32,
    /// The best defense of each class (docs/DEFENSE.md, «Жар»: Heat multiplies the record).
    #[serde(default)]
    pub best: [Best; 2],
    /// The frontiers (frontiers.ron, docs/DEFENSE.md «Рубежи»): the most waves broken on each, whether it is held.
    #[serde(default)]
    pub fronts: std::collections::BTreeMap<String, Front>,
    /// Наследие (docs/DEFENSE.md): each leader's legacies (its key in units.ron → strains or blueprints, the newest
    /// first, `LEGACY` at most), one of them taken into a defense of its.
    #[serde(default)]
    pub legacy: std::collections::BTreeMap<String, Vec<String>>,
    /// Уклады (ways.ron, docs/DEFENSE.md «Испытания героев и уклады»): those whose trials a defense has met — open to
    /// begin a defense with.
    #[serde(default)]
    pub ways: Vec<String>,
}

/// How many legacies a leader keeps.
pub const LEGACY: usize = 3;

/// A frontier as the player has it: the most waves broken on it, whether it is held (`defense::HOLD` broken on it
/// once: the ones it leads to are open).
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct Front {
    pub best: u32,
    pub held: bool,
}

/// A class's best defense: its score (`defense::score`), the waves broken, the Heat it was held on.
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct Best {
    pub score: u32,
    pub waves: u32,
    pub heat: u8,
}

impl Profile {
    /// The player's own (the tests and the screenshots: one with everything open, never written).
    pub fn load() -> Profile {
        if cfg!(test) {
            return Profile::all_open();
        }
        std::fs::read_to_string(data_dir().join("profile.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if cfg!(test) {
            return;
        }
        let _ = std::fs::create_dir_all(data_dir());
        let _ = std::fs::write(data_dir().join("profile.json"), serde_json::to_string_pretty(self).unwrap_or_default());
    }

    /// Everything open, every level of Heat.
    pub fn all_open() -> Profile {
        let max = sim::data::unlocks().tiers.iter().map(|t| t.xp).max().unwrap_or(0);
        let h = sim::run::HEAT.len() as u8;
        // every frontier held but the last one: all of them open
        let fronts = sim::data::frontiers()
            .frontiers
            .iter()
            .filter(|f| f.rule != sim::data::FrontRule::Last)
            .map(|f| (f.key.clone(), Front { best: crate::defense::HOLD, held: true }))
            .collect();
        let ways = sim::data::ways().iter().map(|w| w.key.clone()).collect();
        Profile { xp: max, heat_open: [h, h], heat: [0, 0], runs: 0, wins: 0, best: Default::default(), fronts, legacy: Default::default(), ways }
    }

    /// Whether way `key` is open (its trial met once).
    pub fn way_open(&self, key: &str) -> bool {
        self.ways.iter().any(|k| k == key)
    }

    /// A leader's legacies (the newest first).
    pub fn legacies(&self, class: Class, leader: usize) -> &[String] {
        self.legacy.get(class.leader_keys()[leader]).map_or(&[], |v| v.as_slice())
    }

    /// The frontiers held.
    pub fn held(&self) -> Vec<String> {
        self.fronts.iter().filter(|(_, f)| f.held).map(|(k, _)| k.clone()).collect()
    }

    /// The frontiers open to defend.
    pub fn fronts_open(&self) -> Vec<&'static str> {
        sim::data::frontiers_open(&self.held())
    }

    /// The keys still shut.
    pub fn locked(&self) -> Vec<String> {
        sim::data::unlocks().locked(self.xp)
    }
}

/// What a finished run brought: its experience, what it opened, the level of Heat its win opened.
#[derive(Clone, Default)]
pub struct Ending {
    pub xp: u32,
    pub opened: Vec<String>,
    pub heat_up: Option<u8>,
    /// A defense's score, the class's record after it, whether it is the new one.
    pub record: Option<(u32, u32, bool)>,
    /// The frontier defended: its key, its record after the defense, whether it was taken now, the frontiers that
    /// opened with it.
    pub front: Option<(String, u32, bool, Vec<String>)>,
    /// What the defense left to its leader's next (a strain, a blueprint).
    pub legacy: Option<String>,
    /// The ways whose trials it met first (ways.ron).
    pub ways: Vec<String>,
}

pub enum Screen {
    Menu,
    Class,
    Leaders { class: Class, chosen: usize },
    /// The map of the frontiers (docs/DEFENSE.md, «Рубежи»): the frontier to defend with the leader chosen
    /// (`Game::front`).
    Map { class: Class, leader: usize },
    /// The defense (docs/DEFENSE.md): the endless battle at the base, `Game::live`.
    Defense,
    /// The defense over: what it came to (`Game::ending`; the frontier held or not is in it).
    End,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Overlay {
    Pause,
    Settings,
    Army,
    About,
    /// A roster to look at (an enemy, a recruit, a leader's start, the battle's fighters): `Game::inspect`.
    Inspect,
    /// The help: the keys, the battle, the run, the icons (`Game::help_tab`).
    Help,
    /// A first-time hint about the screen (its number, `HINTS`).
    Hint(u8),
    /// «Are you sure?» before something that cannot be undone.
    Confirm(Ask),
    /// What is open and what is still shut, the levels of Heat (`Game::profile`).
    Unlocks,
}

/// What is asked about before it is done.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    Surrender,
    ToMenu,
    Quit,
}

pub struct Game {
    pub demo: Demo,
    pub ui: Ui,
    pub screen: Screen,
    pub overlays: Vec<Overlay>,
    pub settings: Settings,
    /// How dark the picture is (a dip between screens), and the screen to go to at the bottom of the dip.
    pub(crate) fade: f32,
    /// When the last first-time hint was put away (the interface's clock): the defense's next lesson waits.
    pub hint_shut: f32,
    pub(crate) next: Option<Screen>,
    pub quit: bool,
    /// The window should go full screen (true) or windowed (false).
    pub want_fullscreen: Option<bool>,
    /// When the camera's level was last changed in battle (its note shows for a moment).
    pub cam_note: Option<f32>,
    /// The army's view: the row picked (its sheet shown), the first row of the list on screen.
    pub army_sel: usize,
    pub army_top: usize,
    /// What the Inspect overlay shows: its title and rows.
    pub inspect: Option<(String, Vec<crate::screens::SheetItem>)>,
    /// Where the mouse is on the battlefield, in its art pixels (the window works it out through the camera).
    pub field_mouse: Option<(f32, f32)>,
    /// The last screen background grown to a bigger canvas (its name, the canvas's size, the picture).
    pub bg_wide: Option<(String, i32, i32, crate::gfx::Image)>,
    /// The help's page.
    pub help_tab: usize,
    /// How far down the picked body's sheet is scrolled (lines).
    pub sheet_top: usize,
    /// The player's experience and Heat, kept between defenses.
    pub profile: Profile,
    /// What the defense that just ended brought (for the end's screen).
    pub ending: Option<Ending>,
    /// The defense going on (or just ended, for its end screen).
    pub live: Option<Box<crate::defense::Live>>,
    /// The buildings' pictures for the defense's cards, made once.
    pub thumbs: Vec<(String, crate::gfx::Image)>,
    /// A defense to begin when the shutters are shut: its class, leader, seed.
    pub(crate) pending_def: Option<(Class, usize, u64)>,
    /// The frontier the next defense is on (the map's choice; the first frontier at first).
    pub front: String,
    /// The legacy the next defense takes (the map's choice; one of its leader's).
    pub legacy: Option<String>,
    /// The way the next defense goes by (the map's choice; one of its leader's, open).
    pub way: Option<String>,
    /// The defense put away (defense.json; the tests keep it here only): «Продолжить» in the menu takes it up.
    pub def_save: Option<crate::defense::Saved>,
    /// The defense's state as last put away — the tests keep it here; the game writes it to defense.state through
    /// `saver`.
    pub def_state: Option<Box<sim::defense::Defense>>,
    /// The writer of the defense's state.
    pub saver: Saver,
    /// The defense being taken up again in another thread: what it will hand over, the round it has come to, the
    /// round it goes to.
    pub resuming: Option<Resuming>,
}

/// A defense being taken up again to where it was put away (none: it could not be — put away under other rules).
pub struct Resuming {
    pub got: std::sync::mpsc::Receiver<Option<Box<crate::defense::Live>>>,
    pub done: std::sync::Arc<std::sync::atomic::AtomicU32>,
    pub to: u32,
}

fn def_save_path() -> PathBuf {
    data_dir().join("defense.json")
}

fn def_state_path() -> PathBuf {
    data_dir().join("defense.state")
}

/// The defense's state put away (defense.state: gzip over JSON, the seed of the defense first, so a state left from
/// another defense is never taken for this one's): written beside and then put in place, never half a file.
fn write_state(seed: u64, d: &sim::defense::Defense) {
    let _ = std::fs::create_dir_all(data_dir());
    write_state_at(&def_state_path(), seed, d);
}

pub(crate) fn write_state_at(path: &std::path::Path, seed: u64, d: &sim::defense::Defense) {
    use std::io::Write;
    let tmp = path.with_extension("state.tmp");
    let written = (|| -> std::io::Result<()> {
        let mut z = flate2::write::GzEncoder::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?), flate2::Compression::fast());
        serde_json::to_writer(&mut z, &(seed, d)).map_err(std::io::Error::other)?;
        z.finish()?.flush()
    })();
    if written.is_ok() {
        let _ = std::fs::rename(&tmp, path);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// The defense's state as put away, if it is the defense of `seed` and the game still reads it (a field it does not
/// know any more is passed over, one it did not have yet is as a new defense has it — serde's default).
fn read_state(seed: u64) -> Option<sim::defense::Defense> {
    read_state_at(&def_state_path(), seed)
}

pub(crate) fn read_state_at(path: &std::path::Path, seed: u64) -> Option<sim::defense::Defense> {
    let f = std::fs::File::open(path).ok()?;
    let z = flate2::read::GzDecoder::new(std::io::BufReader::new(f));
    let (s, d): (u64, sim::defense::Defense) = serde_json::from_reader(std::io::BufReader::new(z)).ok()?;
    (s == seed).then_some(d)
}

/// The writer of the defense's state: a thread of its own, so a late swarm's thousands of bodies go to the disk
/// without the picture stopping. The last job handed over is the one done (a state not written yet gives way to a
/// newer one); `flush` waits until it is done.
pub struct Saver {
    slot: std::sync::Arc<(std::sync::Mutex<SaverSlot>, std::sync::Condvar)>,
}

#[derive(Default)]
struct SaverSlot {
    job: Option<SaveJob>,
    busy: bool,
}

enum SaveJob {
    Write(u64, Box<sim::defense::Defense>),
    Remove,
}

impl Saver {
    fn new() -> Saver {
        let slot = std::sync::Arc::new((std::sync::Mutex::new(SaverSlot::default()), std::sync::Condvar::new()));
        let at = slot.clone();
        std::thread::spawn(move || loop {
            let (m, cv) = &*at;
            let job = {
                let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(j) = g.job.take() {
                        g.busy = true;
                        break j;
                    }
                    g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                }
            };
            match job {
                SaveJob::Write(seed, d) => write_state(seed, &d),
                SaveJob::Remove => {
                    let _ = std::fs::remove_file(def_state_path());
                }
            }
            m.lock().unwrap_or_else(|e| e.into_inner()).busy = false;
            cv.notify_all();
        });
        Saver { slot }
    }

    fn hand(&self, job: SaveJob) {
        let (m, cv) = &*self.slot;
        m.lock().unwrap_or_else(|e| e.into_inner()).job = Some(job);
        cv.notify_all();
    }

    /// Back once the last job handed over is on the disk (before the game shuts, before a state is read).
    pub fn flush(&self) {
        let (m, cv) = &*self.slot;
        let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
        while g.job.is_some() || g.busy {
            g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// The defense put away, if there is one (never in the tests: theirs is kept in the game).
fn load_defense() -> Option<crate::defense::Saved> {
    if cfg!(test) {
        return None;
    }
    // its state, or orders that still play the same defense
    std::fs::read_to_string(def_save_path())
        .ok()
        .and_then(|s| serde_json::from_str::<crate::defense::Saved>(&s).ok())
        .filter(|s| def_state_path().exists() || s.v == crate::defense::SAVE_V)
}

impl Game {
    pub fn new(demo: Demo) -> Game {
        let mut settings = Settings::load();
        crate::text::set_lang(&settings.lang);
        // the tests click their way through the screens: no first-time hints in their way
        if cfg!(test) {
            settings.hints = false;
        }
        let mut g = Game {
            demo,
            ui: Ui::new(),
            screen: Screen::Menu,
            overlays: vec![],
            settings,
            fade: 1.0,
            hint_shut: f32::MIN,
            next: None,
            quit: false,
            want_fullscreen: None,
            cam_note: None,
            army_sel: 0,
            army_top: 0,
            inspect: None,
            field_mouse: None,
            bg_wide: None,
            help_tab: 0,
            sheet_top: 0,
            profile: Profile::load(),
            ending: None,
            live: None,
            thumbs: vec![],
            pending_def: None,
            front: sim::data::frontiers().start.clone(),
            legacy: None,
            way: None,
            def_save: load_defense(),
            def_state: None,
            saver: Saver::new(),
            resuming: None,
        };
        g.apply_volume();
        g
    }

    pub fn apply_volume(&mut self) {
        #[cfg(feature = "audio")]
        if let Some(a) = &mut self.demo.audio {
            let s = &self.settings;
            a.set_volume(s.volume as f32 / 10.0, s.music_vol as f32 / 10.0, s.battle_vol as f32 / 10.0, s.ui_vol as f32 / 10.0);
        }
    }

    /// The class whose look the screen takes (the menu's is the Foundry's).
    pub fn class(&self) -> Class {
        match &self.screen {
            Screen::Leaders { class, .. } | Screen::Map { class, .. } => *class,
            _ => self.the_run().map(|r| r.class).unwrap_or(Class::Foundry),
        }
    }

    /// The run the screens speak of: the defense's own (its army, money, growth).
    pub fn the_run(&self) -> Option<&Run> {
        self.live.as_ref().map(|l| &l.d.run)
    }

    /// The battlefield is shown: the defense.
    pub fn on_field(&self) -> bool {
        matches!(self.screen, Screen::Defense)
    }

    /// Off to another screen, through black.
    pub fn go(&mut self, s: Screen) {
        self.next = Some(s);
    }

    /// The light of the picture (1 — full).
    pub fn light(&self) -> f32 {
        1.0 - self.fade * 0.85
    }

    /// The dip: darker toward the next screen, the switch at the bottom, lighter again.
    pub fn step_fade(&mut self, dt: f32) {
        if self.next.is_some() {
            self.fade = (self.fade + dt / 0.16).min(1.0);
            if self.fade >= 1.0 {
                if let Some(s) = self.next.take() {
                    self.enter(s);
                }
            }
        } else {
            self.fade = (self.fade - dt / 0.22).max(0.0);
        }
    }

    fn enter(&mut self, s: Screen) {
        self.ui.blocked = false;
        self.ui.entered = self.ui.t;
        if matches!(s, Screen::Menu | Screen::Class | Screen::Leaders { .. } | Screen::Map { .. }) {
            self.live = None;
        }
        if matches!(s, Screen::Defense) {
            if let Some((c, l, seed)) = self.pending_def.take() {
                let heat = self.profile.heat[c as usize].min(self.profile.heat_open[c as usize]);
                // (a frontier not open to the player: the first)
                if !self.profile.fronts_open().contains(&self.front.as_str()) {
                    self.front = sim::data::frontiers().start.clone();
                }
                // (a legacy not the leader's: none)
                let legacy = self.legacy.clone().filter(|k| self.profile.legacies(c, l).contains(k));
                // (a way not the leader's, or shut: none)
                let way = self.way.clone().filter(|k| self.profile.way_open(k) && sim::data::way(k).is_some_and(|w| w.leader == c.leader_keys()[l]));
                let mut live = Box::new(crate::defense::Live::new(c, l, seed, heat, self.profile.locked(), &self.front, legacy.as_deref(), way.as_deref()));
                live.begin(&mut self.demo);
                self.demo.view.speed = self.settings.speed.max(1);
                self.live = Some(live);
            }
        }
        self.screen = s;
    }

    /// A defense begun for a class's leader (the run of old is gone: docs/DEFENSE.md); the one put away is
    /// forgotten.
    pub fn new_defense(&mut self, class: Class, leader: usize) {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        self.pending_def = Some((class, leader, seed));
        self.forget_defense();
        self.go(Screen::Defense);
    }

    /// The defense going on put away (after every order and every wave broken, on the way to the menu, on quitting).
    pub fn save_defense(&mut self) {
        let Some(l) = self.live.as_deref() else { return };
        if l.d.over || !matches!(self.screen, Screen::Defense) {
            return;
        }
        let s = l.saved();
        let state = Box::new(l.d.clone());
        if cfg!(test) {
            self.def_state = Some(state);
        } else {
            let _ = std::fs::create_dir_all(data_dir());
            let _ = std::fs::write(def_save_path(), serde_json::to_string(&s).unwrap_or_default());
            self.saver.hand(SaveJob::Write(s.seed, state));
        }
        self.def_save = Some(s);
    }

    fn forget_defense(&mut self) {
        if !cfg!(test) {
            let _ = std::fs::remove_file(def_save_path());
            self.saver.hand(SaveJob::Remove);
        }
        self.def_save = None;
        self.def_state = None;
    }

    /// The defense put away taken up again: fought over in another thread while the screen waits (`tick` puts it
    /// in the picture when it is there).
    pub fn continue_defense(&mut self) {
        let Some(s) = self.def_save.clone() else { return };
        let done = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (tx, got) = std::sync::mpsc::channel();
        let (d, to) = (done.clone(), s.round);
        // its state as it stood (the last one written first); without one, its orders fought over
        self.saver.flush();
        let kept = self.def_state.take();
        std::thread::spawn(move || {
            let state = kept.map(|b| *b).or_else(|| if cfg!(test) { None } else { read_state(s.seed) });
            let _ = tx.send(crate::defense::Live::take_up(&s, state, &d).map(Box::new));
        });
        self.resuming = Some(Resuming { got, done, to });
        self.live = None;
        self.go(Screen::Defense);
    }

    /// The defense over (the core fallen, or given up): what it brought to the profile, its end's screen.
    pub fn finish_defense(&mut self) {
        self.forget_defense();
        let Some(l) = &self.live else { return };
        let d = &l.d;
        let victory = d.won;
        let (class, heat, broken, key) = (d.run.class, d.run.heat, d.broken, d.front.clone());
        let (leader, legacy) = (d.run.leader, d.legacy());
        // the trials met: their ways open, said once
        let met: Vec<String> = d.trials_met().into_iter().filter(|k| !self.profile.way_open(k)).map(str::to_string).collect();
        self.overlays.clear();
        self.finish(class, heat, broken, victory);
        // the record: the waves broken, Heat multiplying them
        let score = crate::defense::score(broken, heat);
        let c = class as usize;
        let new = score > self.profile.best[c].score;
        if new {
            self.profile.best[c] = Best { score, waves: broken, heat };
            self.profile.save();
        }
        let record = Some((score, self.profile.best[c].score, new));
        // the frontier: its record; held, the ones it leads to open
        let taken_now = self.live.as_deref().and_then(|l| l.front_taken.clone());
        let front = (!key.is_empty()).then(|| {
            let before = self.profile.fronts_open();
            let f = self.profile.fronts.entry(key.clone()).or_default();
            f.best = f.best.max(broken);
            let taken = victory && !f.held;
            f.held |= victory;
            let best = f.best;
            let mut opened: Vec<String> = self.profile.fronts_open().into_iter().filter(|k| !before.contains(k)).map(str::to_string).collect();
            self.profile.save();
            // (taken as the 15th wave broke: said then, said again)
            if let Some(o) = &taken_now {
                opened = o.clone();
            }
            (key, best, taken || taken_now.is_some(), opened)
        });
        // the map next shows the first frontier opened
        if let Some(k) = front.as_ref().and_then(|f| f.3.first()) {
            self.front = k.clone();
        }
        // the legacy: the leader's newest, once
        if let Some(k) = &legacy {
            let v = self.profile.legacy.entry(class.leader_keys()[leader].to_string()).or_default();
            v.retain(|x| x != k);
            v.insert(0, k.clone());
            v.truncate(LEGACY);
            self.profile.save();
        }
        if !met.is_empty() {
            self.profile.ways.extend(met.iter().cloned());
            self.profile.save();
        }
        if let Some(e) = &mut self.ending {
            e.record = record;
            e.front = front;
            e.legacy = legacy;
            e.ways = met;
        }
        self.go(Screen::End);
    }

    /// The frontier taken as soon as its 15th wave is broken in the picture (the defense may yet be left unfinished):
    /// held in the profile, the ones it leads to open, the wave's account says so.
    fn hold_front(&mut self) {
        let Some(l) = self.live.as_deref_mut() else { return };
        if l.d.front.is_empty() || l.shown_broken < crate::defense::HOLD || !l.d.won || l.front_taken.is_some() {
            return;
        }
        if self.profile.fronts.get(&l.d.front).is_some_and(|f| f.held) {
            l.front_taken = None;
            return;
        }
        let before = self.profile.fronts_open();
        let f = self.profile.fronts.entry(l.d.front.clone()).or_default();
        f.held = true;
        f.best = f.best.max(l.shown_broken);
        let opened = self.profile.fronts_open().into_iter().filter(|k| !before.contains(k)).map(str::to_string).collect();
        l.front_taken = Some(opened);
        self.profile.save();
        self.ui.sound("win");
    }

    pub fn surrender(&mut self) {
        if matches!(self.screen, Screen::Defense) {
            self.finish_defense();
        }
    }

    /// A run or a defense over: its experience (its battles or waves, its bosses, a win and its Heat) to the
    /// profile, what that opens, the next level of Heat if it was won at the highest.
    fn finish(&mut self, class: Class, heat: u8, fights: u32, victory: bool) {
        let u = sim::data::unlocks();
        let bosses = fights / run::BOSS_EVERY;
        let xp = u.xp.battle * fights + u.xp.boss * bosses + if victory { u.xp.win + u.xp.heat * heat as u32 } else { 0 };
        let before = self.profile.locked();
        let p = &mut self.profile;
        p.xp += xp;
        p.runs += 1;
        let c = class as usize;
        let mut heat_up = None;
        if victory {
            p.wins += 1;
            if heat >= p.heat_open[c] && (heat as usize) < run::HEAT.len() {
                p.heat_open[c] = heat + 1;
                heat_up = Some(heat + 1);
            }
        }
        let after = self.profile.locked();
        let opened = before.into_iter().filter(|k| !after.contains(k)).collect();
        self.ending = Some(Ending { xp, opened, heat_up, record: None, front: None, legacy: None, ways: vec![] });
        self.profile.save();
    }

    /// To the menu: the defense going on is put away (`save_defense`), to be taken up from the menu.
    pub fn back_to_menu(&mut self) {
        self.save_defense();
        self.resuming = None;
        self.overlays.clear();
        self.pending_def = None;
        self.live = None;
        self.go(Screen::Menu);
    }

    // ---------------------------------------------------------------- the frame

    /// The music the screen wants (`audio::MOODS`): the defense's own class's, a boss's while one stands on the field,
    /// the lull's; the end's silence under its sting; the menus' everywhere else.
    pub fn mood(&self) -> Option<&'static str> {
        match &self.screen {
            Screen::End => None,
            Screen::Defense => {
                let Some(l) = self.live.as_deref() else { return Some("menu") };
                if l.panel == crate::defense::Panel::Lull || l.d.lull.is_some() {
                    Some("lull")
                } else if l.d.boss_standing() {
                    Some("boss")
                } else {
                    Some(match l.class() {
                        Class::Foundry => "foundry",
                        Class::Swarm => "swarm",
                    })
                }
            }
            _ => Some("menu"),
        }
    }

    /// The battle's ticks (24 a second; only while a battle is on and not paused under an overlay); the music kept to
    /// the screen.
    pub fn tick(&mut self) {
        #[cfg(feature = "audio")]
        {
            let mood = self.mood();
            if let Some(a) = &mut self.demo.audio {
                a.music(mood);
            }
        }
        // a defense taken up again: in the picture once it has been fought over, stopped for the player to look
        if let Some(r) = &self.resuming {
            match r.got.try_recv() {
                Ok(Some(mut l)) => {
                    self.resuming = None;
                    l.begin(&mut self.demo);
                    self.demo.view.speed = self.settings.speed.max(1);
                    self.demo.view.paused = true;
                    self.live = Some(l);
                }
                // put away under other rules and no state to go by: forgotten, back to the menu
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.resuming = None;
                    self.forget_defense();
                    self.go(Screen::Menu);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let free = self.overlays.is_empty() && self.next.is_none();
        if free && matches!(self.screen, Screen::Defense) {
            // the defense: the record kept ahead of the picture, stopped under the trader's stall and the growth
            let mut over = false;
            if let Some(l) = self.live.as_deref_mut() {
                if l.panel == crate::defense::Panel::None {
                    l.feed(&mut self.demo);
                    self.demo.tick();
                }
                over = matches!(l.after(&mut self.demo, self.ui.t), Some(crate::defense::Do::Over));
                if !over && l.save_due() {
                    self.save_defense();
                }
            }
            self.hold_front();
            if over {
                self.finish_defense();
            }
        } else {
            #[cfg(feature = "audio")]
            if let Some(a) = &mut self.demo.audio {
                a.bed(false);
            }
        }
    }

    /// A key, as the window hands it over.
    pub fn key(&mut self, k: Key) {
        if k == Key::Esc {
            self.escape();
            return;
        }
        // F1: the help, from anywhere (again — closed)
        if k == Key::Help {
            if self.overlays.last() == Some(&Overlay::Help) {
                self.overlays.pop();
            } else {
                self.overlays.push(Overlay::Help);
                self.ui.opened = self.ui.t;
            }
            return;
        }
        self.ui.keys.push(k);
    }

    /// Esc: closes the uppermost overlay; in the defense lets go what is held, then opens the pause; in the menu does
    /// nothing; on the class, leader and map screens goes back.
    fn escape(&mut self) {
        if let Some(Overlay::Hint(h)) = self.overlays.last().copied() {
            self.hint_seen(h);
            return;
        }
        if self.overlays.pop().is_some() {
            self.demo.ui_sound("toggle");
            return;
        }
        // the defense: what is being placed, picked, bought let go; the trader's stall closed
        if let (Screen::Defense, Some(l)) = (&self.screen, self.live.as_deref_mut()) {
            if l.buying.take().is_some() || l.placing.take().is_some() || l.picked.take().is_some() {
                self.demo.ui_sound("toggle");
                return;
            }
            if l.panel == crate::defense::Panel::Trader {
                l.panel = crate::defense::Panel::None;
                self.demo.ui_sound("toggle");
                return;
            }
            // the lull: a module held put back, a finds' place let go, a deed's page or the field — back to the deeds
            if l.d.lull.is_some() {
                use crate::defense::{Page, Panel};
                if l.held.take().is_some() || l.taking.take().is_some() {
                    self.demo.ui_sound("toggle");
                    return;
                }
                if (l.panel == Panel::Lull && l.page != Page::Deeds) || l.panel == Panel::None {
                    l.open_lull();
                    self.demo.ui_sound("toggle");
                    return;
                }
            }
        }
        match self.screen {
            Screen::Menu => {}
            Screen::Class => self.go(Screen::Menu),
            Screen::Leaders { .. } => self.go(Screen::Class),
            Screen::Map { class, leader } => self.go(Screen::Leaders { class, chosen: leader }),
            Screen::End => self.back_to_menu(),
            _ => {
                self.overlays.push(Overlay::Pause);
                self.demo.ui_sound("toggle");
            }
        }
    }

    /// A first-time hint read: gone, and not shown again.
    pub fn hint_seen(&mut self, h: u8) {
        debug_assert!(h < HINTS);
        if self.overlays.last() == Some(&Overlay::Hint(h)) {
            self.overlays.pop();
        }
        self.settings.hints_seen |= 1 << h;
        self.settings.save();
        self.hint_shut = self.ui.t;
    }

    /// The first-time hint the screen has, if it has one; the defense's — the first lesson not yet read whose moment
    /// has come.
    pub fn hint_here(&self) -> Option<u8> {
        match self.screen {
            Screen::Leaders { .. } => Some(hint::LEADERS),
            Screen::Defense => self.lesson(),
            _ => None,
        }
    }

    /// The defense's lesson due now: the first two at once, those about a panel just open while it is, the rest each
    /// as its moment comes and `LESSON_GAP` after the last one read.
    fn lesson(&self) -> Option<u8> {
        use crate::defense::Panel;
        let l = self.live.as_deref()?;
        let d = &l.d;
        let seen = |h: u8| self.settings.hints_seen & (1 << h) != 0;
        let rested = self.ui.t - self.hint_shut >= LESSON_GAP;
        let fought = l.shown_broken >= 1 && l.panel == Panel::None;
        let army = match l.class() {
            sim::run::Class::Foundry => d.castable().iter().any(|k| d.can_cast(k)),
            sim::run::Class::Swarm => d.bt.points_of(0) >= d.run.limit(),
        };
        let shut_way = sim::data::ways_of(d.leader()).iter().any(|w| !self.profile.way_open(&w.key));
        let lessons = [
            (hint::DEFENSE, true),
            (hint::BUILD, true),
            (hint::LULL, l.panel == Panel::Lull),
            (hint::GROWTH, l.panel == Panel::Growth),
            (hint::TRADER, d.shop.is_some() && l.panel == Panel::None),
            (hint::BROKEN, l.told.is_some() && l.panel == Panel::None),
            (hint::RUIN, rested && l.panel == Panel::None && d.buildings.iter().any(|b| b.ruined)),
            (hint::UPGRADE, rested && fought && (0..d.buildings.len()).any(|b| !d.buildings[b].ruined && d.buildings[b].level < sim::defense::MAX_LEVEL && d.run.money >= d.upgrade_price(b))),
            (hint::ARMY, rested && fought && army),
            (hint::CHARGE, rested && fought && d.can_charge()),
            (hint::TRIALS, rested && l.shown_broken >= 2 && l.panel == Panel::None && shut_way),
        ];
        lessons.into_iter().find(|&(h, now)| now && !seen(h)).map(|(h, _)| h)
    }

    /// A roster opened to look at: its title, its rows, the one picked first.
    pub fn open_inspect(&mut self, title: String, items: Vec<crate::screens::SheetItem>, sel: usize) {
        self.army_sel = sel.min(items.len().saturating_sub(1));
        self.army_top = self.army_sel.saturating_sub(crate::screens::ARMY_ROWS / 2);
        self.sheet_top = 0;
        self.inspect = Some((title, items));
        self.overlays.push(Overlay::Inspect);
        self.ui.opened = self.ui.t;
    }

    /// The camera: C on and off, the wheel and + / − nearer and farther (down to the whole field).
    pub fn camera_keys(&mut self) {
        if !self.overlays.is_empty() || self.next.is_some() {
            return;
        }
        let key = |g: &mut Game, k: Key| g.ui.keys.contains(&k);
        let now = self.settings.cam_level();
        let mut want = now;
        if key(self, Key::C) {
            want = if now > 0 { 0 } else { self.settings.zoom.clamp(1, 4) };
        }
        let steps = self.ui.wheel + key(self, Key::ZoomIn) as i32 - key(self, Key::ZoomOut) as i32;
        if steps != 0 {
            want = (now as i32 + steps).clamp(0, 4) as u8;
        }
        if want != now || steps != 0 {
            self.settings.set_cam_level(want);
            self.settings.save();
            self.cam_note = Some(self.ui.t);
            if want != now {
                self.demo.ui_sound("toggle");
            }
        }
    }

    /// The interface sounds the frame asked for.
    pub fn play_sounds(&mut self) {
        for s in std::mem::take(&mut self.ui.sounds) {
            self.demo.ui_sound(s);
        }
    }
}
