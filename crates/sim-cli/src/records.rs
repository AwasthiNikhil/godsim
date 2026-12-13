//! `records`: run a world with the S2 recorder on, then report storage, recording cost, the usefulness
//! diagnostics of validation_plan.md S2-core (measure 2), and sample answers.

use sim_core::record::{DeathCause, Event};
use sim_core::{InitialWorldConfig, SimParams, World};
use sim_records::{Answer, CauseKind, Recorder};
use std::time::Instant;

fn print(a: &Answer) {
    println!("  {}", a.question);
    for l in &a.links {
        let cites: Vec<String> = l.cites.iter().take(3).map(|c| format!("{c:?}")).collect();
        println!(
            "    [{:<9}] {}   <- {}{}",
            l.kind.word(),
            l.text,
            cites.join(", "),
            if l.cites.len() > 3 { ", …" } else { "" }
        );
    }
}

pub fn records(seed: u64, cfg: InitialWorldConfig, params: SimParams, ticks: u64, path: &str) {
    let _ = std::fs::remove_file(path);
    let t0 = Instant::now();
    let mut plain = World::new(seed, cfg.clone(), params.clone());
    plain.advance(ticks);
    let plain_time = t0.elapsed();

    let t0 = Instant::now();
    let mut w = World::new(seed, cfg, params);
    let mut rec = Recorder::open(path, &w).expect("open records");
    let mut last: [Option<sim_core::rng::EntityId>; 4] = [None; 4];
    for _ in 0..ticks {
        w.advance(1);
        let ev = w.drain_events();
        rec.record(&w, &ev).expect("record");
        for e in &ev {
            if let Event::Death { id, cause, .. } = e {
                let k = match cause {
                    DeathCause::Eaten { .. } => 0,
                    DeathCause::Starved => 1,
                    DeathCause::Exposure => 2,
                    DeathCause::OldAge => 3,
                };
                last[k] = Some(*id);
            }
        }
    }
    let rec_time = t0.elapsed();
    assert_eq!(
        plain.state_hash(),
        w.state_hash(),
        "recording changed history"
    );

    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
        + std::fs::metadata(format!("{path}-wal"))
            .map(|m| m.len())
            .unwrap_or(0);
    let gens = w.stats().generations(ticks).unwrap_or(0);
    println!("{ticks} ticks, {gens} generations, hash unchanged by recording");
    println!(
        "time: {plain_time:.2?} plain, {rec_time:.2?} recording ({:.1}x)",
        rec_time.as_secs_f64() / plain_time.as_secs_f64()
    );
    println!("records file: {} KB ({path})", bytes / 1024);
    for (t, n) in rec.sizes() {
        println!("  {t:<16} {n} rows");
    }

    // Usefulness (diagnostic only, never a target).
    let ex = rec.extinctions();
    let mut reach = 0;
    let mut chance = 0;
    let mut len = 0;
    let mut rival = 0;
    for (_, l) in &ex {
        let a = rec.why_extinction(*l).unwrap();
        len += a.links.len();
        if a.links
            .iter()
            .take(4)
            .any(|x| matches!(x.kind, CauseKind::Condition | CauseKind::Player))
        {
            reach += 1;
        }
        if a.links.iter().any(|x| x.kind == CauseKind::Chance) {
            chance += 1;
        }
        if a.links.iter().any(|x| x.kind == CauseKind::Selection) {
            rival += 1;
        }
    }
    let n = ex.len().max(1);
    println!(
        "extinctions: {}; chain reaches a condition or player action within 4 links: {}%; mentions chance: {}%; names a rival lineage: {}%; mean links: {:.1}",
        ex.len(),
        100 * reach / n,
        100 * chance / n,
        100 * rival / n,
        len as f64 / n as f64
    );

    println!("\nSample answers:");
    for (t, l) in ex.iter().take(2) {
        let _ = t;
        print(&rec.why_extinction(*l).unwrap());
    }
    for id in last.iter().flatten() {
        if let Some(a) = rec.why_death(*id) {
            print(&a);
        }
    }
}
