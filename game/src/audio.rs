//! Sound: kira plays the demo's sounds (all CC0 — game/assets/sfx, made by tools/audio/sfx_build.py). Each game
//! sound has a few variants; one is picked at random and played a touch higher or lower, panned to where it happens on
//! the field, so a hundred bites don't sound like one. A limiter on the output keeps a pile of blows from clipping.
//! The music (CC0 too — game/assets/music, made by tools/audio/music_build.py) is streamed from disk: a mood's tracks
//! in turn, the moods crossfading as the screen changes (`Audio::music`).

use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::sound::{FromFileError, PlaybackState};
use kira::effect::compressor::CompressorBuilder;
use kira::track::MainTrackBuilder;
use kira::{AudioManager, AudioManagerSettings, DefaultBackend, Decibels, Panning, PlaybackRate, Tween};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// How long one mood's music fades into another's.
const CROSSFADE: Duration = Duration::from_millis(2500);

/// Every sound a little under its file's level: room for several at once before the limiter has to step in.
const HEADROOM: f32 = -4.0;

pub struct Audio {
    mgr: AudioManager<DefaultBackend>,
    sounds: HashMap<String, Vec<StaticSoundData>>,
    seed: u64,
    bed: Option<StaticSoundHandle>,
    /// The battle's sounds and the interface's, in dB under the whole (the settings' two lower sliders).
    battle_db: f32,
    ui_db: f32,
    music: Music,
}

/// The music: each mood's tracks (music.json), the mood playing, its track and where each mood goes on from.
struct Music {
    moods: HashMap<String, Vec<PathBuf>>,
    mood: Option<String>,
    next: HashMap<String, usize>,
    track: Option<StreamingSoundHandle<FromFileError>>,
    db: f32,
}

