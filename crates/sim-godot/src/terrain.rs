//! Display-only terrain rendering from the simulation's fields: height, sea level and current tide,
//! temperature, plants. Smooth (bilinear) with hill shading and a little fixed noise for coastline detail.
//! Reads the world, never writes it.

use sim_core::World;
use sim_core::fixed::Fx;

fn f(v: Fx) -> f32 {
    v.raw() as f32 / 65536.0
}

type Rgb = [f32; 3];

fn hex(c: u32) -> Rgb {
    [
        ((c >> 16) & 255) as f32,
        ((c >> 8) & 255) as f32,
        (c & 255) as f32,
    ]
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Fixed per-pixel value noise in [-1, 1] (display only, the same every frame).
fn noise(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 32767.5 - 1.0
}

/// Smooth noise: bilinear over a coarse lattice, so coastlines wiggle instead of speckle.
fn smooth_noise(x: f32, y: f32, period: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i64, y0 as i64);
    let n = |dx: i64, dy: i64| {
        noise(
            ((ix + dx).rem_euclid(period as i64)) as u32,
            (iy + dy).max(0) as u32,
        )
    };
    let a = n(0, 0) + (n(1, 0) - n(0, 0)) * fx;
    let b = n(0, 1) + (n(1, 1) - n(0, 1)) * fx;
    a + (b - a) * fy
}

struct Field<'a> {
    v: &'a [f32],
    w: usize,
    h: usize,
}

impl Field<'_> {
    /// Bilinear sample at continuous cell coordinates (cell centres at integers); x wraps, y clamps.
    fn at(&self, x: f32, y: f32) -> f32 {
        let y = y.clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x.floor(), y.floor());
        let (tx, ty) = (x - x0, y - y0);
        let xi = |d: i64| (x0 as i64 + d).rem_euclid(self.w as i64) as usize;
        let yi = |d: usize| (y0 as usize + d).min(self.h - 1);
        let g = |xx: usize, yy: usize| self.v[yy * self.w + xx];
        let a = g(xi(0), yi(0)) + (g(xi(1), yi(0)) - g(xi(0), yi(0))) * tx;
        let b = g(xi(0), yi(1)) + (g(xi(1), yi(1)) - g(xi(0), yi(1))) * tx;
        a + (b - a) * ty
    }
}

/// RGB8 image, `k` pixels per cell, image row 0 = north. With `dots`, creatures are drawn too.
pub fn render(w: &World, k: usize, dots: bool) -> Vec<u8> {
    let env = w.env();
    let (gw, gh) = (w.grid().width() as usize, w.grid().height() as usize);
    let conv = |v: &[Fx]| v.iter().map(|&x| f(x)).collect::<Vec<f32>>();
    let (height, temp, plant) = (conv(&env.height), conv(&env.temperature), conv(&env.plant));
    let cap = f(w.params().plant_cap).max(0.001);
    let field = |v| Field { v, w: gw, h: gh };
    let (hf, tf, pf) = (field(&height), field(&temp), field(&plant));
    let sea = f(env.water_level) + f(env.tide);
    let (pw, ph) = (gw * k, gh * k);
    let mut out = vec![0u8; pw * ph * 3];

    let deep = hex(0x0b2347);
    let shallow = hex(0x2f7fb8);
    let surf = hex(0x6fb6d6);
    let ice = hex(0xd8e8f0);
    let sand = hex(0xd8c79a);
    let wet_sand = hex(0xa8996e);
    let dry = hex(0xb79f6c);
    let lush = hex(0x2e6a2b);
    let desert = hex(0xdcc289);
    let tundra = hex(0x8c907c);
    let snow = hex(0xf1f5f8);
    let rock = hex(0x7a7068);

    let step = 1.0 / k as f32;
    for py in 0..ph {
        // Continuous cell coordinates: image row 0 is the north edge (sim row gh-1).
        let cy = gh as f32 - (py as f32 + 0.5) * step - 0.5;
        for px in 0..pw {
            let cx = (px as f32 + 0.5) * step - 0.5;
            let n = smooth_noise(
                px as f32 / k as f32 * 3.0,
                py as f32 / k as f32 * 3.0,
                (gw * 3) as u32,
            ) * 0.018
                + noise(px as u32, py as u32) * 0.003;
            let h = hf.at(cx, cy) + n;
            let t = tf.at(cx, cy) + n * 80.0;
            let pl = (pf.at(cx, cy) / cap).clamp(0.0, 1.0);
            let col = if h < sea {
                let depth = sea - h;
                if t < -6.0 {
                    mix(ice, shallow, (t + 12.0) / 6.0 * 0.4)
                } else if depth < 0.012 {
                    mix(surf, shallow, depth / 0.012)
                } else {
                    mix(shallow, deep, (depth - 0.012) / 0.2)
                }
            } else {
                let e = h - sea;
                let base = if e < 0.012 {
                    // Beach; the band the tide uncovers is wet.
                    if h < f(env.water_level) + 0.06 && env.tide.raw() != 0 {
                        wet_sand
                    } else {
                        sand
                    }
                } else {
                    let veg = mix(dry, lush, pl.powf(0.7));
                    let warm = if t > 28.0 {
                        mix(veg, desert, (t - 28.0) / 10.0 * (1.0 - pl))
                    } else {
                        veg
                    };
                    let cold = if t < 2.0 {
                        mix(warm, tundra, (2.0 - t) / 8.0)
                    } else {
                        warm
                    };
                    let high = mix(cold, rock, (h - 0.68) / 0.12);
                    if t < -8.0 {
                        mix(high, snow, (-8.0 - t) / 6.0)
                    } else {
                        high
                    }
                };
                // Hill shading: light from the north-west.
                let dx = hf.at(cx + 0.5, cy) - hf.at(cx - 0.5, cy);
                let dy = hf.at(cx, cy + 0.5) - hf.at(cx, cy - 0.5);
                let shade = (1.0 + (-dx + dy) * 3.5).clamp(0.62, 1.32);
                [base[0] * shade, base[1] * shade, base[2] * shade]
            };
            let o = (py * pw + px) * 3;
            for c in 0..3 {
                out[o + c] = col[c].clamp(0.0, 255.0) as u8;
            }
        }
    }
    if dots {
        for c in w.creatures() {
            let x = ((f(c.pos.x) * k as f32) as usize).min(pw - 1);
            let y = (((gh as f32 - f(c.pos.y)) * k as f32) as usize).min(ph - 1);
            let col = if c.genome.diet >= sim_core::abilities::HUNTER_DIET {
                [255, 70, 50]
            } else {
                [255, 244, 200]
            };
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (xx, yy) = ((x + dx) % pw, (y + dy).min(ph - 1));
                out[(yy * pw + xx) * 3..][..3].copy_from_slice(&col);
            }
        }
    }
    out
}
