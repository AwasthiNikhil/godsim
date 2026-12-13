//! Godot bridge for the S0-lite core (Decision C1: same process). Display and input only: it reads the
//! world and advances it, never changes history. Floats here are display-only.
use godot::prelude::*;
use sim_core::creature::Creature;
use sim_core::fixed::Fx;
use sim_core::record::{DeathCause, Event};
use sim_core::rng::EntityId;
use sim_core::{ActionKind, BodyMode, InitialWorldConfig, Moon, SimParams, World};
use sim_records::{Answer, CauseKind, Recorder};
use std::collections::{HashMap, VecDeque};

mod species;
mod terrain;
mod view3d;

struct GodsimExtension;

#[gdextension]
unsafe impl ExtensionLibrary for GodsimExtension {}

fn f(v: Fx) -> f64 {
    v.raw() as f64 / 65536.0
}

const FEED_LINES: usize = 3000;

/// One death in the feed: cause (0 starved, 1 exposure, 2 eaten, 3 old age), victim lineage,
/// killer lineage (`u32::MAX` if none), and the BBCode line.
#[derive(serde::Serialize, serde::Deserialize)]
struct Death {
    cause: u8,
    root: u32,
    killer_root: u32,
    line: String,
}

/// What the follow view knows about one creature (E2: life history, traits, kills).
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Life {
    id: Option<EntityId>,
    root: u32,
    born: u64,
    parent: Option<u32>,
    traits: String,
    children: Vec<u32>,
    kills: Vec<(u64, u32, u32)>, // tick, victim, victim lineage
    death: Option<String>,
    arrived: bool, // brought in by the player
}

#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
pub struct Sim {
    world: World,
    names: HashMap<EntityId, u32>,
    // ponytail: every creature ever is kept (~100 B each, ~30 MB per 3,000 ticks); prune or page out for long runs.
    lives: Vec<Life>,
    feed: VecDeque<Death>,
    // ponytail: records in memory (~40 MB per 3,000 ticks at 96×48); a file per save once saves carry them.
    rec: Recorder,
    v3: view3d::View3d,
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

fn answer_bbcode(a: &Answer) -> String {
    let mut s = format!("[b]{}[/b]", a.question);
    if a.links.is_empty() {
        s += "\n[color=#8a94a0]Nothing recorded to answer from (its deaths are older than the recent window).[/color]";
    }
    for l in &a.links {
        let colour = match l.kind {
            CauseKind::Direct => "#ffffff",
            CauseKind::Condition => "#e8b04a",
            CauseKind::Selection => "#9fd49f",
            CauseKind::Chance => "#42d4f4",
            CauseKind::Player => "#f032e6",
        };
        s += &format!("\n[color={colour}]{}[/color]  {}", l.kind.word(), l.text);
    }
    s += &format!(
        "\n[color=#8a94a0]Recorded: every line cites {} record(s) in the history.[/color]",
        a.links.iter().map(|l| l.cites.len()).sum::<usize>()
    );
    s
}

impl Sim {
    fn wrap(world: World) -> Sim {
        let living: Vec<Creature> = world.creatures().to_vec();
        let rec = Recorder::open(":memory:", &world).expect("in-memory records");
        let mut sim = Sim {
            world,
            names: HashMap::new(),
            lives: Vec::new(),
            feed: VecDeque::new(),
            rec,
            v3: Default::default(),
        };
        for c in &living {
            sim.see(c, None);
        }
        sim
    }

    fn from_bytes(b: &[u8]) -> Result<Sim, String> {
        let rest = b
            .strip_prefix(b"GSPLANET1".as_slice())
            .ok_or("not a planet save")?;
        let mut parts = Vec::new();
        let mut r = rest;
        for _ in 0..3 {
            if r.len() < 8 {
                return Err("truncated save".into());
            }
            let n = u64::from_le_bytes(r[..8].try_into().unwrap()) as usize;
            let body = r.get(8..8 + n).ok_or("truncated save")?;
            parts.push(body);
            r = &r[8 + n..];
        }
        let world = World::load(parts[0])?;
        let rec = Recorder::from_bytes(parts[1], &world).map_err(|e| e.to_string())?;
        let (names, lives, feed): (Vec<(EntityId, u32)>, Vec<Life>, VecDeque<Death>) =
            postcard::from_bytes(parts[2]).map_err(|e| e.to_string())?;
        Ok(Sim {
            world,
            names: names.into_iter().collect(),
            lives,
            feed,
            rec,
            v3: Default::default(),
        })
    }

