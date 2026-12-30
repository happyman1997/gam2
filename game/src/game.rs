//! The game: the screens one after another — the menu, the class, the leader, then the run: the fork of roads, a
//! battle, its spoils, the trader, an event, the camp, the end of the run — with the pause, the settings and the
//! army over any of them. A screen is a state here; how it looks is screens.rs. Between two screens the picture
//! dips through black for a moment.
//!
//! The run is sim::run (deterministic, saved after every step: «Продолжить» in the menu takes it up again). A
//! battle of the run is played back by the same machinery as the demo's (playback.rs, render.rs).

use crate::playback;
use crate::render;
use crate::ui::{Key, Ui};
use crate::Demo;
use serde::{Deserialize, Serialize};
use sim::run::{self, Class, Node, Reward, Run, Shop};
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

/// The first-time hints, a bit each in `Settings::hints_seen`: the leaders' screen, the run's (the fork, a battle, the
/// spoils, the trader, the camp), then the defense's lessons — they come up one at a time as what each tells of first
/// happens, so that the first defense teaches itself.
pub mod hint {
    pub const LEADERS: u8 = 0;
    pub const FORK: u8 = 1;
    pub const BATTLE: u8 = 2;
    pub const SPOILS: u8 = 3;
    pub const SHOP: u8 = 4;
    pub const CAMP: u8 = 5;
    /// The core and the waves; the buildings at the bottom (right after it).
    pub const DEFENSE: u8 = 6;
    pub const BUILD: u8 = 7;
    /// The first wave's account.
    pub const BROKEN: u8 = 8;
    /// Money enough for a level.
    pub const UPGRADE: u8 = 9;
    /// A building in ruins.
    pub const RUIN: u8 = 10;
    /// The Foundry's casting (a golem can be cast), the swarm's limit (full).
    pub const ARMY: u8 = 11;
    /// The charge and the call, once a wave is broken and the charge is ready.
    pub const CHARGE: u8 = 12;
    pub const TRADER: u8 = 13;
    pub const GROWTH: u8 = 14;
    pub const LULL: u8 = 15;
    /// The hero's trials, a way of his still shut.
    pub const TRIALS: u8 = 16;
}
pub const HINTS: u8 = 17;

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

