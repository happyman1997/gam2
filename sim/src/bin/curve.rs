//! The difficulty curve's footing: each leader's start army against enemies of the run of each strength (in the
//! class's reference army, as curve.ron counts them: golems for the Foundry, swarm points for the swarm) — how often it wins, and the strength it beats half the time
//! (the «50 %» column: the start's worth in the curve's own measure).
//! `cargo run --release --bin curve -- 30 [foundry|swarm]`
//! With `--factions`: each start against each faction of the world, in the run's own battles 1, 2, 3 and the 5th's boss
//! (curve.ron and fit.ron) — the win rate in each, and their mean: where a leader's start loses, and to whom.

use rayon::prelude::*;
use sim::run::{self, Class, Kind, Run};

/// Each leader's start against battles 1, 2, 3 and the 5th's boss of each faction (8 enemies, `n` battles each).
fn factions(n: u64, only: Option<&str>) {
    let names = ["Отец колосса", "Изобретатель", "Маньяк", "Зодчий", "Матка", "Разум улья", "Пожиратель", "Чума"];
    println!("| Старт | Орден 1 / 2 / 3 / 5Б | Погост | Чаща | среднее |");
    println!("|---|---|---|---|---|");
    for (ci, class) in [Class::Foundry, Class::Swarm].into_iter().enumerate() {
        if only.is_some_and(|o| o != ["foundry", "swarm"][ci]) {
            continue;
        }
        for leader in 0..4 {
            let (mut cells, mut sum) = (vec![], 0.0);
            for f in ["order", "graveyard", "thicket"] {
                let mut row = vec![];
                for (fight, kind) in [(1, Kind::Fight), (2, Kind::Fight), (3, Kind::Fight), (5, Kind::Boss)] {
                    let b = Run::budget(class, fight, kind, 0);
                    let won: usize = (0..8u64)
                        .into_par_iter()
                        .map(|e| {
                            let mut r = Run::new(class, leader, 500 + e * 13);
                            r.acts = vec![f.to_string(); 3];
                            let (enemy, _) = r.enemy_of(kind, b);
                            let (me, _) = r.fighters();
                            (0..n).filter(|&s| run::play(&me, &enemy, 9000 + s).won).count()
                        })
                        .sum();
                    let p = 100.0 * won as f32 / (8 * n) as f32;
                    sum += p;
                    row.push(format!("{p:.0}"));
                }
                cells.push(row.join(" / "));
            }
            println!("| {} | {} | {:.0} |", names[ci * 4 + leader], cells.join(" | "), sum / 12.0);
        }
    }
}

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(30);
    let names = ["Отец колосса", "Изобретатель", "Маньяк", "Зодчий", "Матка", "Разум улья", "Пожиратель", "Чума"];
    // `foundry` or `swarm` after the count: that class only
    let only = std::env::args().nth(2).filter(|a| !a.starts_with("--"));
    if std::env::args().any(|a| a == "--factions") {
        factions(n, only.as_deref());
        return;
    }
    for (ci, class) in [Class::Foundry, Class::Swarm].into_iter().enumerate() {
        if only.as_deref().is_some_and(|o| o != ["foundry", "swarm"][ci]) {
            continue;
        }
        let budgets: Vec<f32> = match class {
            Class::Foundry => (1..=14).map(|b| b as f32 * 0.5).collect(),
            Class::Swarm => (1..=14).map(|b| b as f32 * 20.0).collect(),
        };
        print!("\n| Старт против врага силой |");
        for b in &budgets {
            print!(" {b} |");
        }
        println!(" 50 % |");
        println!("|---|{}---|", "---|".repeat(budgets.len()));
        for leader in 0..4 {
            print!("| {} |", names[ci * 4 + leader]);
            let mut rates = vec![];
            for &b in &budgets {
                // 8 enemies of this strength (each a run's own draw), `n` battles against each
                let won: u64 = (0..8u64)
                    .into_par_iter()
                    .map(|e| {
                        let mut r = Run::new(class, leader, 500 + e * 13);
                        let (enemy, _) = r.enemy_of(Kind::Fight, b);
                        let (me, _) = r.fighters();
                        (0..n).filter(|&s| run::play(&me, &enemy, 9000 + s).won).count() as u64
                    })
                    .sum();
                let rate = won as f32 / (8 * n) as f32;
                rates.push(rate);
                print!(" {:.0}% |", 100.0 * rate);
            }
            // where the win rate first falls through one half, between the two budgets around it
            let half = (1..rates.len()).find(|&k| rates[k] < 0.5 && rates[k - 1] >= 0.5).map(|k| {
                let (r0, r1) = (rates[k - 1], rates[k]);
                budgets[k - 1] + (budgets[k] - budgets[k - 1]) * (r0 - 0.5) / (r0 - r1).max(1e-6)
            });
            match half {
                Some(h) => println!(" {h:.1} |"),
                None if rates[0] < 0.5 => println!(" < {:.0} |", budgets[0]),
                None => println!(" > {:.0} |", budgets[budgets.len() - 1]),
            }
        }
    }
}
