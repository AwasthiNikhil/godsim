//! Godot bridge for the S0-lite core (Decision C1: same process). Display and input only: it reads the
//! world and advances it, never changes history. Floats here are display-only.
use godot::prelude::*;
use sim_core::creature::Creature;
use sim_core::fixed::Fx;
use sim_core::record::{DeathCause, Event};
use sim_core::rng::EntityId;
use sim_core::{BodyMode, InitialWorldConfig, SimParams, World};
use std::collections::{HashMap, VecDeque};

struct GodsimExtension;

#[gdextension]
unsafe impl ExtensionLibrary for GodsimExtension {}

fn f(v: Fx) -> f64 {
    v.raw() as f64 / 65536.0
}

const FEED_LINES: usize = 3000;

/// One death in the feed: cause (0 starved, 1 exposure, 2 eaten, 3 old age), victim lineage,
/// killer lineage (`u32::MAX` if none), and the BBCode line.
struct Death {
    cause: u8,
    root: u32,
    killer_root: u32,
    line: String,
}

/// What the follow view knows about one creature (E2: life history, traits, kills).
#[derive(Default)]
struct Life {
    root: u32,
    born: u64,
    parent: Option<u32>,
    traits: String,
    children: Vec<u32>,
    kills: Vec<(u64, u32, u32)>, // tick, victim, victim lineage
    death: Option<String>,
}

#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
pub struct Sim {
    world: World,
    names: HashMap<EntityId, u32>,
    // ponytail: every creature ever is kept (~100 B each, ~30 MB per 3,000 ticks); prune or page out for long runs.
    lives: Vec<Life>,
    feed: VecDeque<Death>,
}

fn traits(c: &Creature) -> String {
    let a = &c.abilities;
    let g = &c.genome;
    format!(
        "size {:.1}, diet {:.2}{}\nwalks {:.2}, swims {:.2}, armour {:.2}\nlikes temperature {:.2}±{:.2}\nlifespan {}, child energy {:.1}",
        f(a.size),
        f(g.diet),
        if g.diet >= sim_core::abilities::HUNTER_DIET {
            " (hunter)"
        } else {
            ""
        },
        f(a.land_speed),
        f(a.water_speed),
        f(a.defence),
        f(g.temp_opt),
        f(g.temp_tol),
        g.lifespan_ticks,
        f(g.repro_energy),
    )
}

impl Sim {
    fn name(&mut self, id: EntityId) -> u32 {
        let next = self.names.len() as u32;
        let n = *self.names.entry(id).or_insert(next);
        if n == next {
            self.lives.push(Life::default()); // `lives` is indexed by name
        }
        n
    }

    /// Record a creature the first time it is seen (founders at start, children on the tick they are born).
    fn see(&mut self, c: &Creature, parent: Option<u32>) {
        let n = self.name(c.id) as usize;
        let l = &mut self.lives[n];
        l.root = c.root;
        l.born = c.birth_tick;
        l.parent = parent;
        l.traits = traits(c);
    }

    fn link(n: u32) -> String {
        format!("[url={n}]#{n}[/url]")
    }

