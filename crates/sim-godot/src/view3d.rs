//! Display-only 3D data for the surface view: creature bodies built from their actual body parts
//! (E4 body graphs), placed on the terrain and facing where they last moved. Reads the world only;
//! body growth runs on a throwaway saturation counter.

use sim_core::World;
use sim_core::abilities::HUNTER_DIET;
use sim_core::body::{Function, GrowthLimits, grow};
use sim_core::fixed::{Fx, Sat};
use sim_core::rng::EntityId;
use std::collections::HashMap;

/// Vertical scale: terrain height 0..1 becomes 0..HS cells.
pub const HS: f32 = 7.0;

fn f(v: Fx) -> f32 {
    v.raw() as f32 / 65536.0
}

/// One part in body space, normalised so the whole body spans about 1.
#[derive(Clone, Copy)]
struct P {
    func: usize,
    x: f32,
    y: f32,
    a: f32,
    len: f32,
    w: f32,
}

/// Buckets of instances, one per mesh kind.
pub const KINDS: usize = 6; // body, limb, fin, mouth, eye, shell

#[derive(Default)]
pub struct View3d {
    parts: HashMap<EntityId, Vec<P>>,
    last: HashMap<EntityId, (f32, f32, f32)>, // x, y, heading (radians, sim axes)
}

