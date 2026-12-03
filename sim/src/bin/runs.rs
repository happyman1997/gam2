//! Whole runs by a simple bot, many per leader: how often a run is won, where it is lost (the battle, and the world's
//! faction it was against: О — the Order, П — the Graveyard, Ч — the Thicket), how many bodies the army brings to the
//! bosses, and how full the enemy's side gets. Two bots: one takes every find, one passes them all.
//! `cargo run --release --bin runs -- 40 [takes|both] [foundry|swarm]`; `HEAT=n` — at that level of Heat.

use rayon::prelude::*;
use sim::run::{self, Class, Kind, Reward, Run, ROOM};

struct Out {
    won: bool,
    battles: u32,
    lost_at: Option<(u32, Kind, u8, char)>,
    /// How many bodies the army brings to each boss (fights 5, 10, 15), for the bosses reached.
    boss: Vec<usize>,
    full: u32,
    seen: u32,
}

fn road(r: &Run) -> usize {
    let (me, _) = r.fighters();
    let rate = |i: usize| -> f32 {
        let (e, w) = (&r.path[i].enemy, r.path[i].weather);
        (0..8u64).filter(|&k| run::play_in(&me, e, 31 + k, w).won).count() as f32 / 8.0
    };
    let battles: Vec<usize> = (0..r.path.len()).filter(|&i| r.path[i].kind.is_battle()).collect();
    if battles.len() < 2 {
        return battles.first().copied().unwrap_or(0);
    }
    let rates: Vec<f32> = battles.iter().map(|&i| rate(i)).collect();
    if rates[1] >= 0.9 {
        return battles[1];
    }
    if rates[1] > rates[0] {
        battles[1]
    } else {
        battles[0]
    }
}

/// The spoils taken: the Foundry a golem while its leadership holds one, else a module; the swarm a mutation (the
/// dull bot passes every find); the leader's first growth; the rest as it comes.
fn spoils(r: &mut Run, rewards: &[Reward], takes: bool) {
    let class = r.class;
    for rw in rewards {
        match rw {
            Reward::Find(offers) => {
                let mut took = false;
                if takes {
                    let body_first = class == Class::Foundry;
                    let mut order: Vec<&run::Offer> = offers.iter().collect();
                    order.sort_by_key(|o| (o.find == run::Find::Units) != body_first);
                    for o in order {
                        let to = r.targets(o).into_iter().next();
                        if (o.find == run::Find::Units || to.is_some()) && r.take_find(o, to.as_ref()) {
                            took = true;
                            break;
                        }
                    }
                }
                if !took {
                    r.pass_find();
                }
            }
            Reward::Growth(keys) => r.grow(&keys[0]),
            other => {
                if r.can_take(other) {
                    r.take(other)
                }
            }
        }
    }
}

