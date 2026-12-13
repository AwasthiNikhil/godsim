//! God powers over life: design a species, or carry a lineage from one world to another. Both go
//! into the world as one `Introduce` action (genomes + places), so they are recorded and replayable.

use sim_core::World;
use sim_core::abilities::Abilities;
use sim_core::body::{BodyGraph, Design};
use sim_core::environment::Habitat;
use sim_core::fixed::{Fx, Sat};
use sim_core::genome::Genome;
use sim_core::input::Arrival;
use sim_core::spatial::Pos;

fn fx(v: f64) -> Fx {
    Fx::from_raw((v * 65536.0).round() as i64)
}

pub fn designed(
    legs: bool,
    fins: bool,
    shell: bool,
    diet: f64,
    scale: f64,
    temp_opt: f64,
) -> Genome {
    let mut sat = Sat::default();
    let d = Design {
        legs,
        fins,
        shell,
        hunter: diet >= 0.3,
        scale: fx(scale.clamp(0.5, 2.0)),
    };
    Genome::designed(
        fx(diet.clamp(0.0, 1.0)),
        fx(temp_opt),
        BodyGraph::designed(&d, &mut sat),
    )
}

/// Places for `genomes` (display-side choice; once chosen they are part of the recorded action):
/// a spot that suits the first genome's body and liked temperature, then scattered nearby.
pub fn arrivals(w: &World, genomes: Vec<Genome>, salt: u64) -> Vec<Arrival> {
    let Some(g0) = genomes.first() else {
        return Vec::new();
    };
    let mut sat = Sat::default();
    let a = Abilities::of(g0, Fx::ONE, &mut sat);
    let (land, water) = a
        .map(|a| (a.land_speed.raw(), a.water_speed.raw()))
        .unwrap_or((1, 1));
    let suits = |h: Habitat| {
        let wet = matches!(h, Habitat::DeepWater | Habitat::ShallowWater);
        if water * 2 > land * 3 {
            wet
        } else if land * 2 > water * 3 {
            !wet
        } else {
            h != Habitat::DeepWater
        }
    };
    let env = w.env();
    let (gw, gh) = (w.grid().width() as usize, w.grid().height() as usize);
    let mut rng = salt ^ w.tick().wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    // Best spot: suitable ground, closest to the liked temperature (random among near-equals).
    let t_opt = g0.temp_opt.raw();
    let mut best = (i64::MAX, 0usize);
    for i in 0..gw * gh {
        if !suits(env.habitat[i]) {
            continue;
        }
        let score = (env.temperature[i].raw() - t_opt).abs() + (next() % 65536) as i64 * 2;
        if score < best.0 {
            best = (score, i);
        }
    }
    let (cx, cy) = ((best.1 % gw) as i64, (best.1 / gw) as i64);
    let near: Vec<usize> = (-5..=5i64)
        .flat_map(|dy| (-5..=5i64).map(move |dx| (dx, dy)))
        .filter_map(|(dx, dy)| {
            let y = cy + dy;
            if y < 0 || y >= gh as i64 {
                return None;
            }
            let i = y as usize * gw + (cx + dx).rem_euclid(gw as i64) as usize;
            suits(env.habitat[i]).then_some(i)
        })
        .collect();
    let near = if near.is_empty() { vec![best.1] } else { near };
    genomes
        .into_iter()
        .map(|genome| {
            let i = near[(next() % near.len() as u64) as usize];
            let jx = Fx::from_raw((next() % 65536) as i64);
            let jy = Fx::from_raw((next() % 65536) as i64);
            let pos = Pos {
                x: Fx::from_raw(Fx::from_int((i % gw) as i32).raw() + jx.raw()),
                y: Fx::from_raw(Fx::from_int((i / gw) as i32).raw() + jy.raw()),
            };
            Arrival { genome, pos }
        })
        .collect()
}