impl Music {
    fn load(root: &std::path::Path) -> Music {
        let moods = std::fs::read_to_string(root.join("music").join("music.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<HashMap<String, Vec<String>>>(&t).ok())
            .map(|m| m.into_iter().map(|(k, v)| (k, v.into_iter().map(|f| root.join(f)).collect())).collect())
            .unwrap_or_default();
        Music { moods, mood: None, next: HashMap::new(), track: None, db: 0.0 }
    }
}

/// A slider's 0..1 as dB: a little steeper than the plain law, so its lower notches are quiet indeed; 0 — silence.
fn db(v: f32) -> f32 {
    if v <= 0.001 {
        -80.0
    } else {
        20.0 * v.log10() * 1.5
    }
}

impl Audio {
    /// None when there is no sound device or no sounds — the demo plays on silent.
    pub fn new() -> Option<Self> {
        let root = crate::assets::dir();
        let text = std::fs::read_to_string(root.join("sfx").join("sfx.json")).ok()?;
        let m: serde_json::Value = serde_json::from_str(&text).ok()?;
        let mut sounds = HashMap::new();
        for (name, files) in m.as_object()? {
            let v: Vec<StaticSoundData> = files
                .as_array()?
                .iter()
                .filter_map(|f| StaticSoundData::from_file(root.join(f.as_str()?)).ok())
                .collect();
            if !v.is_empty() {
                sounds.insert(name.clone(), v);
            }
        }
        // the limiter: whatever piles up past −4 dB is held there (fast to catch a blow, slow to let go, so it does
        // not pump), so a volley that kills five at once is loud but never cracks; with HEADROOM it acts only on the
        // peaks of a volley (a few per cent of a battle), not on the battle itself
        let limiter = CompressorBuilder::new()
            .threshold(-4.0)
            .ratio(20.0)
            .attack_duration(Duration::from_millis(1))
            .release_duration(Duration::from_millis(150));
        let settings = AudioManagerSettings { main_track_builder: MainTrackBuilder::new().with_effect(limiter), ..Default::default() };
        let mgr = AudioManager::<DefaultBackend>::new(settings).ok()?;
        let music = Music::load(&root);
        Some(Audio { mgr, sounds, seed: 0x2545_f491_4f6c_dd1d, bed: None, battle_db: 0.0, ui_db: 0.0, music })
    }

    /// The loudness, each 0..1 (the settings' sliders): the whole game's on the main track (under the limiter's
    /// input), the music's on its track, the battle's and the interface's on each sound of theirs (the battle's bed at
    /// once).
    pub fn set_volume(&mut self, all: f32, music: f32, battle: f32, ui: f32) {
        self.mgr.main_track().set_volume(Decibels(db(all)), Tween::default());
        self.battle_db = db(battle);
        self.ui_db = db(ui);
        self.music.db = db(music);
        if let Some(h) = &mut self.bed {
            h.set_volume(Decibels(HEADROOM + self.battle_db), Tween::default());
        }
        if let Some(h) = &mut self.music.track {
            h.set_volume(Decibels(HEADROOM + self.music.db), Tween::default());
        }
    }

    /// The music the screen wants (a mood of music.json, none — silence), asked every frame: another mood fades the
    /// track playing out and its own next track in; a track played out gives way to the next of its mood.
    pub fn music(&mut self, mood: Option<&str>) {
        let m = &mut self.music;
        let same = m.mood.as_deref() == mood;
        let ended = m.track.as_ref().is_some_and(|h| h.state() == PlaybackState::Stopped);
        if same && !ended {
            return;
        }
        if let Some(mut h) = m.track.take() {
            h.stop(Tween { duration: CROSSFADE, ..Default::default() });
        }
        m.mood = mood.map(str::to_string);
        let Some(mood) = mood else { return };
        let Some(tracks) = m.moods.get(mood).filter(|v| !v.is_empty()) else { return };
        let at = m.next.get(mood).copied().unwrap_or(0) % tracks.len();
        m.next.insert(mood.to_string(), at + 1);
        // a track that does not open: silence for this mood until it changes (tried again only then)
        let Ok(data) = StreamingSoundData::from_file(&tracks[at]) else { return };
        let fade = if ended { None } else { Some(Tween { duration: CROSSFADE, ..Default::default() }) };
        m.track = self.mgr.play(data.volume(Decibels(HEADROOM + m.db)).fade_in_tween(fade)).ok();
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % 10_000) as f32 / 10_000.0
    }

    /// The swarm's chirring under the battle, looped, while the swarm lives; off when it is gone or the battle is over.
    pub fn bed(&mut self, on: bool) {
        match (on, self.bed.is_some()) {
            (true, false) => {
                if let Some(v) = self.sounds.get("swarm_bed") {
                    self.bed = self.mgr.play(v[0].loop_region(..).volume(Decibels(HEADROOM + self.battle_db))).ok();
                }
            }
            (false, true) => {
                if let Some(mut h) = self.bed.take() {
                    h.stop(Tween::default());
                }
            }
            _ => {}
        }
    }

    /// A battle's sound: `gain` in dB on top of the sound's own level; `x` — where on the field (render::FW wide), for the
    /// panning.
    pub fn play(&mut self, name: &str, gain: f32, x: f32) {
        self.sound(name, gain + self.battle_db, x);
    }

    /// The interface's sound (a click, a toggle), in the middle.
    pub fn play_ui(&mut self, name: &str) {
        self.sound(name, self.ui_db, crate::render::FW as f32 / 2.0);
    }

    fn sound(&mut self, name: &str, gain: f32, x: f32) {
        let r1 = self.rand();
        let r2 = self.rand();
        let Some(v) = self.sounds.get(name) else { return };
        let data = v[(r1 * v.len() as f32) as usize % v.len()]
            .volume(Decibels(gain + HEADROOM))
            .playback_rate(PlaybackRate(0.94 + 0.12 * r2 as f64))
            .panning(Panning(((x / crate::render::FW as f32) * 2.0 - 1.0).clamp(-1.0, 1.0) * 0.6));
        let _ = self.mgr.play(data);
    }
}

#[cfg(test)]
mod tests {
    /// Every sound the game names decodes (no sound device needed).
    #[test]
    fn every_sound_decodes() {
        let root = crate::assets::dir();
        let m: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("sfx/sfx.json")).unwrap()).unwrap();
        for (name, files) in m.as_object().unwrap() {
            for f in files.as_array().unwrap() {
                let d = super::StaticSoundData::from_file(root.join(f.as_str().unwrap()));
                assert!(d.is_ok(), "{name}: {f}");
            }
        }
        for name in ["bite", "hit_metal", "hit_flesh", "zap", "shot", "blast", "squish", "death_rattle", "break", "heal", "miss", "step",
                     "swarm_bed", "click", "toggle", "win", "lose", "steel", "bolt", "man_down", "bones", "undead_down", "wail",
                     "drain", "growl", "roar", "caw", "beast_down", "howl", "chime", "creak"] {
            assert!(m.get(name).is_some(), "missing {name}");
        }
    }

    /// Every mood the game asks for has music, every track of it decodes and is long enough to be music (the files
    /// streamed, so only opened here), and each has its line in SOURCES.md.
    #[test]
    fn every_track_decodes() {
        let root = crate::assets::dir();
        let m = super::Music::load(&root);
        let sources = std::fs::read_to_string(root.join("music/SOURCES.md")).unwrap();
        // the moods the game plays (`Game::mood`): the menus, each class's defense, a boss on the field, the lull
        for mood in ["menu", "foundry", "swarm", "boss", "lull"] {
            let tracks = m.moods.get(mood).unwrap_or_else(|| panic!("no music for {mood}"));
            assert!(!tracks.is_empty(), "no music for {mood}");
            for t in tracks {
                let d = super::StreamingSoundData::from_file(t).unwrap_or_else(|e| panic!("{}: {e}", t.display()));
                assert!(d.duration().as_secs() >= 45, "{}: too short", t.display());
                let name = t.file_name().unwrap().to_string_lossy().to_string();
                assert!(sources.contains(&format!("`{name}`")), "{name}: not in SOURCES.md");
            }
        }
    }
}
