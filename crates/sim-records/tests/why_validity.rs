//! S2 validity (validation_plan.md S2-core, measure 1; plan item 48): every recorded answer matches the
//! ground truth, every link cites a record, chance and old age are reported as such, and recording does not
//! change history.

use sim_core::record::{DeathCause, Event};
use sim_core::{BodyMode, InitialWorldConfig, SimParams, World};
use sim_records::{CauseKind, Cite, Recorder};

fn world(bodies: BodyMode) -> World {
    let cfg = InitialWorldConfig {
        width: 48,
        height: 24,
        founders: 144,
        ..Default::default()
    };
    World::new(
        3,
        cfg,
        SimParams {
            bodies,
            ..SimParams::default()
        },
    )
}

#[test]
fn answers_match_ground_truth_and_cite_records() {
    for bodies in [BodyMode::Off, BodyMode::On] {
        let mut w = world(bodies);
        let mut rec = Recorder::open(":memory:", &w).unwrap();
        let mut truth = Vec::new();
        for _ in 0..800 {
            w.advance(1);
            let ev = w.drain_events();
            rec.record(&w, &ev).unwrap();
            if w.tick() > 800 - sim_records::WINDOW / 2 {
                truth.extend(ev.into_iter().filter_map(|e| match e {
                    Event::Death { id, cause, .. } => Some((id, cause)),
                    _ => None,
                }));
            }
        }
        assert!(truth.len() > 200, "enough deaths to test");
        let mut kinds = [0; 4];
        for (id, cause) in &truth {
            let a = rec.why_death(*id).expect("recent death is answered");
            assert!(a.links.iter().all(|l| !l.cites.is_empty()));
            let text = a.links[0].text.clone();
            match cause {
                DeathCause::Eaten { .. } => {
                    kinds[0] += 1;
                    assert!(text.starts_with("eaten"), "{text}");
                    assert!(
                        a.links.iter().any(|l| l.kind == CauseKind::Chance),
                        "kills say chance played a part"
                    );
                }
                DeathCause::Starved => {
                    kinds[1] += 1;
                    assert!(
                        text.starts_with("ran out of energy at age")
                            && !text.contains("hot or cold"),
                        "{text}"
                    );
                }
                DeathCause::Exposure => {
                    kinds[2] += 1;
                    assert!(text.contains("too hot or cold"), "{text}");
                }
                DeathCause::OldAge => {
                    kinds[3] += 1;
                    assert!(text.contains("inherited lifespan"), "{text}");
                }
            }
        }
        assert!(
            kinds.iter().filter(|&&k| k > 0).count() >= 3,
            "several causes covered: {kinds:?}"
        );
        // Extinctions: recorded with cited causes; every cited death is still readable.
        let ex = rec.extinctions();
        assert!(!ex.is_empty(), "some lineage died out in 800 ticks");
        for (_, lineage) in ex {
            let a = rec.why_extinction(lineage).unwrap();
            assert!(!a.links.is_empty());
            for l in &a.links {
                assert!(!l.cites.is_empty());
                for c in &l.cites {
                    assert!(matches!(
                        c,
                        Cite::Death(_) | Cite::Action(_) | Cite::Sample { .. }
                    ));
                }
            }
        }
    }
}

#[test]
fn recording_does_not_change_history() {
    let mut plain = world(BodyMode::On);
    plain.advance(500);
    let mut w = world(BodyMode::On);
    let mut rec = Recorder::open(":memory:", &w).unwrap();
    for _ in 0..500 {
        w.advance(1);
        let ev = w.drain_events();
        rec.record(&w, &ev).unwrap();
        for c in w.creatures().iter().take(3) {
            let _ = rec.why_death(c.id);
        }
    }
    assert_eq!(plain.state_hash(), w.state_hash());
}