    fn step(&mut self) {
        self.world.advance(1);
        let events = self.world.drain_events();
        // Children born this tick, by ID, so births can record their traits.
        let tick = self.world.tick();
        let born: HashMap<EntityId, Creature> = self
            .world
            .creatures()
            .iter()
            .filter(|c| c.birth_tick + 1 >= tick)
            .map(|c| (c.id, c.clone()))
            .collect();
        for e in events {
            match e {
                Event::Birth {
                    tick,
                    id,
                    parent,
                    root,
                    ..
                } => {
                    let p = self.name(parent);
                    let n = self.name(id);
                    match born.get(&id) {
                        Some(c) => self.see(c, Some(p)),
                        None => {
                            // Born and gone within the same tick: no traits to read.
                            let l = &mut self.lives[n as usize];
                            (l.root, l.born, l.parent) = (root, tick, Some(p));
                        }
                    }
                    self.lives[p as usize].children.push(n);
                }
                Event::Death {
                    tick,
                    id,
                    root,
                    age,
                    cause,
                    ..
                } => {
                    let n = self.name(id);
                    let mut killer_root = u32::MAX;
                    let what = match cause {
                        DeathCause::Eaten { by } => {
                            let k = self.name(by);
                            let kroot = self.lives[k as usize].root;
                            killer_root = kroot;
                            self.lives[k as usize].kills.push((tick, n, root));
                            format!("eaten by {} (lineage {kroot})", Self::link(k))
                        }
                        DeathCause::Starved => "starved".into(),
                        DeathCause::Exposure => "died of exposure".into(),
                        DeathCause::OldAge => "died of old age".into(),
                    };
                    let line = format!(
                        "t{tick} {} (lineage {root}) {what} at age {age}",
                        Self::link(n)
                    );
                    self.lives[n as usize].death = Some(format!("died t{tick}, age {age}: {what}"));
                    let code = match cause {
                        DeathCause::Starved => 0,
                        DeathCause::Exposure => 1,
                        DeathCause::Eaten { .. } => 2,
                        DeathCause::OldAge => 3,
                    };
                    self.feed.push_front(Death {
                        cause: code,
                        root,
                        killer_root,
                        line,
                    });
                    self.feed.truncate(FEED_LINES);
                }
                Event::ActionApplied { .. } => {}
            }
        }
    }
}

#[godot_api]
impl Sim {
    /// Same world as `sim-cli` with the same seed, size and `--bodies` flag.
    #[func]
    fn create(seed: i64, width: i64, height: i64, bodies: bool) -> Gd<Sim> {
        let (width, height) = (width as u32, height as u32);
        let cfg = InitialWorldConfig {
            width,
            height,
            founders: (width * height / 8).max(50),
            ..Default::default()
        };
        let mut params = SimParams::default();
        if bodies {
            params.bodies = BodyMode::On;
        }
        let world = World::new(seed as u64, cfg, params);
        let founders: Vec<Creature> = world.creatures().to_vec();
        let mut sim = Sim {
            world,
            names: HashMap::new(),
            lives: Vec::new(),
            feed: VecDeque::new(),
        };
        for c in &founders {
            sim.see(c, None);
        }
        Gd::from_object(sim)
    }

    /// Write a full-state save (checkpoint). Returns false on an I/O error.
    #[func]
    fn save_to(&self, path: GString) -> bool {
        std::fs::write(path.to_string(), self.world.save()).is_ok()
    }

    /// Load a save. The view's records (life stories, feed) restart from the loaded tick.
    /// Returns null (and logs why) if the file is missing or not a readable save.
    #[func]
    fn load_from(path: GString) -> Option<Gd<Sim>> {
        let world = match std::fs::read(path.to_string())
            .map_err(|e| e.to_string())
            .and_then(|b| World::load(&b))
        {
            Ok(w) => w,
            Err(e) => {
                godot_error!("load {path}: {e}");
                return None;
            }
        };
        let living: Vec<Creature> = world.creatures().to_vec();
        let mut sim = Sim {
            world,
            names: HashMap::new(),
            lives: Vec::new(),
            feed: VecDeque::new(),
        };
        for c in &living {
            sim.see(c, None);
        }
        Some(Gd::from_object(sim))
    }

    #[func]
    fn advance(&mut self, ticks: i64) {
        for _ in 0..ticks {
            self.step();
        }
    }

    #[func]
    fn tick(&self) -> i64 {
        self.world.tick() as i64
    }

    /// First 8 bytes of the state hash as hex, the same string `sim-cli determinism` prints.
    #[func]
    fn hash_hex(&self) -> GString {
        let s: String = self.world.state_hash()[..8]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        GString::from(s.as_str())
    }

    #[func]
    fn creature_count(&self) -> i64 {
        self.world.creatures().len() as i64
    }

    #[func]
    fn width(&self) -> i64 {
        self.world.grid().width() as i64
    }

