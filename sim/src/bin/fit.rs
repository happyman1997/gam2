//! The table of enemy sizes (sim/data/fit.ron): for each class, each faction of the world and each kind of battle,
//! how many steps of the faction's ladder the class's reference army of a budget beats half the time — found by
//! battles, as the run did at every fork before (a mass battle of a thousand bodies is too slow for that). The budgets:
//! each battle of the curve (a dangerous road's ×1.1 and an elite's ×1.2 lie between them, and past the last the run
//! goes in proportion), the bosses' three. A point starts its search from the one before; `fit <class> 2` — two
//! fittings (two ladders of the faction) a point, averaged.
//! `cargo run --release -p sim --bin fit [foundry|swarm]` — rewrites fit.ron (the other class's lines kept).

use rayon::prelude::*;
use sim::data;
use sim::run::{Class, Kind, Run};
use std::collections::BTreeMap;

fn main() {
    let only = std::env::args().nth(1);
    let tries: u32 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/data/fit.ron");
    let mut table: BTreeMap<String, Vec<(f32, f32)>> = data::fit_table().clone();
    let curve = data::curve();
    let factions: Vec<String> = data::rules().factions.iter().map(|f| f.key.clone()).collect();
    for (class, cname, row) in [(Class::Foundry, "foundry", &curve.foundry), (Class::Swarm, "swarm", &curve.swarm)] {
        if only.as_deref().is_some_and(|o| o != cname) {
            continue;
        }
        let fights: Vec<f32> = row.clone();
        let bosses: Vec<f32> = [4usize, 9, 14].iter().filter_map(|&i| row.get(i)).map(|b| b * curve.boss).collect();
        let lines: Vec<(String, Vec<(f32, f32)>)> = factions
            .par_iter()
            .flat_map(|f| [(f.clone(), false), (f.clone(), true)])
            .map(|(f, boss)| {
                let budgets = if boss { &bosses } else { &fights };
                let kind = if boss { Kind::Boss } else { Kind::Fight };
                let mut line = vec![];
                let mut last: Option<(f32, f32)> = None;
                for &b in budgets {
                    let mut sum = 0.0;
                    let seeds: &[u64] = if tries == 2 { &[11, 29] } else { &[11] };
                    for &seed in seeds {
                        let mut r = Run::new(class, 0, seed);
                        r.acts = vec![f.clone(); 3];
                        r.live_fit = true;
                        r.fit_hint = last.map(|(lb, ls)| (ls * b / lb).round() as usize);
                        r.enemy_of(kind, b);
                        sum += r.fit_steps as f32;
                    }
                    let steps = sum / seeds.len() as f32;
                    eprintln!("{cname}.{f}.{} {b:.2}: {steps:.1}", if boss { "boss" } else { "fight" });
                    last = Some((b, steps.max(1.0)));
                    line.push((b, steps));
                }
                // a stronger enemy is never a smaller one
                for k in 1..line.len() {
                    if line[k].1 < line[k - 1].1 {
                        line[k].1 = line[k - 1].1;
                    }
                }
                (format!("{cname}.{f}.{}", if boss { "boss" } else { "fight" }), line)
            })
            .collect();
        for (k, v) in lines {
            table.insert(k, v);
        }
    }
    let mut out = String::from(
        "// How big an enemy of the world is: for each class, faction and kind of battle, the steps of the faction's ladder\n\
         // (run.rs, `Run::ladder`) the class's reference army of each budget beats half the time — (budget, steps), by budget.\n\
         // Written by the `fit` tool (`cargo run --release -p sim --bin fit`), by battles; the run only reads it (a mass battle of\n\
         // a thousand bodies is too slow to fit at every fork). Run the tool again after any change to the units, the factions,\n\
         // the battle or the curve. Empty: the run fits every enemy by battles itself.\n{\n",
    );
    for (k, v) in &table {
        let pts: Vec<String> = v.iter().map(|(b, s)| format!("({b:.2}, {s:.1})")).collect();
        out.push_str(&format!("    \"{k}\": [{}],\n", pts.join(", ")));
    }
    out.push_str("}\n");
    std::fs::write(path, out).unwrap();
    println!("{path}");
}
