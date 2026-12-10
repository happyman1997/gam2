//! The bot's strategies against the factions of the world (docs/DEFENSE.md, «Шаг 4»): how many waves each holds when
//! every wave is the Order's (О), the Graveyard's (П), the Thicket's (Ч), and as in a run (all three in turn) — the
//! best of each column marked. A strategy best everywhere is a strategy the defense does not need to think about.
//! `cargo run --release --bin strategies -- 4 [foundry|swarm|both] [cap]` — `4` defenses per leader in every cell
//! (the same seeds everywhere), `cap` waves at most (30 for the Foundry, 20 for the swarm by default); `HEAT=n` — at
//! that level of Heat; `STRATS=miner,butcher` — these strategies alone; `WAVES=x` — the curve's first wave `x` times.

use rayon::prelude::*;
use sim::defense::{Defense, Src, Strategy};
use sim::run::Class;

const FACTIONS: [Option<&str>; 4] = [Some("order"), Some("graveyard"), Some("thicket"), None];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(4);
    let which = args.get(2).map(String::as_str).unwrap_or("both");
    let classes: Vec<Class> = match which {
        "foundry" => vec![Class::Foundry],
        "swarm" => vec![Class::Swarm],
        _ => vec![Class::Foundry, Class::Swarm],
    };
    let heat: u8 = std::env::var("HEAT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let waves: f32 = std::env::var("WAVES").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let strats: Vec<Strategy> = match std::env::var("STRATS") {
        Ok(v) => v.split(',').map(|k| *Strategy::ALL.iter().find(|s| s.key() == k).expect("a strategy's key")).collect(),
        Err(_) => Strategy::ALL.to_vec(),
    };
    for class in classes {
        let cap: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(if class == Class::Foundry { 30 } else { 20 });
        let leaders = class.leaders().len();
        let jobs: Vec<(usize, usize, usize, u64)> = (0..strats.len())
            .flat_map(|s| (0..FACTIONS.len()).flat_map(move |f| (0..leaders).flat_map(move |l| (0..n).map(move |k| (s, f, l, k)))))
            .collect();
        let outs: Vec<(usize, usize, usize, u32, [f32; Src::ALL.len()])> = jobs
            .into_par_iter()
            .map(|(s, f, l, k)| {
                let mut d = Defense::start(class, l, 1000 + k * 7919, heat);
                d.curve.first *= waves;
                d.strategy = strats[s];
                if let Some(key) = FACTIONS[f] {
                    d.only_faction(key);
                }
                let broken = d.play_bot(cap, cap * 60);
                (s, f, l, broken, d.stats.income)
            })
            .collect();
        let cells = (n * leaders as u64) as f32;
        let mean = |s: usize, f: usize| outs.iter().filter(|o| o.0 == s && o.1 == f).map(|o| o.3 as f32).sum::<f32>() / cells;
        let held = |s: usize, f: usize| outs.iter().filter(|o| o.0 == s && o.1 == f && o.3 >= 15).count() as f32 * 100.0 / cells;
        println!("{class:?}: {n} per leader in every cell, at most {cap} waves, Heat {heat} — waves held (held 15 %)");
        println!("{:<10} {:>14} {:>14} {:>14} {:>14}  income (the run's order)", "", "О", "П", "Ч", "all");
        for (s, st) in strats.iter().enumerate() {
            let mut row = format!("{:<10}", st.key());
            for f in 0..FACTIONS.len() {
                let best = (0..strats.len()).all(|o| mean(o, f) <= mean(s, f));
                row += &format!(" {:>5.1} ({:>3.0} %){}", mean(s, f), held(s, f), if best { "*" } else { " " });
            }
            let sums: Vec<f32> = (0..Src::ALL.len()).map(|i| outs.iter().filter(|o| o.0 == s && o.1 == 3).map(|o| o.4[i]).sum::<f32>()).collect();
            let all = sums.iter().sum::<f32>().max(1.0);
            let names = ["kills", "trophies", "mines", "interest", "calls", "waves", "lull"];
            let shares: Vec<String> = sums.iter().zip(names).filter(|(v, _)| **v > 0.0).map(|(v, k)| format!("{k} {:.0}", v * 100.0 / all)).collect();
            row += &format!("  {:.0}: {}", all / cells, shares.join(", "));
            println!("{row}");
        }
        // by leader: the best strategy of each, in the run's order
        for l in 0..leaders {
            let m = |s: usize| outs.iter().filter(|o| o.0 == s && o.1 == 3 && o.2 == l).map(|o| o.3 as f32).sum::<f32>() / n as f32;
            let row: Vec<String> = (0..strats.len()).map(|s| format!("{} {:.1}", strats[s].key(), m(s))).collect();
            println!("  leader {l}: {}", row.join(", "));
        }
    }
}