    fn name(&mut self, id: EntityId) -> u32 {
        let next = self.names.len() as u32;
        let n = *self.names.entry(id).or_insert(next);
        if n == next {
            self.lives.push(Life {
                id: Some(id),
                ..Life::default()
            }); // `lives` is indexed by name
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
        if let Err(e) = self.rec.record(&self.world, &events) {
            godot_error!("records: {e}");
        }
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
                Event::Arrival { id, .. } => {
                    if let Some(c) = born.get(&id) {
                        self.see(c, None);
                        let n = self.name(id) as usize;
                        self.lives[n].arrived = true;
                    }
                }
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
        Gd::from_object(Sim::wrap(World::new(seed as u64, cfg, params)))
    }

    /// A planet made by the player (universe view). `moon_mass` 0 = no moon. Bodies are always on.
    /// `temp_offset` comes from the orbit (display-side physics); the core just adds it everywhere.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn create_planet(
        seed: i64,
        width: i64,
        height: i64,
        star_energy: f64,
        temp_offset: f64,
        tilt_deg: f64,
        moon_mass: f64,
        water_level: f64,
        year_ticks: i64,
        founders: i64,
    ) -> Gd<Sim> {
        let fx = |v: f64| Fx::from_raw((v * 65536.0).round() as i64);
        let (width, height) = (width as u32, height as u32);
        let cfg = InitialWorldConfig {
            width,
            height,
            founders: if founders < 0 {
                (width * height / 8).max(50)
            } else {
                founders as u32
            },
            star_energy: fx(star_energy),
            base_temp_offset: fx(temp_offset),
            axial_tilt_deg: fx(tilt_deg),
            moon: (moon_mass > 0.0).then(|| Moon {
                mass: fx(moon_mass),
                distance: Fx::ONE,
            }),
            water_level: fx(water_level),
        };
        let params = SimParams {
            bodies: BodyMode::On,
            year_ticks: year_ticks.max(40) as u64,
            ..SimParams::default()
        };
        Gd::from_object(Sim::wrap(World::new(seed as u64, cfg, params)))
    }

    /// God action: heat (positive) or cool the whole planet by `degrees`, from the next tick. Recorded in
    /// the input log, so it is part of history and a possible cause in Why? answers.
    #[func]
    fn heat(&mut self, degrees: f64) {
        self.world
            .submit_action(ActionKind::TemperatureOffset(Fx::from_raw(
                (degrees * 65536.0).round() as i64,
            )));
    }

    /// God action: set the sea level (terrain height units, 0–1), from the next tick. Recorded likewise.
    #[func]
    fn set_sea(&mut self, level: f64) {
        self.world
            .submit_action(ActionKind::WaterLevel(Fx::from_raw(
                (level.clamp(0.0, 1.0) * 65536.0).round() as i64,
            )));
    }

    #[func]
    fn sea_level(&self) -> f64 {
        f(self.world.env().water_level)
    }

    /// Current planet-wide temperature offset (orbit + the player's heating and cooling).
    #[func]
    fn temp_offset(&self) -> f64 {
        f(self.world.env().temp_offset)
    }

    /// Mean temperature over all cells, in degrees.
    #[func]
    fn mean_temperature(&self) -> f64 {
        let t = &self.world.env().temperature;
        t.iter().map(|&v| f(v)).sum::<f64>() / t.len().max(1) as f64
    }

    #[func]
    fn lineage_count(&self) -> i64 {
        let mut roots: Vec<u32> = self.world.creatures().iter().map(|c| c.root).collect();
        roots.sort_unstable();
        roots.dedup();
        roots.len() as i64
    }

    /// Detailed terrain (display only): RGB8, `k` pixels per cell, image row 0 = north. Coastline follows
    /// the current tide; colours from plants and temperature; hill shading. `dots` draws creatures.
    #[func]
    fn terrain_rgb(&self, k: i64, dots: bool) -> PackedByteArray {
        PackedByteArray::from(terrain::render(&self.world, k.max(1) as usize, dots))
    }

    /// God power: a species the player designed, `count` of them placed together where the body and
    /// the liked temperature suit. Returns the new lineage number. Recorded in the input log.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn design_species(
        &mut self,
        legs: bool,
        fins: bool,
        shell: bool,
        diet: f64,
        scale: f64,
        temp_opt: f64,
        count: i64,
    ) -> i64 {
        let g = species::designed(legs, fins, shell, diet, scale, temp_opt);
        let list = species::arrivals(&self.world, vec![g; count.clamp(1, 500) as usize], 1);
        self.world.introduce(list) as i64
    }

    /// God power: carry up to `count` living members of `lineage` from another world into this one
    /// (copies: the source keeps its own). Returns the new lineage number here, or -1 if none live.
    #[func]
    fn carry_from(&mut self, from: Gd<Sim>, lineage: i64, count: i64) -> i64 {
        let genomes: Vec<sim_core::genome::Genome> = {
            let src = from.bind();
            let members: Vec<&Creature> = src
                .world
                .creatures()
                .iter()
                .filter(|c| c.root as i64 == lineage)
                .collect();
            let n = members.len();
            let k = (count.max(1) as usize).min(n);
            (0..k)
                .map(|i| members[i * n / k.max(1)].genome.clone())
                .collect()
        };
        if genomes.is_empty() {
            return -1;
        }
        let list = species::arrivals(&self.world, genomes, 2 + lineage as u64);
        self.world.introduce(list) as i64
    }