fn bilinear(v: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let x = x - 0.5;
    let y = (y - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let xi = |d: i64| (x0 as i64 + d).rem_euclid(w as i64) as usize;
    let yi = |d: usize| (y0 as usize + d).min(h - 1);
    let g = |a: usize, b: usize| v[b * w + a];
    let a = g(xi(0), yi(0)) + (g(xi(1), yi(0)) - g(xi(0), yi(0))) * tx;
    let b = g(xi(0), yi(1)) + (g(xi(1), yi(1)) - g(xi(0), yi(1))) * tx;
    a + (b - a) * ty
}

pub fn heights(w: &World) -> Vec<f32> {
    w.env().height.iter().map(|&h| f(h)).collect()
}

pub fn sea_now(w: &World) -> f32 {
    f(w.env().water_level) + f(w.env().tide)
}

fn body_parts(c: &sim_core::creature::Creature) -> Vec<P> {
    let mut sat = Sat::default();
    let tree = c
        .genome
        .body
        .as_ref()
        .and_then(|b| grow(b, &GrowthLimits::default(), &mut sat));
    let mut ps: Vec<P> = match tree {
        Some(t) => t
            .parts
            .iter()
            .map(|p| P {
                func: match p.function {
                    Function::Core | Function::Segment => 0,
                    Function::Limb => 1,
                    Function::Fin => 2,
                    Function::Mouth => 3,
                    Function::Sensor => 4,
                    Function::Shell => 5,
                },
                x: f(p.x),
                y: f(p.y),
                a: f(p.angle).to_radians(),
                len: f(p.length),
                w: f(p.width),
            })
            .collect(),
        None => vec![P {
            func: 0,
            x: -0.5,
            y: 0.0,
            a: 0.0,
            len: 1.0,
            w: 0.6,
        }],
    };
    // Normalise to span ~1, centred on the parts' mean.
    let (mut cx, mut cy) = (0.0, 0.0);
    for p in &ps {
        cx += p.x + p.a.cos() * p.len / 2.0;
        cy += p.y + p.a.sin() * p.len / 2.0;
    }
    let n = ps.len() as f32;
    let (cx, cy) = (cx / n, cy / n);
    let mut r: f32 = 0.01;
    for p in &ps {
        for t in [0.0, 1.0] {
            let (x, y) = (
                p.x + p.a.cos() * p.len * t - cx,
                p.y + p.a.sin() * p.len * t - cy,
            );
            r = r.max((x * x + y * y).sqrt());
        }
    }
    let s = 0.5 / r;
    for p in &mut ps {
        p.x = (p.x - cx) * s;
        p.y = (p.y - cy) * s;
        p.len *= s;
    }
    ps
}

type V3 = [f32; 3];
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn norm(a: V3) -> V3 {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    mul(a, 1.0 / l)
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Godot MultiMesh buffer entry: 3×4 transform (rows) + RGBA.
fn push(buf: &mut Vec<f32>, c0: V3, c1: V3, c2: V3, o: V3, col: [f32; 4]) {
    for r in 0..3 {
        buf.extend([c0[r], c1[r], c2[r], o[r]]);
    }
    buf.extend(col);
}

impl View3d {
    /// Instance buffers per kind, and each creature's display position (same order as `creatures()`).
    /// `colours`: RGBA per creature in that order.
    pub fn build(
        &mut self,
        w: &World,
        heights: &[f32],
        colours: &[[f32; 4]],
    ) -> (Vec<Vec<f32>>, Vec<V3>) {
        let (gw, gh) = (w.grid().width() as usize, w.grid().height() as usize);
        let sea = sea_now(w);
        let mut bufs: Vec<Vec<f32>> = vec![Vec::new(); KINDS];
        let mut pos = Vec::with_capacity(w.creatures().len());
        let alive: std::collections::HashSet<EntityId> =
            w.creatures().iter().map(|c| c.id).collect();
        self.parts.retain(|id, _| alive.contains(id));
        self.last.retain(|id, _| alive.contains(id));
        for (i, c) in w.creatures().iter().enumerate() {
            let (x, y) = (f(c.pos.x), f(c.pos.y));
            let head = match self.last.get(&c.id) {
                Some(&(px, py, ph)) => {
                    let mut dx = x - px;
                    if dx > gw as f32 / 2.0 {
                        dx -= gw as f32;
                    } else if dx < -(gw as f32) / 2.0 {
                        dx += gw as f32;
                    }
                    let dy = y - py;
                    if dx * dx + dy * dy > 1e-4 {
                        dy.atan2(dx)
                    } else {
                        ph
                    }
                }
                None => (c.id.to_bits() % 628) as f32 / 100.0,
            };
            self.last.insert(c.id, (x, y, head));
            let parts = self.parts.entry(c.id).or_insert_with(|| body_parts(c));
            let size = f(c.abilities.size);
            let span = 0.35 + 0.16 * size; // body length in cells
            let ground = bilinear(heights, gw, gh, x, y);
            let swim = ground < sea;
            let base_y = if swim {
                (sea * HS - 0.12 - span * 0.2).max(ground * HS + span * 0.3)
            } else {
                ground * HS + span * 0.32
            };
            let o: V3 = [x, base_y, gh as f32 - y];
            pos.push(o);
            // Sim axes (x east, y north) → 3D (X east, Z south).
            let fw: V3 = [head.cos(), 0.0, -head.sin()];
            let up: V3 = [0.0, 1.0, 0.0];
            let lat = cross(up, fw); // body +y
            let to_w = |bx: f32, by: f32, bz: f32| {
                add(
                    add(mul(fw, bx * span), mul(lat, by * span)),
                    mul(up, bz * span),
                )
            };
            let col = colours.get(i).copied().unwrap_or([0.7, 0.7, 0.7, 1.0]);
            let hunter = c.genome.diet >= HUNTER_DIET;
            for p in parts.iter() {
                let d2 = (p.a.cos(), p.a.sin());
                let wd = (p.len * p.w).max(0.04);
                let mid = (p.x + d2.0 * p.len / 2.0, p.y + d2.1 * p.len / 2.0);
                match p.func {
                    0 | 5 => {
                        let dir = norm(to_w(d2.0, d2.1, 0.0));
                        let side = norm(cross(up, dir));
                        let (lk, wk, hk, lift, colr) = if p.func == 0 {
                            (1.0, 1.0, 0.9, 0.0, col)
                        } else {
                            (1.15, 1.35, 0.75, 0.12, [0.32, 0.27, 0.22, 1.0])
                        };
                        push(
                            &mut bufs[if p.func == 0 { 0 } else { 5 }],
                            mul(dir, p.len.max(wd) * span * lk),
                            mul(up, wd * span * hk),
                            mul(side, wd * span * wk),
                            add(o, to_w(mid.0, mid.1, lift)),
                            colr,
                        );
                    }
                    1 => {
                        // Legs angle down to the ground; in water they trail.
                        let down = if swim { -0.2 } else { -0.9 };
                        let dir = norm(to_w(d2.0 * 0.55, d2.1 * 0.55, down));
                        let side = norm(cross(up, dir));
                        let back = norm(cross(dir, side));
                        let l = p.len.max(0.15) * span;
                        let start = add(o, to_w(p.x, p.y, 0.0));
                        let dark = [col[0] * 0.6, col[1] * 0.6, col[2] * 0.6, 1.0];
                        push(
                            &mut bufs[1],
                            mul(side, wd * span * 0.6),
                            mul(dir, l),
                            mul(back, wd * span * 0.6),
                            add(start, mul(dir, l / 2.0)),
                            dark,
                        );
                    }
                    2 => {
                        let dir = norm(to_w(d2.0, d2.1, 0.0));
                        let side = norm(cross(up, dir));
                        let light = [
                            col[0] * 0.8 + 0.12,
                            col[1] * 0.8 + 0.12,
                            col[2] * 0.8 + 0.12,
                            1.0,
                        ];
                        push(
                            &mut bufs[2],
                            mul(dir, p.len * span * 0.8),
                            mul(up, 0.025 * span),
                            mul(side, wd * span * 0.7),
                            add(o, to_w(mid.0, mid.1, 0.0)),
                            light,
                        );
                    }
                    3 => {
                        let dir = norm(to_w(d2.0, d2.1, 0.0));
                        let side = norm(cross(up, dir));
                        let jaw = if hunter {
                            [0.95, 0.2, 0.15, 1.0]
                        } else {
                            [0.9, 0.8, 0.6, 1.0]
                        };
                        push(
                            &mut bufs[3],
                            mul(side, wd * span * 0.7),
                            mul(dir, p.len.max(0.1) * span * 0.8),
                            mul(up, wd * span * 0.6),
                            add(o, to_w(mid.0, mid.1, 0.0)),
                            jaw,
                        );
                    }
                    _ => {
                        let tip = add(o, to_w(p.x + d2.0 * p.len, p.y + d2.1 * p.len, 0.15));
                        let r = (0.07 * span).max(0.03);
                        push(
                            &mut bufs[4],
                            [r, 0.0, 0.0],
                            [0.0, r, 0.0],
                            [0.0, 0.0, r],
                            tip,
                            [0.97, 0.97, 0.9, 1.0],
                        );
                    }
                }
            }
        }
        (bufs, pos)
    }
}