    #[func]
    fn height(&self) -> i64 {
        self.world.grid().height() as i64
    }

    /// One byte per cell, row 0 = south pole: 0 deep, 1 shallow, 2 tidal flat, 3 lowland, 4 highland.
    #[func]
    fn habitat(&self) -> PackedByteArray {
        self.world.env().habitat.iter().map(|&h| h as u8).collect()
    }

    /// Living creatures, 6 floats each: name, x, y, lineage, size, diet.
    #[func]
    fn creatures(&mut self) -> PackedFloat32Array {
        let cs: Vec<Creature> = self.world.creatures().to_vec();
        let mut out = Vec::with_capacity(cs.len() * 6);
        for c in &cs {
            out.extend([
                self.name(c.id) as f32,
                f(c.pos.x) as f32,
                f(c.pos.y) as f32,
                c.root as f32,
                f(c.abilities.size) as f32,
                f(c.genome.diet) as f32,
            ]);
        }
        PackedFloat32Array::from(out)
    }

    /// Latest deaths first, BBCode with `[url=name]` links. `cause` -1 = all, else 0 starved, 1 exposure,
    /// 2 eaten, 3 old age. `lineage` -1 = all, else deaths where it is the victim's or the killer's lineage.
    #[func]
    fn feed(&self, cause: i64, lineage: i64, max: i64) -> PackedStringArray {
        self.feed
            .iter()
            .filter(|d| cause < 0 || d.cause as i64 == cause)
            .filter(|d| lineage < 0 || d.root as i64 == lineage || d.killer_root as i64 == lineage)
            .take(max as usize)
            .map(|d| GString::from(d.line.as_str()))
            .collect()
    }

    /// Parent (if any) followed by children.
    #[func]
    fn family(&self, n: i64) -> PackedInt32Array {
        let Some(l) = self.lives.get(n as usize) else {
            return PackedInt32Array::new();
        };
        l.parent
            .iter()
            .chain(&l.children)
            .map(|&c| c as i32)
            .collect()
    }

    /// Lineage of any creature ever seen, or -1.
    #[func]
    fn lineage_of(&self, n: i64) -> i64 {
        self.lives.get(n as usize).map_or(-1, |l| l.root as i64)
    }

    /// For following: `n` if alive, else its oldest living descendant (breadth-first), else -1.
    #[func]
    fn living_descendant(&self, n: i64) -> i64 {
        let alive: std::collections::HashSet<u32> = self
            .world
            .creatures()
            .iter()
            .filter_map(|c| self.names.get(&c.id).copied())
            .collect();
        let mut queue = VecDeque::from([n as u32]);
        while let Some(c) = queue.pop_front() {
            if alive.contains(&c) {
                return c as i64;
            }
            if let Some(l) = self.lives.get(c as usize) {
                queue.extend(&l.children);
            }
        }
        -1
    }

    /// One creature's story in BBCode: origin, traits, children, kills, death.
    #[func]
    fn life(&self, n: i64) -> GString {
        let Some(l) = self.lives.get(n as usize) else {
            return GString::from("-");
        };
        let mut s = format!("[b]#{n}[/b]  lineage {}\n", l.root);
        s += &match l.parent {
            None => "founder\n".to_string(),
            Some(p) => format!("born t{} to {}\n", l.born, Self::link(p)),
        };
        s += &l.traits;
        s += &format!("\nchildren: {}", l.children.len());
        for c in l.children.iter().take(12) {
            s += &format!(" {}", Self::link(*c));
        }
        if l.children.len() > 12 {
            s += " …";
        }
        if !l.kills.is_empty() {
            s += &format!("\n[color=#ff8a7a]kills: {}[/color]", l.kills.len());
            for (t, v, r) in &l.kills {
                s += &format!("\n  t{t} {} (lineage {r})", Self::link(*v));
            }
        }
        s += "\n";
        s += l.death.as_deref().unwrap_or("alive");
        GString::from(s.as_str())
    }
}
