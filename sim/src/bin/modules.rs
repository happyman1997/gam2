//! The module stand: what each module of the Foundry (finds.ron) is worth, against each faction of the world. A plain
//! army — Страж, Орудие, Мудрец, Механик, no modules, no leader — with one module put on the first of them it fits,
//! against the faction's armies of a growing budget in Forges (14 steps from 2, ×1.12 each; 8 armies, 16 seeds each): the budget
//! it wins half its battles at, and its mean win rate over the ladder — each against the plain army. The old modules
//! are the yardstick for the new. Changes are printed to the nearest 5 % (the stand's noise is 5–10 %).
//! With `--level=N` the module goes on at level N (I–III); with `--lead=N` the army is that leader's start army
//! (0 — Отец колосса, 1 — Изобретатель, 2 — Маньяк, 3 — Зодчий), the module on the first golem it fits. With
//! `--with=k1,k2` those frames (units.ron keys) join the army, the plain line too — for a module whose frame it lacks
//! (the Gorn's magnet and tar pot: no start has a Gorn). With `--on=key` the module goes on the first golem of that frame
//! it fits (a core fits any golem: the Guard first otherwise).
//! `cargo run --release --bin modules -- [--level=N] [--lead=N] [--with=keys] [--on=key] [keys…]`

use rayon::prelude::*;
use sim::model::Template;
use sim::run::{self, Class, Kind, Member, Run};

const FRAMES: [&str; 4] = ["strazh", "orudie", "mudrets", "mekhanik"];
const FACTIONS: [&str; 3] = ["order", "graveyard", "thicket"];

/// The budget where the army wins half its battles, and its mean win rate over the whole ladder.
fn half(me: &[Template], enemies: &[(f32, Vec<Vec<Template>>)], seeds: u64) -> (f32, f32) {
    let rates: Vec<(f32, f32)> = enemies
        .iter()
        .map(|(b, es)| {
            let won: usize = es.par_iter().map(|e| (0..seeds).filter(|&s| run::play(me, e, 9000 + s).won).count()).sum();
            (*b, won as f32 / (seeds as f32 * es.len() as f32))
        })
        .collect();
    let mean = rates.iter().map(|r| r.1).sum::<f32>() / rates.len() as f32;
    for w in rates.windows(2) {
        let ((b0, r0), (b1, r1)) = (w[0], w[1]);
        if r0 >= 0.5 && r1 < 0.5 {
            return (b0 + (b1 - b0) * (r0 - 0.5) / (r0 - r1).max(1e-6), mean);
        }
    }
    (if rates[0].1 < 0.5 { rates[0].0 } else { rates[rates.len() - 1].0 }, mean)
}

/// A change in per cent to the nearest 5: the stand's noise is 5–10 %, finer figures mean nothing.
fn round5(p: f32) -> i32 {
    (p / 5.0).round() as i32 * 5
}

/// The plain army in a run (so a module goes on as the run puts it): no leader, no modules. With `lead` — that
/// leader's start army instead, its modules and all.
fn plain(lead: Option<usize>, with: &[String]) -> Run {
    let mut r = Run::new(Class::Foundry, lead.unwrap_or(0), 1);
    if lead.is_none() {
        r.army.clear();
        for (id, k) in FRAMES.iter().enumerate() {
            r.army.push(Member { id: 800 + id as u32, t: sim::data::unit(k), broken: false, mods: vec![], levels: vec![], core: String::new() });
        }
    }
    for (id, k) in with.iter().enumerate() {
        r.army.push(Member { id: 900 + id as u32, t: sim::data::unit(k), broken: false, mods: vec![], levels: vec![], core: String::new() });
    }
    r
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let level: u8 = args.iter().find_map(|a| a.strip_prefix("--level=")).and_then(|s| s.parse().ok()).unwrap_or(1);
    let lead: Option<usize> = args.iter().find_map(|a| a.strip_prefix("--lead=")).and_then(|s| s.parse().ok());
    let with: Vec<String> = args.iter().find_map(|a| a.strip_prefix("--with=")).map(|s| s.split(',').map(String::from).collect()).unwrap_or_default();
    let on: Option<String> = args.iter().find_map(|a| a.strip_prefix("--on=")).map(String::from);
    let wanted: Vec<&String> = args.iter().skip(1).filter(|a| !a.starts_with("--")).collect();
    let (steps, from, step, armies, seeds) = (14, 2.0, 1.12f32, 8u64, 16);
    let budgets: Vec<f32> = (0..steps).map(|k| from * step.powi(k)).collect();
    let enemies: Vec<Vec<(f32, Vec<Vec<Template>>)>> = FACTIONS
        .iter()
        .map(|f| {
            budgets
                .iter()
                .map(|&b| {
                    let es = (0..armies)
                        .map(|e| {
                            let mut r = Run::new(Class::Foundry, 0, 500 + e * 13);
                            r.acts = vec![f.to_string(); 3];
                            r.enemy_of(Kind::Fight, b).0
                        })
                        .collect();
                    (b, es)
                })
                .collect()
        })
        .collect();
    let base = plain(lead, &with);
    let army0 = base.fighters().0;
    let h0: Vec<(f32, f32)> = enemies.iter().map(|e| half(&army0, e, seeds)).collect();
    let fmt = |v: &[(f32, f32)]| v.iter().map(|(h, m)| format!("{h:.2} ({m:.2})")).collect::<Vec<_>>().join(" / ");
    println!("без модулей: {} — Орден / Погост / Чаща", fmt(&h0));
    let keys: Vec<String> = sim::data::finds().modules.iter().filter(|m| wanted.is_empty() || wanted.iter().any(|a| **a == m.key)).map(|m| m.key.clone()).collect();
    for k in keys {
        let mut r = plain(lead, &with);
        let frame_ok = |r: &Run, i: usize| on.as_ref().is_none_or(|f| sim::data::unit_key(&r.army[i].t.name) == Some(f.as_str()));
        let Some(i) = (0..r.army.len()).find(|&i| r.fits(i, &k) && frame_ok(&r, i)) else {
            println!("{k}: не встаёт ни на кого");
            continue;
        };
        r.put_find(i, &k, level);
        let army = r.fighters().0;
        let hs: Vec<(f32, f32)> = enemies.iter().map(|e| half(&army, e, seeds)).collect();
        let per: Vec<String> = hs.iter().zip(&h0).map(|((h, m), (a, b))| format!("{:+}% / {:+}%", round5(100.0 * (h / a - 1.0)), round5(100.0 * (m / b - 1.0)))).collect();
        let mean_h = hs.iter().zip(&h0).map(|((h, _), (a, _))| h / a - 1.0).sum::<f32>() / 3.0;
        let frame = sim::data::unit_key(&r.army[i].t.name).unwrap_or("?");
        println!("{k} ({frame}): всего {:+}% · О {} · П {} · Ч {}", round5(100.0 * mean_h), per[0], per[1], per[2]);
    }
}
