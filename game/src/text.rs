//! The game's words: every line the interface shows is in game/assets/text/ru.json under a key, none in the code or
//! baked into a picture (the game will be translated — docs/STEAM.md). `t("key")`; with values put in:
//! `tf("key", &[("n", 3)])` replaces `{n}`. A key with no line shows itself, so a missing one is easy to see.
//! Another language is another file beside ru.json (en.json…), chosen in the settings; a line it lacks is Russian.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{LazyLock, RwLock};

/// The language the words come from; Russian is the game's own, a line another language lacks is taken from it.
pub const BASE: &str = "ru";

struct Table {
    lang: String,
    lines: HashMap<String, String>,
    base: HashMap<String, String>,
}

fn load(lang: &str) -> HashMap<String, String> {
    let path = crate::assets::dir().join("text").join(format!("{lang}.json"));
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// The tests that change the language hold it: the lines are one for the whole process, and the tests run side by side.
#[cfg(test)]
pub static LANG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

static TEXT: LazyLock<RwLock<Table>> =
    LazyLock::new(|| RwLock::new(Table { lang: BASE.into(), lines: HashMap::new(), base: load(BASE) }));

/// The words of a language from now on (its file text/{lang}.json; an unknown one — the base language's).
pub fn set_lang(lang: &str) {
    let mut tb = TEXT.write().unwrap_or_else(|e| e.into_inner());
    if tb.lang != lang {
        tb.lines = if lang == BASE { HashMap::new() } else { load(lang) };
        tb.lang = lang.into();
    }
}

/// The languages there are words for: each file's code (its name without .json) and its own name for itself
/// (`lang.name`), the base language first.
pub fn langs() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(crate::assets::dir().join("text"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let code = p.file_stem()?.to_str()?.to_string();
            (p.extension()? == "json").then_some(code)
        })
        .map(|code| {
            let name = load(&code).remove("lang.name").unwrap_or_else(|| code.clone());
            (code, name)
        })
        .collect();
    v.sort_by_key(|(c, _)| (c != BASE, c.clone()));
    v
}

/// A body's name as the sim has it (Russian, the data's) in the language: `name.<unit key>` if the language has it,
/// a building's body — its `bld.<key>`; a name with its caste in brackets — each part; else the name as it is.
pub fn name(n: &str) -> String {
    if TEXT.read().unwrap_or_else(|e| e.into_inner()).lang == BASE {
        return n.to_string();
    }
    if let Some((form, caste)) = n.split_once(" (") {
        return format!("{} ({})", name(form), name(caste.trim_end_matches(')')));
    }
    let own = |key: String| {
        let tb = TEXT.read().unwrap_or_else(|e| e.into_inner());
        tb.lines.get(&key).cloned()
    };
    if let Some(line) = sim::data::unit_key(n).and_then(|k| own(format!("name.{k}"))) {
        return line;
    }
    if let Some(line) = sim::data::defense().buildings.iter().find(|b| b.body.name == n).and_then(|b| own(format!("bld.{}", b.key))) {
        return line;
    }
    own(format!("name.{n}")).unwrap_or_else(|| n.to_string())
}

pub fn t(key: &str) -> String {
    let tb = TEXT.read().unwrap_or_else(|e| e.into_inner());
    tb.lines.get(key).or_else(|| tb.base.get(key)).cloned().unwrap_or_else(|| key.to_string())
}

/// Whether there is a line for the key (in the language or in Russian).
pub fn has(key: &str) -> bool {
    let tb = TEXT.read().unwrap_or_else(|e| e.into_inner());
    tb.lines.contains_key(key) || tb.base.contains_key(key)
}

/// A class's own line (`key.0` the Foundry's, `key.1` the swarm's) if it has one, else the line for both.
pub fn t_of(key: &str, c: usize) -> String {
    let own = format!("{key}.{c}");
    if has(&own) {
        t(&own)
    } else {
        t(key)
    }
}

pub fn tf(key: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut s = t(key);
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), &v.to_string());
    }
    s
}