fn play(class: Class, leader: usize, seed: u64, takes: bool) -> Out {
    let heat: u8 = std::env::var("HEAT").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut r = Run::start(class, leader, seed, heat, vec![]);
    let mut boss = vec![];
    let (mut full, mut seen) = (0, 0);
    let mut lost_at = None;
    while r.over.is_none() {
        // the road: the dull bot always the first; the one that takes its finds looks at the enemies as a player
        // does — eight quick battles each — and goes the harder way (an elite, a dangerous road: more spoils) only
        // when it is all but sure, else the battle it is likelier to win
        let pick = if takes { road(&r) } else { 0 };
        let node = r.path[pick].clone();
        match node.kind {
            k if k.is_battle() => {
                let room: i32 = node.enemy.iter().map(run::room_cost).sum();
                seen += 1;
                if room * 10 >= ROOM * 9 {
                    full += 1;
                }
                let (me, _) = r.fighters();
                if node.kind == Kind::Boss {
                    boss.push(me.len());
                }
                let res = run::play_in(&me, &node.enemy, r.battle_seed(), node.weather);
                if !res.won {
                    let f = match r.faction().key.as_str() {
                        "order" => 'О',
                        "graveyard" => 'П',
                        _ => 'Ч',
                    };
                    lost_at = Some((r.next_fight(), node.kind, node.danger, f));
                }
                let rewards = r.after_battle(&node, &res);
                spoils(&mut r, &rewards, takes);
                r.fork();
            }
            Kind::Merchant => {
                let mut shop = r.shop();
                if takes {
                    for i in 0..shop.offers.len() {
                        let to = r.targets(&shop.offers[i].0).into_iter().next();
                        r.buy_offer(&mut shop, i, to.as_ref());
                    }
                }
                r.buy_service(&mut shop);
                r.left_stop();
            }
            Kind::Event => {
                // the taking bot the option that looks worth most; the dull one the first it can
                let opt = if takes { r.bot_option(node.event) } else { (0..3).find(|&o| r.event_can(node.event, o)).unwrap_or(0) };
                let out = r.event_choose(node.event, opt);
                spoils(&mut r, &out.rewards, takes);
                if let Some(amb) = out.fight {
                    let (me, _) = r.fighters();
                    let res = run::play_in(&me, &amb.enemy, r.battle_seed(), amb.weather);
                    let rewards = r.after_battle(&amb, &res);
                    spoils(&mut r, &rewards, takes);
                }
                r.left_stop();
            }
            Kind::Camp => {
                r.camp_rest();
                r.left_stop();
            }
            _ => unreachable!(),
        }
    }
    Out { won: r.over == Some(true), battles: r.fight, lost_at, boss, full, seen }
}

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    println!("| Лидер | Бот | Походов выиграно | Боёв в среднем | Тел к боссам 5 / 10 / 15 | Враг упёрся в зону | Где проиграны |");
    println!("|---|---|---|---|---|---|---|");
    let mut total = [(0usize, 0u64); 2];
    let names = ["Отец колосса", "Изобретатель", "Маньяк", "Зодчий", "Матка", "Разум улья", "Пожиратель", "Чума"];
    // `foundry` or `swarm` third: that class only
    let only = std::env::args().nth(3);
    for class in [Class::Foundry, Class::Swarm] {
        if only.as_deref().is_some_and(|o| o != if class == Class::Foundry { "foundry" } else { "swarm" }) {
            continue;
        }
        for leader in 0..4 {
            // `takes` after the count: the bot that takes its finds only (twice as quick, for tuning)
            let bots: &[bool] = if std::env::args().nth(2).as_deref() == Some("takes") { &[true] } else { &[true, false] };
            for &takes in bots {
                let outs: Vec<Out> = (0..n).into_par_iter().map(|s| play(class, leader, 7000 + s * 31, takes)).collect();
                let won = outs.iter().filter(|o| o.won).count();
                let t = &mut total[usize::from(!takes)];
                t.0 += won;
                t.1 += n;
                let battles = outs.iter().map(|o| o.battles as f32).sum::<f32>() / n as f32;
                let at = |b: usize| -> String {
                    let v: Vec<f32> = outs.iter().filter_map(|o| o.boss.get(b)).map(|&x| x as f32).collect();
                    if v.is_empty() { "—".into() } else { format!("{:.0}", v.iter().sum::<f32>() / v.len() as f32) }
                };
                let full: u32 = outs.iter().map(|o| o.full).sum();
                let seen: u32 = outs.iter().map(|o| o.seen).sum();
                let mut lost: Vec<String> = outs
                    .iter()
                    .filter_map(|o| o.lost_at)
                    .map(|(f, k, d, w)| format!("{f}{}{w}", match (k, d) { (Kind::Boss, _) => "Б", (Kind::Elite, _) => "Э", (_, 2) => "о", _ => "" }))
                    .collect();
                lost.sort();
                println!(
                    "| {} | {} | {}/{} | {:.1} | {} / {} / {} | {:.0}% | {} |",
                    names[if class == Class::Foundry { leader } else { 4 + leader }],
                    if takes { "берёт" } else { "пропускает" },
                    won,
                    n,
                    battles,
                    at(0),
                    at(1),
                    at(2),
                    100.0 * full as f32 / seen.max(1) as f32,
                    lost.join(" ")
                );
            }
        }
    }
    for (k, (won, all)) in total.iter().enumerate() {
        println!("\n{}: {won}/{all} походов ({:.0}%)", if k == 0 { "берёт" } else { "пропускает" }, 100.0 * *won as f32 / (*all).max(1) as f32);
    }
}