/// Where the game keeps the player's things: %APPDATA%\gam2 on Windows (elsewhere ~/.local/share/gam2).
pub fn data_dir() -> PathBuf {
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

fn save_path() -> PathBuf {
    data_dir().join("run.json")
}

pub fn load_run() -> Option<Run> {
    std::fs::read_to_string(save_path()).ok().and_then(|s| serde_json::from_str(&s).ok())
}

/// What the player has made of all the runs (profile.json beside the settings): the experience that opens what was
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

/// What an event's option came to: the lines said (each good or bad), then what is left — the spoils to choose, an
/// ambush to fight.
#[derive(Clone)]
pub struct EventDone {
    pub said: Vec<(String, bool)>,
    pub rewards: Vec<Reward>,
    pub fight: Option<Node>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CampStage {
    Choose,
    Pick,
    Done,
    /// The Foundry's workshop at the camp: modules moved between golems, melted into others; `held` — the module
    /// picked up (member, cell).
    Workshop { held: Option<(usize, usize)> },
}

pub enum Screen {
    Menu,
    Class,
    Leaders { class: Class, chosen: usize },
    /// The map of the frontiers (docs/DEFENSE.md, «Рубежи»): the frontier to defend with the leader chosen
    /// (`Game::front`).
    Map { class: Class, leader: usize },
    Fork,
    Battle { node: Node },
    /// The spoils: each with whether it was taken; `pick` — the find being chosen from.
    Rewards { list: Vec<(Reward, bool)>, pick: Option<usize> },
    Shop(Shop),
    /// An event; `done` — what came of the option taken.
    Event { id: usize, done: Option<EventDone> },
    Camp { stage: CampStage, said: String },
    /// The defense (docs/DEFENSE.md): the endless battle at the base, `Game::live`.
    Defense,
    End { victory: bool },
}

/// A module or a mutation on its way to where it goes: from the spoils (which reward) or the trader (which good).
#[derive(Clone, Debug)]
pub struct Targeting {
    pub offer: sim::run::Offer,
    pub from: From,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    Reward(usize),
    Shop(usize),
    /// The trader's whetting (a golem to pick).
    Whet,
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

/// What a battle came to: how long, how many of the enemy fell, ours lost (a body, how many, broken — a golem —
/// or dead), the one of ours who killed most.
#[derive(Clone)]
pub struct Summary {
    pub rounds: u32,
    pub kills: u32,
    pub lost: Vec<(sim::model::Template, usize, bool)>,
    pub best: Option<(sim::model::Template, u32)>,
}

pub struct Game {
    pub demo: Demo,
    pub ui: Ui,
    pub screen: Screen,
    pub overlays: Vec<Overlay>,
    pub run: Option<Run>,
    /// The Hive's three mutations, drawn when the swarm chose them at its camp (CONCEPT.md, «Улей»).
    pub hive: Vec<sim::run::Offer>,
    pub settings: Settings,
    /// How dark the picture is (a dip between screens), and the screen to go to at the bottom of the dip.
    pub(crate) fade: f32,
    /// When the last first-time hint was put away (the interface's clock): the defense's next lesson waits.
    pub hint_shut: f32,
    pub(crate) next: Option<Screen>,
    pub quit: bool,
    /// The window should go full screen (true) or windowed (false).
    pub want_fullscreen: Option<bool>,
    /// The saved run, if there is one (for «Продолжить»).
    pub saved: Option<(u32, Class)>,
    /// The currency as last drawn, and the changes floating up from it: (when, how much).
    pub(crate) money_seen: Option<i32>,
    pub(crate) floats: Vec<(f32, i32)>,
    /// Work for the moment the shutters are shut (it takes a few battles played out, a tenth of a second or two:
    /// done there, it shows as no stall): a run to begin, the next fork to build.
    pending_run: Option<(Class, usize, u64)>,
    fork_due: bool,
    /// A module or a mutation being given a place (over the screen, under the overlays).
    pub targeting: Option<Targeting>,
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
    /// The bodies of the battle being watched, in its units' order (ours, then the enemy's).
    pub battle_bodies: Vec<sim::model::Template>,
    /// What the last battle came to, for the spoils' screen.
    pub summary: Option<Summary>,
    /// The help's page.
    pub help_tab: usize,
    /// How far down the picked body's sheet is scrolled (lines).
    pub sheet_top: usize,
    /// The player's experience and Heat, kept between runs.
    pub profile: Profile,
    /// What the run that just ended brought (for the end's screen).
    pub ending: Option<Ending>,
    /// The trader's stall shows the army's artifacts (and the swarm's mutations) to sell, not the goods.
    pub shop_sell: bool,
    /// Whose spoils the spoils' screen shows: a battle's, an event's, a lost ambush's.
    pub spoils: Spoils,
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
    /// The defense being taken up again in another thread: what it will hand over, the round it has come to, the
    /// round it goes to.
    pub resuming: Option<Resuming>,
}

/// A defense being fought over again to where it was put away.
pub struct Resuming {
    pub got: std::sync::mpsc::Receiver<Box<crate::defense::Live>>,
    pub done: std::sync::Arc<std::sync::atomic::AtomicU32>,
    pub to: u32,
}

fn def_save_path() -> PathBuf {
    data_dir().join("defense.json")
}

/// The defense put away, if there is one (never in the tests: theirs is kept in the game).
fn load_defense() -> Option<crate::defense::Saved> {
    if cfg!(test) {
        return None;
    }
    std::fs::read_to_string(def_save_path()).ok().and_then(|s| serde_json::from_str::<crate::defense::Saved>(&s).ok()).filter(|s| s.v == crate::defense::SAVE_V)
}

/// Where the spoils on the spoils' screen came from.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Spoils {
    #[default]
    Battle,
    Event,
    /// An ambush lost: no spoils but what woke, the run goes on.
    Retreat,
}

impl Game {
    pub fn new(demo: Demo) -> Game {
        let mut settings = Settings::load();
        crate::text::set_lang(&settings.lang);
        // the tests click their way through the screens: no first-time hints in their way
        if cfg!(test) {
            settings.hints = false;
        }
        let saved = load_run().filter(|r| r.over.is_none()).map(|r| (r.next_fight(), r.class));
        let mut g = Game {
            demo,
            ui: Ui::new(),
            screen: Screen::Menu,
            overlays: vec![],
            run: None,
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
            battle_bodies: vec![],
            summary: None,
            hive: vec![],
            help_tab: 0,
            sheet_top: 0,
            saved,
            money_seen: None,
            floats: vec![],
            pending_run: None,
            fork_due: false,
            targeting: None,
            profile: Profile::load(),
            ending: None,
            shop_sell: false,
            spoils: Spoils::Battle,
            live: None,
            thumbs: vec![],
            pending_def: None,
            front: sim::data::frontiers().start.clone(),
            legacy: None,
            way: None,
            def_save: load_defense(),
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

    /// The run the screens speak of: a run's, or the defense's own.
    pub fn the_run(&self) -> Option<&Run> {
        self.run.as_ref().or(self.live.as_ref().map(|l| &l.d.run))
    }

    pub fn in_battle(&self) -> bool {
        matches!(self.screen, Screen::Battle { .. })
    }

    /// A battle's field is shown: a run's battle or the defense.
    pub fn on_field(&self) -> bool {
        matches!(self.screen, Screen::Battle { .. } | Screen::Defense)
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

    /// The place-picking given up: back to the find it came from (the trader's goods stay as they were).
    pub fn cancel_target(&mut self) {
        if let Some(tg) = self.targeting.take() {
            if let (From::Reward(i), Screen::Rewards { pick, .. }) = (tg.from, &mut self.screen) {
                *pick = Some(i);
                self.ui.opened = self.ui.t;
            }
        }
    }

    fn enter(&mut self, s: Screen) {
        self.ui.blocked = false;
        self.targeting = None;
        self.ui.entered = self.ui.t;
        if let Screen::Battle { node } = &s {
            self.start_battle(node.clone());
        }
        if matches!(s, Screen::Menu | Screen::Class | Screen::Leaders { .. } | Screen::Map { .. }) {
            self.money_seen = None;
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
                self.battle_bodies = vec![];
                self.live = Some(live);
            }
        }
        if matches!(s, Screen::Shop(_)) {
            self.shop_sell = false;
        }
        if matches!(s, Screen::Fork) {
            if let Some((c, l, seed)) = self.pending_run.take() {
                let heat = self.profile.heat[c as usize].min(self.profile.heat_open[c as usize]);
                self.run = Some(Run::start(c, l, seed, heat, self.profile.locked()));
            }
            if std::mem::take(&mut self.fork_due) {
                if let Some(run) = &mut self.run {
                    run.fork();
                }
            }
            self.save();
        }
        self.screen = s;
    }

    pub fn save(&mut self) {
        if let Some(r) = &self.run {
            let _ = std::fs::create_dir_all(data_dir());
            let _ = std::fs::write(save_path(), serde_json::to_string(r).unwrap_or_default());
            self.saved = Some((r.next_fight(), r.class));
        }
    }

    fn forget_save(&mut self) {
        let _ = std::fs::remove_file(save_path());
        self.saved = None;
    }

    // ---------------------------------------------------------------- the run's steps

    pub fn new_run(&mut self, class: Class, leader: usize) {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        self.pending_run = Some((class, leader, seed));
        self.go(Screen::Fork);
    }

    /// A defense begun for a class's leader (the run of old is gone: docs/DEFENSE.md); the one put away is
    /// forgotten.
    pub fn new_defense(&mut self, class: Class, leader: usize) {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        self.pending_def = Some((class, leader, seed));
        self.run = None;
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
        if !cfg!(test) {
            let _ = std::fs::create_dir_all(data_dir());
            let _ = std::fs::write(def_save_path(), serde_json::to_string(&s).unwrap_or_default());
        }
        self.def_save = Some(s);
    }

    fn forget_defense(&mut self) {
        if !cfg!(test) {
            let _ = std::fs::remove_file(def_save_path());
        }
        self.def_save = None;
    }

    /// The defense put away taken up again: fought over in another thread while the screen waits (`tick` puts it
    /// in the picture when it is there).
    pub fn continue_defense(&mut self) {
        let Some(s) = self.def_save.clone() else { return };
        let done = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (tx, got) = std::sync::mpsc::channel();
        let (d, to) = (done.clone(), s.round);
        std::thread::spawn(move || {
            let _ = tx.send(Box::new(crate::defense::Live::resume(&s, &d)));
        });
        self.resuming = Some(Resuming { got, done, to });
        self.run = None;
        self.live = None;
        self.go(Screen::Defense);
    }

    /// The defense over (the core fallen, or given up): what it brought to the profile, its end's screen.
    pub fn finish_defense(&mut self) {
        self.forget_defense();
        let Some(l) = &self.live else { return };
        let d = &l.d;
        let victory = d.broken >= crate::defense::HOLD;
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
        self.go(Screen::End { victory });
    }

    /// The frontier taken as soon as its 15th wave is broken in the picture (the defense may yet be left unfinished):
    /// held in the profile, the ones it leads to open, the wave's account says so.
    fn hold_front(&mut self) {
        let Some(l) = self.live.as_deref_mut() else { return };
        if l.d.front.is_empty() || l.shown_broken < crate::defense::HOLD || l.front_taken.is_some() {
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

    pub fn continue_run(&mut self) {
        if let Some(r) = load_run() {
            self.run = Some(r);
            self.go(Screen::Fork);
        }
    }

    /// A road taken at the fork.
    pub fn take_road(&mut self, i: usize) {
        let Some(run) = &mut self.run else { return };
        let Some(node) = run.path.get(i).cloned() else { return };
        let s = match node.kind {
            run::Kind::Merchant => Screen::Shop(run.shop()),
            run::Kind::Event => Screen::Event { id: node.event, done: None },
            run::Kind::Camp => Screen::Camp { stage: CampStage::Choose, said: String::new() },
            _ => Screen::Battle { node },
        };
        self.hive.clear();
        self.go(s);
    }

    fn start_battle(&mut self, node: Node) {
        let Some(run) = &mut self.run else { return };
        let (me, _) = run.fighters();
        let seed = run.battle_seed();
        let mut rec = playback::record_in(seed, &me, &node.enemy, node.weather);
        rec.affix = node.affix;
        rec.affix2 = node.affix2;
        rec.ground = match node.kind {
            run::Kind::Elite | run::Kind::Ambush => 1,
            run::Kind::Boss => 2,
            _ => 0,
        };
        self.battle_bodies = me.iter().chain(node.enemy.iter()).cloned().collect();
        self.demo.load(rec);
        self.demo.view.speed = self.settings.speed.max(1);
        let won = self.demo.rec.outcome.winner == Some(0);
        let key = match (won, node.kind) {
            (true, _) => "battle.loot",
            (false, run::Kind::Ambush) => "battle.retreat",
            (false, _) => "battle.end",
        };
        self.demo.view.end = Some((crate::text::t(key), "Enter".to_string()));
    }

    /// The battle watched to its end: the losses stay, the spoils — or the end of the run.
    pub fn battle_done(&mut self) {
        let Screen::Battle { node } = &self.screen else { return };
        let node = node.clone();
        let Some(run) = &mut self.run else { return };
        let res = run::BattleResult {
            won: self.demo.rec.outcome.winner == Some(0),
            dead: self.demo.rec.dead0.clone(),
            kills: self.demo.rec.kills1,
            foe_kills: self.demo.rec.foe_kills.clone(),
            eaten: self.demo.rec.eaten.clone(),
            marks: self.demo.rec.marks.clone(),
        };
        // the battle's summary, read before its losses are taken from the army: who fell (the leader always comes
        // back), who killed most
        let (fighters, idx) = run.fighters();
        let mut lost: Vec<(sim::model::Template, usize, bool)> = vec![];
        for &d in &res.dead {
            let Some(&m) = idx.get(d) else { continue };
            if run.is_leader(&run.army[m]) {
                continue;
            }
            let t = run.army[m].t.clone();
            let broken = run.class == run::Class::Foundry;
            match lost.iter_mut().find(|(x, _, _)| x.name == t.name) {
                Some(l) => l.1 += 1,
                None => lost.push((t, 1, broken)),
            }
        }
        let rec = &self.demo.rec;
        let best = (0..fighters.len().min(rec.kills.len())).filter(|&i| rec.kills[i] > 0).max_by_key(|&i| (rec.kills[i], std::cmp::Reverse(i))).map(|i| (fighters[i].clone(), rec.kills[i]));
        self.summary = Some(Summary { rounds: rec.outcome.rounds, kills: res.kills, lost, best });
        self.spoils = if !res.won && node.kind == run::Kind::Ambush { Spoils::Retreat } else { Spoils::Battle };
        let rewards = run.after_battle(&node, &res);
        if run.over == Some(false) {
            self.forget_save();
            self.finish_run(false);
            self.go(Screen::End { victory: false });
        } else {
            self.go(Screen::Rewards { list: rewards.into_iter().map(|r| (r, false)).collect(), pick: None });
        }
    }

    /// From the spoils on: the next fork, or the run's end after the last boss.
    pub fn leave_rewards(&mut self) {
        let Some(run) = &mut self.run else { return };
        if run.over == Some(true) {
            self.forget_save();
            self.finish_run(true);
            self.go(Screen::End { victory: true });
        } else {
            self.fork_due = true;
            self.go(Screen::Fork);
        }
    }

    /// A stop (the trader, an event, the camp) left: the next fork is battles only.
    pub fn leave_stop(&mut self) {
        if let Some(run) = &mut self.run {
            run.stopped = true;
        }
        self.fork_due = true;
        self.go(Screen::Fork);
    }

    pub fn surrender(&mut self) {
        if matches!(self.screen, Screen::Defense) {
            self.finish_defense();
            return;
        }
        if let Some(run) = &mut self.run {
            run.over = Some(false);
        }
        self.overlays.clear();
        self.forget_save();
        self.finish_run(false);
        self.go(Screen::End { victory: false });
    }

    /// A run over: its experience to the profile, what that opens, the next level of Heat if it was won at the highest.
    fn finish_run(&mut self, victory: bool) {
        let Some(run) = &self.run else { return };
        let (class, heat, fight) = (run.class, run.heat, run.fight);
        self.finish(class, heat, fight, victory);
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

    /// An event left: to its ambush, to the spoils it gave to choose, or on to the next fork.
    pub fn leave_event(&mut self) {
        let Screen::Event { done: Some(d), .. } = &self.screen else {
            self.leave_stop();
            return;
        };
        let d = d.clone();
        if let Some(node) = d.fight {
            self.go(Screen::Battle { node });
        } else if !d.rewards.is_empty() {
            self.summary = None;
            self.spoils = Spoils::Event;
            self.go(Screen::Rewards { list: d.rewards.into_iter().map(|r| (r, false)).collect(), pick: None });
        } else {
            self.leave_stop();
        }
    }

    /// To the menu. The run stays as it was saved when its last fork came up: saving in the middle of a step (after
    /// an event's choice, at the trader's) would bring that same fork back, its event or trader to take again; a
    /// step left halfway is replayed from the fork — the same, the run is deterministic.
    pub fn back_to_menu(&mut self) {
        self.save_defense();
        self.resuming = None;
        self.overlays.clear();
        self.targeting = None;
        self.pending_run = None;
        self.fork_due = false;
        self.pending_def = None;
        self.run = None;
        self.live = None;
        self.go(Screen::Menu);
    }

    // ---------------------------------------------------------------- the frame

    /// The music the screen wants (`audio::MOODS`): the defense's own class's, a boss's while one stands on the field,
    /// the lull's; the end's silence under its sting; the menus' everywhere else.
    pub fn mood(&self) -> Option<&'static str> {
        match &self.screen {
            Screen::End { .. } => None,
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
            Screen::Battle { .. } => Some(match self.class() {
                Class::Foundry => "foundry",
                Class::Swarm => "swarm",
            }),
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
            if let Ok(mut l) = r.got.try_recv() {
                self.resuming = None;
                l.begin(&mut self.demo);
                self.demo.view.speed = self.settings.speed.max(1);
                self.demo.view.paused = true;
                self.battle_bodies = vec![];
                self.live = Some(l);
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
        } else if self.in_battle() && free {
            self.demo.tick();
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

    /// Esc: closes the uppermost overlay; on a screen of the run (and in battle) opens the pause; in the menu does
    /// nothing; on the class or leader screens goes back.
    fn escape(&mut self) {
        if let Some(Overlay::Hint(h)) = self.overlays.last().copied() {
            self.hint_seen(h);
            return;
        }
        if self.overlays.pop().is_some() {
            self.demo.ui_sound("toggle");
            return;
        }
        if self.targeting.is_some() {
            self.cancel_target();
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
        if let Screen::Rewards { pick: pick @ Some(_), .. } = &mut self.screen {
            *pick = None;
            self.demo.ui_sound("toggle");
            return;
        }
        // the workshop: the module held put back, else back to the camp's choice
        if let Screen::Camp { stage: stage @ CampStage::Workshop { .. }, said } = &mut self.screen {
            *stage = match *stage {
                CampStage::Workshop { held: Some(_) } => CampStage::Workshop { held: None },
                _ if said.is_empty() => CampStage::Choose,
                _ => CampStage::Done,
            };
            self.demo.ui_sound("toggle");
            return;
        }
        match self.screen {
            Screen::Menu => {}
            Screen::Class => self.go(Screen::Menu),
            Screen::Leaders { .. } => self.go(Screen::Class),
            Screen::Map { class, leader } => self.go(Screen::Leaders { class, chosen: leader }),
            Screen::End { .. } => self.back_to_menu(),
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
            Screen::Fork => Some(hint::FORK),
            Screen::Battle { .. } => Some(hint::BATTLE),
            Screen::Rewards { pick: None, .. } => Some(hint::SPOILS),
            Screen::Shop(_) => Some(hint::SHOP),
            Screen::Camp { .. } => Some(hint::CAMP),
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
            sim::run::Class::Foundry => sim::defense::CASTABLE.iter().any(|k| d.can_cast(k)),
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

    /// The fighter under the mouse on the battlefield, if there is one standing there.
    fn fighter_at(&self) -> Option<usize> {
        let (fx, fy) = self.field_mouse?;
        let rec = &self.demo.rec;
        let shown = rec.shown(self.demo.view.frame.min((rec.frames() - 1) as f32));
        shown
            .iter()
            .filter(|s| s.pose != playback::Pose::Dead && s.id < rec.units.len())
            .filter(|s| {
                let u = &rec.units[s.id];
                let (hw, top) = if u.fp >= 2 || u.leader { (40.0, 90.0) } else { (16.0, 40.0) };
                fx >= s.x - hw && fx <= s.x + hw && fy >= s.y - top && fy <= s.y + 6.0
            })
            .min_by(|a, b| {
                let d = |s: &&playback::Shown| (s.x - fx).powi(2) + (s.y - 20.0 - fy).powi(2);
                d(a).total_cmp(&d(b))
            })
            .map(|s| s.id)
    }

    /// Every fighter of the battle as a roster (ours first, the enemy's after; the fallen last of each), each with
    /// how it stands now; and the row of `pick`.
    fn battle_items(&self, pick: usize) -> (Vec<crate::screens::SheetItem>, usize) {
        use crate::text::{t, tf};
        let rec = &self.demo.rec;
        let f = (self.demo.view.frame as i32).clamp(0, rec.frames() - 1);
        let round = &rec.rounds[(f / playback::FR) as usize];
        let mut rows: Vec<(usize, crate::screens::SheetItem, bool)> = vec![];
        for (id, u) in rec.units.iter().enumerate() {
            let body = self.battle_bodies.get(id).cloned().unwrap_or_else(|| {
                // one hatched in the battle: a larva
                let mut l = sim::data::rabochaya();
                l.name = u.name.clone().into();
                l
            });
            let st = round.before.get(id).copied().unwrap_or_default();
            let present = st.present;
            if !present && st.alive {
                continue; // not on the field (yet, or any more)
            }
            let mut it = crate::screens::SheetItem::of(&body, 1, u.side == 1);
            let fallen = !st.alive;
            it.state = Some(if fallen {
                (t("sheet.fallen"), crate::ui::RED)
            } else {
                (tf("sheet.now", &[("hp", &st.hp.max(0)), ("max", &body.hp)]), if st.hp * 3 < body.hp { crate::ui::RED } else { crate::ui::INK })
            });
            rows.push((id, it, fallen));
        }
        rows.sort_by_key(|(id, it, fallen)| (it.foe, *fallen, *id));
        let sel = rows.iter().position(|(id, _, _)| *id == pick).unwrap_or(0);
        (rows.into_iter().map(|(_, it, _)| it).collect(), sel)
    }

    /// The battle's own controls (its speed buttons, the end plate's button, its keys).
    pub fn battle_input(&mut self) {
        if !self.overlays.is_empty() || self.next.is_some() {
            self.demo.view.hover = None;
            return;
        }
        let (mx, my) = (self.ui.gx, self.ui.gy);
        let b = render::button_at(&self.demo.rec, &self.demo.view, mx, my, self.ui.cw, self.ui.ch);
        self.demo.view.hover = b;
        let ended = self.demo.view.frame as i32 >= self.demo.rec.frames() + 12;
        let clicked = if self.ui.released { b } else { None };
        let key = |g: &mut Game, k: Key| g.ui.keys.contains(&k);
        if clicked == Some(render::Button::Pause) || key(self, Key::Space) {
            self.demo.view.paused = !self.demo.view.paused;
            self.demo.ui_sound("toggle");
        }
        if clicked == Some(render::Button::Speed) || key(self, Key::Tab) {
            self.demo.view.speed = match self.demo.view.speed {
                1 => 2,
                2 => 4,
                _ => 1,
            };
            self.demo.view.paused = false;
            self.demo.ui_sound("toggle");
        }
        if clicked == Some(render::Button::ToEnd) || key(self, Key::End) {
            self.demo.view.frame = (self.demo.rec.frames() - 1) as f32;
            self.demo.ui_sound("click");
        }
        // a click on a fighter (not on a button): its sheet, and every fighter of the battle beside it
        let on_field = b.is_none() && my > 34;
        let left = self.ui.released && on_field;
        let right = self.ui.rreleased_at() && on_field;
        if left || right {
            if let Some(id) = self.fighter_at() {
                let (items, sel) = self.battle_items(id);
                self.demo.ui_sound("toggle");
                self.open_inspect(crate::text::t("inspect.battle"), items, sel);
                return;
            }
        }
        self.camera_keys();
        if ended && (clicked == Some(render::Button::NewBattle) || key(self, Key::Enter) || key(self, Key::R)) {
            self.demo.ui_sound("click");
            self.battle_done();
        }
        self.ui.keys.clear();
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