#[cfg(test)]
mod tests {
    /// Every key the code asks for has its line (the code's calls of t/tf with a literal key).
    #[test]
    fn every_key_has_a_line() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = vec![];
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.ends_with("text.rs") {
                continue; // its own examples
            }
            let src = std::fs::read_to_string(path).unwrap();
            for pat in ["t(\"", "tf(\""] {
                for (i, _) in src.match_indices(pat) {
                    // a call of t/tf itself, not of get( or the like
                    if src[..i].chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                        continue;
                    }
                    let rest = &src[i + pat.len()..];
                    let key = &rest[..rest.find('"').unwrap()];
                    if !key.contains('{') && !super::TEXT.read().unwrap().base.contains_key(key) {
                        missing.push(key.to_string());
                    }
                }
            }
        }
        assert!(missing.is_empty(), "no line for {missing:?}");
    }

    /// Every plan of the defense's waves has its name and its words.
    #[test]
    fn every_plan_of_the_waves_has_words() {
        for (f, plans) in &sim::data::defense().plans {
            for p in plans {
                for k in ["", ".l"] {
                    let key = format!("design.{f}.{}{k}", p.key);
                    assert!(super::TEXT.read().unwrap().base.contains_key(&key), "no words for {key}");
                }
            }
        }
    }

    /// Every building's fork and every hero's way have their words; a fork's name fits its half of the panel's button.
    #[test]
    fn every_fork_and_way_has_words() {
        let assets = crate::assets::Assets::load().expect("assets");
        let tb = super::TEXT.read().unwrap();
        for b in &sim::data::defense().buildings {
            for f in &b.forks {
                for k in ["", ".l"] {
                    let key = format!("bld.{}.f.{f}{k}", b.key);
                    assert!(tb.base.contains_key(&key), "no words for {key}");
                }
                let name = &tb.base[&format!("bld.{}.f.{f}", b.key)];
                assert!(assets.fonts["text16"].width(name) <= (290 - 32 - 8) / 2 - 8, "«{name}» does not fit its button");
            }
        }
        // the line over the forks, its price at its longest
        for c in 0..2 {
            let line = super::tf("def.fork", &[("n", &999), ("cur", &super::t(&format!("cur.gen.{c}")))]);
            assert!(assets.fonts["text16"].width(&line) <= 290 - 32, "«{line}» does not fit the panel");
        }
        for w in sim::data::ways() {
            for k in ["", ".l", ".trial"] {
                let key = format!("way.{}{k}", w.key);
                assert!(tb.base.contains_key(&key), "no words for {key}");
            }
        }
    }

    /// Every letter of every line is in each of the game's fonts (a missing one would not be drawn).
    #[test]
    fn every_letter_is_in_the_fonts() {
        let assets = crate::assets::Assets::load().expect("assets");
        let tb = super::TEXT.read().unwrap();
        // every language's letters, not only Russian's
        let others: Vec<String> = super::langs().into_iter().filter(|(c, _)| c != super::BASE).flat_map(|(c, _)| super::load(&c).into_values()).collect();
        let mut chars: Vec<char> = tb.base.values().chain(others.iter()).flat_map(|v| v.chars()).filter(|c| *c != '\n').collect();
        chars.sort_unstable();
        chars.dedup();
        for (name, font) in &assets.fonts {
            let missing: String = chars.iter().filter(|c| !font.glyphs.contains_key(c)).collect();
            assert!(missing.is_empty(), "{name} has no glyph for «{missing}»");
        }
    }

    /// Every other language has every line Russian has, with the same `{values}` in it and as many lines; and the
    /// bodies' names of units.ron — `name.<key>` (the sim's are Russian, `name` puts them in the language).
    #[test]
    fn every_language_has_every_line_and_name() {
        let base = super::TEXT.read().unwrap().base.clone();
        let marks = |s: &str| {
            let mut v: Vec<String> = s.match_indices('{').filter_map(|(i, _)| s[i..].find('}').map(|j| s[i..i + j + 1].to_string())).collect();
            v.sort();
            v.dedup();
            v
        };
        let units = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sim/data/units.ron")).unwrap();
        let keys: Vec<&str> = units.lines().filter_map(|l| l.strip_prefix("    \"")?.split_once("\": (").map(|(k, _)| k)).collect();
        assert!(keys.len() > 40, "units.ron read: {}", keys.len());
        let langs = super::langs();
        assert!(langs.iter().any(|(c, _)| c == "en"), "English is there");
        for (code, _) in langs.into_iter().filter(|(c, _)| c != super::BASE) {
            let lines = super::load(&code);
            for (k, v) in &base {
                let w = lines.get(k).unwrap_or_else(|| panic!("{code}: no line for {k}"));
                assert_eq!(marks(v), marks(w), "{code}: the values in {k}");
                assert_eq!(v.matches('\n').count(), w.matches('\n').count(), "{code}: the lines of {k}");
            }
            for k in &keys {
                assert!(lines.contains_key(&format!("name.{k}")), "{code}: no name for {k}");
            }
        }
    }

    /// Every deed of the lull, in every language, in its card's three lines (lull.rs: cards 282 wide, 14 in each side)
    /// — not cut with «…».
    #[test]
    fn every_deed_fits_its_card() {
        let _held = super::LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let assets = crate::assets::Assets::load().expect("assets");
        let font = &assets.fonts["text16"];
        for (lang, _) in super::langs() {
            super::set_lang(&lang);
            for s in sim::defense::Shift::ALL {
                for c in [sim::run::Class::Foundry, sim::run::Class::Swarm] {
                    let line = crate::lull::deed_word(s, c, ".l");
                    let n = font.wrap(&line, 282 - 28).len();
                    assert!(n <= 3, "{lang}: «{line}» takes {n} lines");
                }
            }
        }
        super::set_lang(super::BASE);
    }

    /// The languages: Russian first, by its own name; English by its own; a language with no file — its lines are
    /// Russian; a body's name put in the language (`name`).
    #[test]
    fn the_languages() {
        let _held = super::LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let l = super::langs();
        assert_eq!(l[0].0, super::BASE);
        assert_eq!(l[0].1, super::t("lang.name"));
        let ru = super::t("menu.help");
        assert_eq!(super::name("Страж"), "Страж", "Russian: the sim's names as they are");
        super::set_lang("en");
        assert_eq!(super::t("lang.name"), "English");
        assert_ne!(super::t("menu.help"), ru);
        assert_eq!(super::name("Страж"), "Warden");
        assert_eq!(super::name("Муравей (рабочая)"), "Ant (worker)", "a form and its caste, each");
        super::set_lang("xx");
        assert_eq!(super::t("menu.help"), ru);
        super::set_lang(super::BASE);
    }
}
