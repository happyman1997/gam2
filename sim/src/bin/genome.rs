//! The genome stand: what each mutation of the swarm (on the whole swarm, at its first level; `--max` — at its
//! highest) is worth. The leader's start army with one mutation against Foundry armies of a growing budget (12 steps from 80, ×1.12 each; 6 armies, 16 seeds
//! each): the budget it wins half its battles at, and its mean win rate over the whole ladder (a mutation that shows
//! in the hard fights moves the second more) — each against the army without mutations. A leader's own pool only with
//! that leader. Changes are printed to the nearest 5 % (the stand's noise is 5–10 %). With `--late`: a swarm of the run's second half (the start's bodies three times over) against armies
//! from 300 (6 steps, ×1.15; 4 armies, 8 seeds) — a mutation that grows with the swarm shows there, not at the start.
//! The late swarm's Devourer is fed (the run's kills are behind it), the start's is hungry. A graft (привой) is
//! measured on its mutation, against the mutation alone.
//! `--from=N` starts the ladder at N, for an army that wins even at its top (the Devourer: 277 at the start, 603 late —
//! the ladder's top).
//! `cargo run --release --bin genome -- <leader 0–3> [--late] [--max] [--from=N] [keys…]`

use rayon::prelude::*;
use sim::run::{self, Class, Kind, Run};
/// The budget where the army wins half its battles, and its mean win rate over the whole ladder (a mutation that
/// shows in the hard fights more than at the half moves the second more).
fn half(me: &[sim::model::Template], enemies: &[(f32, Vec<Vec<sim::model::Template>>)], seeds: u64) -> (f32, f32) {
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

/// The army that goes into battle: the start's, or with `late` its bodies three times over (the leader once).
fn army(r: &Run, late: bool) -> Vec<sim::model::Template> {
    let f = r.fighters().0;
    if !late {
        return f;
    }
    let mut out = f.clone();
    for t in f.iter().filter(|t| !t.has(sim::model::Trait::Leader)) {
        out.push(t.clone());
        out.push(t.clone());
    }
    out
}

/// The run the army comes from: late in a run the Devourer has eaten its fill and is no longer hungry.
fn run_of(leader: usize, late: bool) -> Run {
    let mut r = Run::new(Class::Swarm, leader, 1);
    if late {
        r.stats.kills = sim::data::rules().devourer_fed;
    }
    r
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let leader: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let late = args.iter().any(|a| a == "--late");
    let max = args.iter().any(|a| a == "--max");
    let wanted: Vec<&String> = args.iter().skip(2).filter(|a| !a.starts_with("--")).collect();
    let (steps, from, step, armies, seeds) = if late { (6, 300.0, 1.15f32, 4u64, 8) } else { (12, 80.0, 1.12f32, 6u64, 16) };
    // `--from=N`: the ladder from N — for an army that wins even at the ladder's top (the Devourer's)
    let from = args.iter().find_map(|a| a.strip_prefix("--from=")).and_then(|s| s.parse().ok()).unwrap_or(from);
    let budgets: Vec<f32> = (0..steps).map(|k| from * step.powi(k)).collect();
    let enemies: Vec<(f32, Vec<Vec<sim::model::Template>>)> = budgets
        .iter()
        .map(|&b| (b, (0..armies).map(|e| Run::new(Class::Swarm, leader, if late { 700 } else { 500 } + e * 13).enemy_of(Kind::Fight, b).0).collect()))
        .collect();
    let base = run_of(leader, late);
    let (h0, m0) = half(&army(&base, late), &enemies, seeds);
    println!("{}: без мутаций {:.0}, побед в среднем {:.2}", base.leader_key(), h0, m0);
    let own = base.leader_key();
    let keys: Vec<String> = sim::data::pool(own)
        // only these, if named after the leader: `genome 1 m_strider m_mirage`
        .filter(|m| wanted.is_empty() || wanted.iter().any(|a| **a == m.key))
        .map(|m| m.key.clone())
        .collect();
    // a graft (привой) is measured on its mutation, against the mutation alone (once per mutation)
    let mut on_base: Vec<(String, (f32, f32))> = vec![];
    for k in keys {
        let mut r = run_of(leader, late);
        let base_key = sim::data::mutation(&k).and_then(|m| m.on.clone());
        let (b0, b1) = match &base_key {
            Some(b) => {
                if !on_base.iter().any(|(x, _)| x == b) {
                    let mut rb = run_of(leader, late);
                    rb.mutate(b);
                    on_base.push((b.clone(), half(&army(&rb, late), &enemies, seeds)));
                }
                r.mutate(b);
                on_base.iter().find(|(x, _)| x == b).unwrap().1
            }
            None => (h0, m0),
        };
        let times = if max { sim::data::mutation(&k).map_or(1, |m| m.max()) } else { 1 };
        for _ in 0..times {
            r.mutate(&k);
        }
        let (h, m) = half(&army(&r, late), &enemies, seeds);
        let note = base_key.map_or(String::new(), |b| format!(" (к {b}: {b0:.0}, побед {b1:.2})"));
        println!("{k}{note}: {:.0} ({:+}%), побед {:.2} ({:+}%)", h, round5(100.0 * (h / b0 - 1.0)), m, round5(100.0 * (m / b1 - 1.0)));
    }
}
