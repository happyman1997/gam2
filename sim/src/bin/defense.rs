//! The defense played by its bot (docs/DEFENSE.md), many times per leader: how many waves the base holds, where it
//! falls (the wave, and the world's faction: О — the Order, П — the Graveyard, Ч — the Thicket), what it built and
//! made, how long a defense takes to play.
//! `cargo run --release --bin defense -- 8 [foundry|swarm|both] [cap]` — each defense stops once it is won (Сход
//! broken: the balance is measured by the share won), `RECORD=1` — it plays on for the record, `cap` waves at most
//! (40 by default); every defense of every leader goes to one pool of threads; the share won is printed with its 95 %
//! interval (binomial: ±12 % at 64 defenses of a leader, ±6 % at 256 of a class);
//! `WAVES=x` — the waves `x` times the curve (defense.ron); `GROWTH=g` — every wave `g` times the last instead of the
//! curve's; `HEAT=n` — at that level of Heat; `CURSE=dear` — that burden of Heat alone on; `PLAN=stena,val` — the
//! bot builds these (round and round) instead of its class's plan and its leader's own building; `ONLY=3` — that
//! leader of the class alone; `STRAT=miner` — the bot's strategy (`Strategy::key`); `FACTION=order` — every wave of
//! that faction; `FRONT=pereval` — on that frontier (frontiers.ron); `PATH_FIRST=2` — the bot walks its hero's second path first (growth.ron); `FORK=1` or `FORK=2` — the bot takes every
//! building's first (second) fork at level II (defense.ron, `forks`); `WAY=1` or `WAY=2` — the defense goes by its
//! hero's first (second) way (ways.ron), and the trials met are counted; `FORKS=bashnya:2,stena:1` — those buildings'
//! forks, over the bot's own.

use rayon::prelude::*;
use sim::data;
use sim::defense::{Defense, Src, Strategy};
use sim::run::Class;
use std::time::Instant;

struct Out {
    /// Each of the hero's trials: how much of its deed was done, met.
    trials: Vec<(u32, bool)>,
    broken: u32,
    /// Сход broken: the defense won.
    won: bool,
    fell: Option<(u32, char)>,
    built: u32,
    cast: u32,
    hatched: u32,
    kills: u32,
    escaped: u32,
    risen: u32,
    rounds: u32,
    units: usize,
    secs: f32,
    /// The damage done by each kind of the player's bodies and buildings over the defense.
    dealt: Vec<(String, i32)>,
    /// The metal / biomass by where it came from (`Src`).
    income: [f32; Src::ALL.len()],
}

fn letter(key: &str) -> char {
    match key {
        "order" => 'О',
        "graveyard" => 'П',
        "thicket" => 'Ч',
        _ => '?',
    }
}