    /// Living members of a lineage.
    #[func]
    fn lineage_size(&self, lineage: i64) -> i64 {
        self.world
            .creatures()
            .iter()
            .filter(|c| c.root as i64 == lineage)
            .count() as i64
    }

    /// Terrain heights (0..1) per cell, row 0 = south; and the scale the 3D view uses for them.
    #[func]
    fn heights(&self) -> PackedFloat32Array {
        PackedFloat32Array::from(view3d::heights(&self.world))
    }

    #[func]
    fn height_scale(&self) -> f32 {
        view3d::HS
    }

    /// Sea surface now (sea level plus the current tide), in the same 0..1 units as heights.
    #[func]
    fn sea_now(&self) -> f32 {
        view3d::sea_now(&self.world)
    }

    /// 3D bodies built from each creature's body parts. `colours`: one per creature in `creatures()`
    /// order. Returns 6 MultiMesh buffers (body, limb, fin, mouth, eye, shell; 16 floats per instance)
    /// then a PackedVector3Array of display positions in the same order as `creatures()`.
    #[func]
    fn bodies3d(&mut self, colours: PackedColorArray) -> VarArray {
        let cols: Vec<[f32; 4]> = colours
            .as_slice()
            .iter()
            .map(|c| [c.r, c.g, c.b, c.a])
            .collect();
        let hs = view3d::heights(&self.world);
        let (bufs, pos) = self.v3.build(&self.world, &hs, &cols);
        let mut out = VarArray::new();
        for b in bufs {
            out.push(&PackedFloat32Array::from(b).to_variant());
        }
        let v: Vec<Vector3> = pos.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
        out.push(&PackedVector3Array::from(v).to_variant());
        out
    }

    /// Ticks per year (seasons) and per tide cycle, so the universe view can place orbits and moons by
    /// simulation time.
    #[func]
    fn year_ticks(&self) -> i64 {
        self.world.params().year_ticks as i64
    }

    #[func]
    fn tide_ticks(&self) -> i64 {
        self.world.params().tide_period_ticks as i64
    }

    /// Write a full-state save (checkpoint). Returns false on an I/O error.
    #[func]
    fn save_to(&mut self, path: GString) -> bool {
        std::fs::write(path.to_string(), self.save_bytes().to_vec()).is_ok()
    }

    /// Everything about this planet: the world, its records (Why? answers) and the stories the view
    /// keeps (names, lives, deaths feed). `load_bytes` restores it exactly.
    #[func]
    fn save_bytes(&mut self) -> PackedByteArray {
        let records = self.rec.to_bytes().unwrap_or_else(|e| {
            godot_error!("records: {e}");
            Vec::new()
        });
        let names: Vec<(EntityId, u32)> = self.names.iter().map(|(k, v)| (*k, *v)).collect();
        let view =
            postcard::to_stdvec(&(names, &self.lives, &self.feed)).expect("view state serialises");
        let mut out = b"GSPLANET1".to_vec();
        for part in [self.world.save(), records, view] {
            out.extend((part.len() as u64).to_le_bytes());
            out.extend(part);
        }
        PackedByteArray::from(out)
    }

    #[func]
    fn load_bytes(bytes: PackedByteArray) -> Option<Gd<Sim>> {
        match Sim::from_bytes(bytes.as_slice()) {
            Ok(s) => Some(Gd::from_object(s)),
            Err(e) => {
                godot_error!("load planet: {e}");
                None
            }
        }
    }

    /// Load a save. The view's records (life stories, feed) restart from the loaded tick.
    /// Returns null (and logs why) if the file is missing or not a readable save.
    #[func]
    fn load_from(path: GString) -> Option<Gd<Sim>> {
        match std::fs::read(path.to_string())
            .map_err(|e| e.to_string())
            .and_then(|b| Sim::from_bytes(&b))
        {
            Ok(s) => Some(Gd::from_object(s)),
            Err(e) => {
                godot_error!("load {path}: {e}");
                None
            }
        }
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

    /// "Why did it die?" in BBCode, from the records only. Empty if alive or not recorded.
    #[func]
    fn why_creature(&self, n: i64) -> GString {
        let id = self.lives.get(n as usize).and_then(|l| l.id);
        let s = id
            .and_then(|id| self.rec.why_death(id))
            .map(|a| answer_bbcode(&a))
            .unwrap_or_default();
        GString::from(s.as_str())
    }

    /// "Why did this lineage die out?" in BBCode. Empty if it has not died out.
    #[func]
    fn why_lineage(&self, lineage: i64) -> GString {
        let s = self
            .rec
            .why_extinction(lineage as u32)
            .map(|a| answer_bbcode(&a))
            .unwrap_or_default();
        GString::from(s.as_str())
    }

    /// Extinct lineages, newest first: [tick, lineage, tick, lineage, …].
    #[func]
    fn extinctions(&self) -> PackedInt64Array {
        self.rec
            .extinctions()
            .into_iter()
            .flat_map(|(t, l)| [t as i64, l as i64])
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
            None if l.arrived => format!("brought in by you at t{}\n", l.born),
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