fn play(class: Class, leader: usize, seed: u64, cap: u32) -> Out {
    let t0 = Instant::now();
    let heat = std::env::var("HEAT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let front = std::env::var("FRONT").unwrap_or_default();
    let mut d = Defense::start_on(class, leader, seed, heat, &front);
    if let Ok(k) = std::env::var("CURSE") {
        let b = sim::run::HEAT.iter().chain(sim::run::CURSES.iter()).find(|b| b.key() == k).expect("a burden's key");
        d.run.curses.push(*b);
    }
    if let Some(x) = std::env::var("WAVES").ok().and_then(|s| s.parse::<f32>().ok()) {
        d.curve.first *= x;
    }
    if let Some(x) = std::env::var("FINAL").ok().and_then(|s| s.parse::<f32>().ok()) {
        d.final_share = x;
    }
    if let Some(g) = std::env::var("GROWTH").ok().and_then(|s| s.parse::<f32>().ok()) {
        d.curve.growth = g;
    }
    if let Ok(p) = std::env::var("PLAN") {
        d.plan = Some(p.split(',').map(str::to_string).collect());
    }
    if let Some(p) = std::env::var("PATH_FIRST").ok().and_then(|s| s.parse::<u8>().ok()) {
        d.path = p;
    }
    if let Some(f) = std::env::var("FORK").ok().and_then(|s| s.parse::<u8>().ok()) {
        d.forks = f;
    }
    if let Ok(f) = std::env::var("FORKS") {
        d.fork_of_key = f.split(',').filter_map(|p| p.split_once(':')).map(|(k, n)| (k.to_string(), n.parse().expect("a fork: 1 or 2"))).collect();
    }
    if let Some(w) = std::env::var("WAY").ok().and_then(|s| s.parse::<usize>().ok()) {
        let way = data::ways_of(d.leader())[w - 1];
        assert!(d.take_way(&way.key), "the way taken");
    }
    if let Ok(k) = std::env::var("STRAT") {
        d.strategy = *Strategy::ALL.iter().find(|s| s.key() == k).expect("a strategy's key");
    }
    if let Ok(f) = std::env::var("FACTION") {
        d.only_faction(&f);
    }
    let broken = if std::env::var("RECORD").is_ok() { d.play_bot(cap, cap * 60) } else { d.play_bot_to_win(cap, cap * 60) };
    let fell = d.over.then(|| {
        let act = ((d.wave.max(1) - 1) / 5) as usize;
        (d.wave, d.run.acts.get(act).map(|k| letter(k)).unwrap_or('?'))
    });
    let mut dealt: Vec<(String, i32)> = vec![];
    for s in &d.summaries {
        for (k, n) in &s.dealt {
            match dealt.iter_mut().find(|e| &e.0 == k) {
                Some(e) => e.1 += n,
                None => dealt.push((k.clone(), *n)),
            }
        }
    }
    let trials = data::ways_of(d.leader()).iter().map(|w| (d.trial(w).0, d.trial(w).0 >= d.trial(w).1)).collect();
    Out {
        trials,
        dealt,
        income: d.stats.income,
        broken,
        won: d.won,
        fell,
        built: d.stats.built,
        cast: d.stats.cast,
        hatched: d.stats.hatched,
        kills: d.stats.kills,
        escaped: d.stats.escaped,
        risen: d.stats.risen,
        rounds: d.bt.round,
        units: d.bt.units.len(),
        secs: t0.elapsed().as_secs_f32(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(8);
    let which = args.get(2).map(String::as_str).unwrap_or("both");
    let cap: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(40);
    let classes: Vec<Class> = match which {
        "foundry" => vec![Class::Foundry],
        "swarm" => vec![Class::Swarm],
        _ => vec![Class::Foundry, Class::Swarm],
    };
    let r = data::defense();
    let c = |k: &str| r.curve[k];
    println!(
        "defense: {n} per leader, at most {cap} waves; waves {} rounds apart; curve: foundry {} ×{}, swarm {} ×{}",
        r.wave_rounds,
        c("foundry").first,
        c("foundry").growth,
        c("swarm").first,
        c("swarm").growth
    );
    let names = ["Отец колосса", "Изобретатель", "Маньяк", "Зодчий", "Матка", "Разум улья", "Пожиратель", "Чума"];
    // every defense of every leader at once: leader by leader, the pool stood waiting on each one's longest defense
    let only: Option<usize> = std::env::var("ONLY").ok().and_then(|s| s.parse().ok());
    let jobs: Vec<(Class, usize, u64)> = classes
        .iter()
        .flat_map(|&c| (0..c.leaders().len()).filter(|&l| only.is_none_or(|o| o == l)).flat_map(move |l| (0..n).map(move |s| (c, l, s))))
        .collect();
    let mut played: Vec<(Class, usize, Out)> = jobs.into_par_iter().map(|(c, l, s)| (c, l, play(c, l, 1000 + s * 7919, cap))).collect();
    let interval = |won: usize, n: usize| 196.0 * (won as f32 / n as f32 * (1.0 - won as f32 / n as f32) / n as f32).sqrt();
    for class in classes {
        let mut won_class = (0, 0);
        for li in (0..class.leaders().len()).filter(|&l| only.is_none_or(|o| o == l)) {
            let name = names[li + if class == Class::Foundry { 0 } else { 4 }];
            let outs: Vec<Out> = {
                let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut played).into_iter().partition(|(c, l, _)| *c == class && *l == li);
                played = rest;
                mine.into_iter().map(|(_, _, o)| o).collect()
            };
            let won_n = outs.iter().filter(|o| o.won).count();
            won_class = (won_class.0 + won_n, won_class.1 + outs.len());
            let mut waves: Vec<u32> = outs.iter().map(|o| o.broken).collect();
            waves.sort();
            let mean = waves.iter().sum::<u32>() as f32 / n as f32;
            let held15 = outs.iter().filter(|o| o.won).count() as f32 / n as f32 * 100.0;
            let falls: Vec<String> = outs.iter().filter_map(|o| o.fell.map(|(w, c)| format!("{w}{c}"))).collect();
            let avg = |f: &dyn Fn(&Out) -> f32| outs.iter().map(f).sum::<f32>() / n as f32;
            // who did the most: the three kinds that dealt the most damage, their share
            let mut dealt: Vec<(String, i32)> = vec![];
            for o in &outs {
                for (k, v) in &o.dealt {
                    match dealt.iter_mut().find(|e| &e.0 == k) {
                        Some(e) => e.1 += v,
                        None => dealt.push((k.clone(), *v)),
                    }
                }
            }
            dealt.sort_by_key(|e| std::cmp::Reverse(e.1));
            let total: i32 = dealt.iter().map(|e| e.1).sum::<i32>().max(1);
            let top: Vec<String> = dealt.iter().take(3).map(|(k, v)| format!("{k} {:.0} %", *v as f32 * 100.0 / total as f32)).collect();
            // where the money came from: each source's share
            let names_src = ["kills", "trophies", "mines", "interest", "calls", "waves", "lull"];
            let sums: Vec<f32> = (0..Src::ALL.len()).map(|i| outs.iter().map(|o| o.income[i]).sum::<f32>()).collect();
            let all: f32 = sums.iter().sum::<f32>().max(1.0);
            let income: Vec<String> = sums.iter().zip(names_src).filter(|(v, _)| **v > 0.0).map(|(v, k)| format!("{k} {:.0} %", v * 100.0 / all)).collect();
            // how often each of the hero's trials was met
            let trials: Vec<String> = (0..2)
                .map(|i| {
                    let mut have: Vec<u32> = outs.iter().filter_map(|o| o.trials.get(i).map(|t| t.0)).collect();
                    have.sort();
                    let met = outs.iter().filter(|o| o.trials.get(i).is_some_and(|t| t.1)).count() as f32 * 100.0 / n as f32;
                    format!("{met:.0} % (median {})", have.get(have.len() / 2).copied().unwrap_or(0))
                })
                .collect();
            println!(
                "{name:<13} waves: mean {mean:>5.1}, median {:>3}, {}–{}; won: {held15:>3.0} % ±{:.0} | built {:.0}, cast {:.0}, hatched {:.0}, kills {:.0}, got away {:.0}, risen {:.0} | rounds {:.0}, bodies {:.0}, {:.1} s | fell at: {} | dealt: {} | income {:.0}: {} | trials {}",
                waves[waves.len() / 2],
                waves[0],
                waves[waves.len() - 1],
                interval(won_n, outs.len()),
                avg(&|o| o.built as f32),
                avg(&|o| o.cast as f32),
                avg(&|o| o.hatched as f32),
                avg(&|o| o.kills as f32),
                avg(&|o| o.escaped as f32),
                avg(&|o| o.risen as f32),
                avg(&|o| o.rounds as f32),
                avg(&|o| o.units as f32),
                avg(&|o| o.secs),
                falls.join(" "),
                top.join(", "),
                all / n as f32,
                income.join(", "),
                trials.join(" / ")
            );
        }
        if won_class.1 > 0 && only.is_none() {
            println!("{:<13} won: {:.0} % ±{:.0}", format!("{class:?}"), won_class.0 as f32 * 100.0 / won_class.1 as f32, interval(won_class.0, won_class.1));
        }
    }
}
