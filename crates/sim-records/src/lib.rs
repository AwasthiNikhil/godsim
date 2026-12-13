//! S2 records and the "Why?" answers built from them (design §7–8).
//!
//! - `deaths`: the recent-window cause record. Every death with its conditions, kept for `WINDOW` ticks,
//!   except rows a fact cites, which are kept for good.
//! - `facts` + `cause_links`: notable events (lineage extinctions so far) with typed, cited causes.
//!   Permanent: never dropped to save space.
//! - `lineage_samples`: each living lineage's size and mean traits every `SAMPLE_EVERY` ticks. Permanent.
//! - `actions`: player actions as applied (input log mirror), so causes can cite them.
//!
//! Validity rule: a `Link` cannot be built without at least one citation, and every answer is made from
//! templates filled with recorded values, never free text. Recording only reads the world.

use rusqlite::{Connection, params};
use sim_core::World;
use sim_core::creature::Creature;
use sim_core::fixed::Fx;
use sim_core::record::{DeathCause, Event};
use sim_core::rng::EntityId;
use std::collections::{BTreeMap, HashMap};

/// Ticks a death stays in the recent-window record. [Provisional]
pub const WINDOW: u64 = 1000;
/// Ticks between lineage samples. [Provisional]
pub const SAMPLE_EVERY: u64 = 50;
/// Ticks before an extinction whose deaths explain it. [Provisional]
pub const EXTINCTION_LOOKBACK: u64 = 200;

fn f(v: Fx) -> f64 {
    v.raw() as f64 / 65536.0
}

/// Creature key: the low 64 bits of its ID (IDs are hashes, so collisions are negligible).
fn id_key(id: EntityId) -> i64 {
    id.to_bits() as u64 as i64
}

/// Stored measurements are thousandths as integers: 2–3 bytes on disk instead of 8 for a float.
fn milli(v: Fx) -> i64 {
    (v.raw() as i128 * 1000 / 65536) as i64
}

fn get_milli(r: &rusqlite::Row, i: usize) -> rusqlite::Result<f64> {
    Ok(r.get::<_, i64>(i)? as f64 / 1000.0)
}

/// The five cause kinds of design §7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CauseKind {
    Direct,
    Condition,
    Selection,
    Chance,
    Player,
}

impl CauseKind {
    pub fn word(self) -> &'static str {
        match self {
            CauseKind::Direct => "direct",
            CauseKind::Condition => "condition",
            CauseKind::Selection => "selection",
            CauseKind::Chance => "chance",
            CauseKind::Player => "player",
        }
    }
    fn parse(s: &str) -> CauseKind {
        match s {
            "direct" => CauseKind::Direct,
            "selection" => CauseKind::Selection,
            "chance" => CauseKind::Chance,
            "player" => CauseKind::Player,
            _ => CauseKind::Condition,
        }
    }
}

/// What a link rests on. Rendered as `death 123`, `sample t500 lineage 23`, `action 4`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cite {
    Death(i64),
    Sample { tick: u64, lineage: u32 },
    Action(i64),
}

impl Cite {
    fn encode(&self) -> String {
        match self {
            Cite::Death(r) => format!("death:{r}"),
            Cite::Sample { tick, lineage } => format!("sample:{tick}:{lineage}"),
            Cite::Action(r) => format!("action:{r}"),
        }
    }
    fn decode(s: &str) -> Option<Cite> {
        let mut p = s.split(':');
        match (p.next()?, p.next()?, p.next()) {
            ("death", r, None) => Some(Cite::Death(r.parse().ok()?)),
            ("action", r, None) => Some(Cite::Action(r.parse().ok()?)),
            ("sample", t, Some(l)) => Some(Cite::Sample {
                tick: t.parse().ok()?,
                lineage: l.parse().ok()?,
            }),
            _ => None,
        }
    }
}

/// Every answer here comes from the records: "Recorded" in design §8 terms.
#[derive(Clone, Debug)]
pub struct Link {
    pub kind: CauseKind,
    pub text: String,
    pub cites: Vec<Cite>,
}

impl Link {
    /// The only way to make a link. No citation, no link (validity rule).
    fn new(kind: CauseKind, text: String, cites: Vec<Cite>) -> Link {
        assert!(!cites.is_empty(), "a cause link must cite a record");
        Link { kind, text, cites }
    }
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub question: String,
    pub links: Vec<Link>,
}

pub struct Recorder {
    db: Connection,
    /// Living count per lineage after the last recorded tick.
    alive: HashMap<u32, u32>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS deaths (
  row INTEGER PRIMARY KEY, tick INTEGER, creature INTEGER, lineage INTEGER, age INTEGER, cause TEXT,
  killer INTEGER, killer_lineage INTEGER, killer_size INTEGER, attack_chance INTEGER,
  cell INTEGER, habitat INTEGER, food_here INTEGER, food_mean INTEGER, crowd INTEGER,
  temperature INTEGER, temp_opt INTEGER, temp_tol INTEGER, upkeep INTEGER, size INTEGER, defence INTEGER, lifespan INTEGER,
  kept INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS deaths_creature ON deaths(creature);
CREATE INDEX IF NOT EXISTS deaths_lineage ON deaths(lineage, tick);
CREATE TABLE IF NOT EXISTS facts (id INTEGER PRIMARY KEY, tick INTEGER, kind TEXT, lineage INTEGER);
CREATE TABLE IF NOT EXISTS cause_links (fact INTEGER, pos INTEGER, kind TEXT, text TEXT, cites TEXT);
CREATE TABLE IF NOT EXISTS lineage_samples (
  tick INTEGER, lineage INTEGER, count INTEGER, cells INTEGER, size REAL, diet REAL, land REAL, water REAL,
  defence REAL, lifespan REAL, repro REAL, temp_opt REAL, PRIMARY KEY (tick, lineage));
CREATE TABLE IF NOT EXISTS actions (row INTEGER PRIMARY KEY, tick INTEGER, seq INTEGER);
CREATE TABLE IF NOT EXISTS arrivals (lineage INTEGER PRIMARY KEY, tick INTEGER);
";

const DEATH_COLS: &str = "row, tick, age, cause, killer_lineage, killer_size, attack_chance, habitat, \
    food_here, food_mean, crowd, temperature, temp_opt, temp_tol, upkeep, size, defence, lifespan";

/// One `deaths` row as read back.
#[derive(Clone, Debug)]
struct DeathRow {
    row: i64,
    tick: u64,
    age: u32,
    cause: String,
    killer_lineage: u32,
    killer_size: f64,
    attack_chance: f64,
    habitat: Option<u8>,
    food_here: f64,
    food_mean: f64,
    crowd: u32,
    temperature: f64,
    temp_opt: f64,
    temp_tol: f64,
    upkeep: f64,
    size: f64,
    defence: f64,
    lifespan: u32,
}

fn death_row(r: &rusqlite::Row) -> rusqlite::Result<DeathRow> {
    Ok(DeathRow {
        row: r.get(0)?,
        tick: r.get(1)?,
        age: r.get(2)?,
        cause: r.get(3)?,
        killer_lineage: r.get(4)?,
        killer_size: get_milli(r, 5)?,
        attack_chance: get_milli(r, 6)?,
        habitat: r.get(7)?,
        food_here: get_milli(r, 8)?,
        food_mean: get_milli(r, 9)?,
        crowd: r.get(10)?,
        temperature: get_milli(r, 11)?,
        temp_opt: get_milli(r, 12)?,
        temp_tol: get_milli(r, 13)?,
        upkeep: get_milli(r, 14)?,
        size: get_milli(r, 15)?,
        defence: get_milli(r, 16)?,
        lifespan: r.get(17)?,
    })
}

const HAB_NAMES: [&str; 5] = [
    "deep water",
    "shallow water",
    "tidal flat",
    "lowland",
    "highland",
];

fn cause_word(c: DeathCause) -> &'static str {
    match c {
        DeathCause::Starved => "starved",
        DeathCause::Exposure => "exposure",
        DeathCause::Eaten { .. } => "eaten",
        DeathCause::OldAge => "old_age",
    }
}

impl Recorder {
    /// `path` may be `":memory:"`. Starts from the world's current living lineages.
    pub fn open(path: &str, w: &World) -> rusqlite::Result<Recorder> {
        let db = Connection::open(path)?;
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = OFF;")?;
        db.execute_batch(SCHEMA)?;
        let mut r = Recorder {
            db,
            alive: HashMap::new(),
        };
        r.alive = counts(w.creatures());
        Ok(r)
    }

    /// The whole record store as bytes (for saving with the world).
    pub fn to_bytes(&mut self) -> rusqlite::Result<Vec<u8>> {
        Ok(self.db.serialize(rusqlite::MAIN_DB)?.to_vec())
    }

    /// A record store from `to_bytes`, continuing from world `w` (the world saved with it).
    pub fn from_bytes(bytes: &[u8], w: &World) -> rusqlite::Result<Recorder> {
        let mut db = Connection::open_in_memory()?;
        db.deserialize_read_exact(rusqlite::MAIN_DB, bytes, bytes.len(), false)?;
        db.execute_batch(SCHEMA)?; // tables added since the save
        Ok(Recorder {
            db,
            alive: counts(w.creatures()),
        })
    }

    /// Record one advance: call after `World::advance` with the drained events.
    pub fn record(&mut self, w: &World, events: &[Event]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        {
            let mut ins = tx.prepare_cached(
                "INSERT INTO deaths (tick, creature, lineage, age, cause, killer, killer_lineage, killer_size,
                 attack_chance, cell, habitat, food_here, food_mean, crowd, temperature, temp_opt, temp_tol,
                 upkeep, size, defence, lifespan) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
            )?;
            let mut act = tx.prepare_cached("INSERT INTO actions (tick, seq) VALUES (?1, ?2)")?;
            for e in events {
                match e {
                    Event::Death {
                        tick,
                        id,
                        root,
                        age,
                        cause,
                        ctx,
                    } => {
                        let killer = match cause {
                            DeathCause::Eaten { by } => Some(id_key(*by)),
                            _ => None,
                        };
                        ins.execute(params![
                            tick,
                            id_key(*id),
                            root,
                            age,
                            cause_word(*cause),
                            killer,
                            ctx.killer_root,
                            milli(ctx.killer_size),
                            milli(ctx.attack_chance),
                            ctx.cell,
                            ctx.habitat.map(|h| h as u8),
                            milli(ctx.food_here),
                            milli(ctx.food_mean),
                            ctx.crowd,
                            milli(ctx.temperature),
                            milli(ctx.temp_opt),
                            milli(ctx.temp_tol),
                            milli(ctx.upkeep),
                            milli(ctx.size),
                            milli(ctx.defence),
                            ctx.lifespan,
                        ])?;
                    }
                    Event::ActionApplied { tick, seq } => {
                        act.execute(params![tick, seq])?;
                    }
                    Event::Arrival { tick, root, .. } => {
                        tx.execute(
                            "INSERT OR IGNORE INTO arrivals VALUES (?1, ?2)",
                            params![root, tick],
                        )?;
                    }
                    Event::Birth { .. } => {}
                }
            }
        }
        let tick = w.tick();
        if tick.is_multiple_of(SAMPLE_EVERY) {
            sample(&tx, w)?;
        }
        // Extinctions: lineages alive before this advance and gone now.
        let now = counts(w.creatures());
        let mut gone: Vec<u32> = self
            .alive
            .keys()
            .filter(|r| !now.contains_key(r))
            .copied()
            .collect();
        gone.sort();
        for lineage in gone {
            extinction(&tx, w, tick, lineage)?;
        }
        self.alive = now;
        if tick.is_multiple_of(WINDOW / 4) {
            // Drop deaths older than the window unless a fact cites them.
            tx.execute(
                "DELETE FROM deaths WHERE tick < ?1 AND kept = 0",
                params![tick.saturating_sub(WINDOW)],
            )?;
        }
        tx.commit()
    }

    /// "Why did this creature die?" from the recent-window record; `None` if it is not there (alive, or
    /// older than the window: replay answers those in a later stage).
    pub fn why_death(&self, id: EntityId) -> Option<Answer> {
        let d = self
            .db
            .query_row(
                &format!("SELECT {DEATH_COLS} FROM deaths WHERE creature = ?1"),
                params![id_key(id)],
                death_row,
            )
            .ok()?;
        Some(Answer {
            question: format!("Why did it die at tick {}?", d.tick),
            links: death_links(&d),
        })
    }

    /// "Why did this lineage die out?": the cause links recorded when it happened.
    pub fn why_extinction(&self, lineage: u32) -> Option<Answer> {
        let (fact, tick): (i64, u64) = self
            .db
            .query_row(
                "SELECT id, tick FROM facts WHERE kind = 'extinction' AND lineage = ?1",
                params![lineage],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()?;
        let mut q = self
            .db
            .prepare("SELECT kind, text, cites FROM cause_links WHERE fact = ?1 ORDER BY pos")
            .ok()?;
        let links = q
            .query_map(params![fact], |r| {
                let cites: String = r.get(2)?;
                Ok(Link {
                    kind: CauseKind::parse(&r.get::<_, String>(0)?),
                    text: r.get(1)?,
                    cites: cites.split(',').filter_map(Cite::decode).collect(),
                })
            })
            .ok()?
            .filter_map(Result::ok)
            .collect();
        Some(Answer {
            question: format!("Why did lineage {lineage} die out at tick {tick}?"),
            links,
        })
    }

    /// Recorded extinctions, newest first: (tick, lineage).
    pub fn extinctions(&self) -> Vec<(u64, u32)> {
        let Ok(mut q) = self.db.prepare(
            "SELECT tick, lineage FROM facts WHERE kind = 'extinction' ORDER BY tick DESC",
        ) else {
            return Vec::new();
        };
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    /// A lineage's recorded samples: (tick, count, mean size, mean diet, land, water, armour).
    pub fn lineage_history(&self, lineage: u32) -> Vec<(u64, u32, f64, f64, f64, f64, f64)> {
        let Ok(mut q) = self.db.prepare(
            "SELECT tick, count, size, diet, land, water, defence FROM lineage_samples WHERE lineage = ?1 ORDER BY tick",
        ) else {
            return Vec::new();
        };
        q.query_map(params![lineage], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    /// Ground truth for tests: the stored cause word of a death, if still in the window.
    pub fn stored_cause(&self, id: EntityId) -> Option<String> {
        self.db
            .query_row(
                "SELECT cause FROM deaths WHERE creature = ?1",
                params![id_key(id)],
                |r| r.get(0),
            )
            .ok()
    }

    /// Rows per table, for storage measurements.
    pub fn sizes(&self) -> Vec<(String, i64)> {
        [
            "deaths",
            "facts",
            "cause_links",
            "lineage_samples",
            "actions",
        ]
        .iter()
        .map(|t| {
            let n = self
                .db
                .query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))
                .unwrap_or(-1);
            (t.to_string(), n)
        })
        .collect()
    }
}

fn counts(cs: &[Creature]) -> HashMap<u32, u32> {
    let mut m = HashMap::new();
    for c in cs {
        *m.entry(c.root).or_insert(0) += 1;
    }
    m
}

fn sample(tx: &rusqlite::Transaction, w: &World) -> rusqlite::Result<()> {
    #[derive(Default)]
    struct Acc {
        n: u32,
        cells: std::collections::HashSet<u32>,
        sums: [f64; 8],
    }
    let mut by: BTreeMap<u32, Acc> = BTreeMap::new();
    for c in w.creatures() {
        let a = by.entry(c.root).or_default();
        a.n += 1;
        a.cells.insert(w.grid().cell_at(c.pos).0);
        let v = [
            f(c.abilities.size),
            f(c.genome.diet),
            f(c.abilities.land_speed),
            f(c.abilities.water_speed),
            f(c.abilities.defence),
            c.genome.lifespan_ticks as f64,
            f(c.genome.repro_energy),
            f(c.genome.temp_opt),
        ];
        for (s, x) in a.sums.iter_mut().zip(v) {
            *s += x;
        }
    }
    let mut ins = tx.prepare_cached(
        "INSERT OR REPLACE INTO lineage_samples VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
    )?;
    for (r, a) in by {
        let m = |i: usize| a.sums[i] / a.n as f64;
        ins.execute(params![
            w.tick(),
            r,
            a.n,
            a.cells.len(),
            m(0),
            m(1),
            m(2),
            m(3),
            m(4),
            m(5),
            m(6),
            m(7)
        ])?;
    }
    Ok(())
}

fn pct(n: usize, of: usize) -> u32 {
    (100.0 * n as f64 / of.max(1) as f64).round() as u32
}

/// Builds and stores the cause links of one extinction from the deaths before it.
fn extinction(
    tx: &rusqlite::Transaction,
    w: &World,
    tick: u64,
    lineage: u32,
) -> rusqlite::Result<()> {
    let mut q = tx.prepare_cached(&format!(
        "SELECT {DEATH_COLS} FROM deaths WHERE lineage = ?1 AND tick >= ?2 ORDER BY tick DESC"
    ))?;
    let deaths: Vec<DeathRow> = q
        .query_map(
            params![lineage, tick.saturating_sub(EXTINCTION_LOOKBACK)],
            death_row,
        )?
        .filter_map(Result::ok)
        .collect();
    tx.execute(
        "INSERT INTO facts (tick, kind, lineage) VALUES (?1, 'extinction', ?2)",
        params![tick, lineage],
    )?;
    let fact = tx.last_insert_rowid();
    let mut links = extinction_links(&deaths, tick);
    if let Some(l) = competition(tx, w, tick, lineage)? {
        links.push(l);
    }
    // A lineage the player brought in: its arrival is a root cause, whenever it was.
    // ponytail: cites the first action of that tick; give actions a lineage column if ticks get busy.
    if let Ok((t, row)) = tx.query_row(
        "SELECT a.tick, (SELECT row FROM actions WHERE tick = a.tick ORDER BY row LIMIT 1) FROM arrivals a WHERE lineage = ?1",
        params![lineage],
        |r| Ok((r.get::<_, u64>(0)?, r.get::<_, i64>(1)?)),
    ) {
        links.push(Link::new(CauseKind::Player, format!("you brought this lineage in at tick {t}"), vec![Cite::Action(row)]));
    }
    // Player actions in the same stretch of time are always shown as possible root causes.
    let mut aq =
        tx.prepare_cached("SELECT row, tick FROM actions WHERE tick >= ?1 AND tick <= ?2")?;
    for a in aq.query_map(
        params![tick.saturating_sub(EXTINCTION_LOOKBACK), tick],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, u64>(1)?)),
    )? {
        let (row, t) = a?;
        links.push(Link::new(
            CauseKind::Player,
            format!("you changed the world at tick {t}"),
            vec![Cite::Action(row)],
        ));
    }
    let mut ins = tx.prepare_cached("INSERT INTO cause_links VALUES (?1, ?2, ?3, ?4, ?5)")?;
    let mut keep = tx.prepare_cached("UPDATE deaths SET kept = 1 WHERE row = ?1")?;
    for (pos, l) in links.iter().enumerate() {
        for c in &l.cites {
            if let Cite::Death(r) = c {
                keep.execute(params![r])?; // facts are permanent, so what they cite is too
            }
        }
        let cites: Vec<String> = l.cites.iter().map(Cite::encode).collect();
        ins.execute(params![fact, pos, l.kind.word(), l.text, cites.join(",")])?;
    }
    Ok(())
}

/// Selection: who holds the places this lineage lived in its last stretch, and how it differs.
/// Cites the deaths that mark those places and the rival's samples. [Provisional] thresholds.
fn competition(
    tx: &rusqlite::Transaction,
    w: &World,
    tick: u64,
    lineage: u32,
) -> rusqlite::Result<Option<Link>> {
    let from = tick.saturating_sub(EXTINCTION_LOOKBACK);
    let mut q =
        tx.prepare_cached("SELECT row, cell FROM deaths WHERE lineage = ?1 AND tick >= ?2")?;
    let rows: Vec<(i64, u32)> = q
        .query_map(params![lineage, from], |r| Ok((r.get(0)?, r.get(1)?)))?
        .filter_map(Result::ok)
        .collect();
    if rows.is_empty() {
        return Ok(None);
    }
    // Its places: the cells it died in, and their neighbours.
    let gw = w.grid().width() as i64;
    let gh = w.grid().height() as i64;
    let mut places = std::collections::HashSet::new();
    for &(_, c) in &rows {
        let (x, y) = (c as i64 % gw, c as i64 / gw);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if (0..gh).contains(&(y + dy)) {
                    places.insert(((y + dy) * gw + (x + dx).rem_euclid(gw)) as u32);
                }
            }
        }
    }
    let mut there: HashMap<u32, u32> = HashMap::new();
    for c in w.creatures() {
        if places.contains(&w.grid().cell_at(c.pos).0) {
            *there.entry(c.root).or_insert(0) += 1;
        }
    }
    let total: u32 = there.values().sum();
    let Some((&rival, &n)) = there
        .iter()
        .max_by_key(|(r, n)| (**n, std::cmp::Reverse(**r)))
    else {
        return Ok(None);
    };
    if total < 10 || n * 10 < total * 3 {
        return Ok(None); // nobody clearly took over
    }
    let s_now = tick / SAMPLE_EVERY * SAMPLE_EVERY;
    let s_then = from / SAMPLE_EVERY * SAMPLE_EVERY;
    let traits = |t: u64, l: u32| -> Option<(u32, [f64; 5])> {
        tx.query_row(
            "SELECT count, size, diet, land, water, defence FROM lineage_samples WHERE tick = ?1 AND lineage = ?2",
            params![t, l],
            |r| Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?])),
        )
        .ok()
    };
    let Some((c_now, rt)) = traits(s_now, rival) else {
        return Ok(None);
    };
    if c_now < 5 {
        return Ok(None); // too few to call a rival
    }
    let then = traits(s_then, rival); // none: not sampled at the start of the stretch
    let share = pct(n as usize, total as usize);
    let mut text = match &then {
        Some((c_then, _)) => format!(
            "lineage {rival} now holds {share}% of the creatures where it lived (it went from {c_then} to {c_now} in that time)"
        ),
        None => format!(
            "lineage {rival} now holds {share}% of the creatures where it lived ({c_now} members at tick {s_now})"
        ),
    };
    let mut cites: Vec<Cite> = rows.iter().take(4).map(|&(r, _)| Cite::Death(r)).collect();
    if then.is_some() {
        cites.push(Cite::Sample {
            tick: s_then,
            lineage: rival,
        });
    }
    cites.push(Cite::Sample {
        tick: s_now,
        lineage: rival,
    });
    // The clearest difference from this lineage's last sample.
    let last: Option<(u64, [f64; 5])> = tx
        .query_row(
            "SELECT tick, size, diet, land, water, defence FROM lineage_samples WHERE lineage = ?1 ORDER BY tick DESC LIMIT 1",
            params![lineage],
            |r| Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?])),
        )
        .ok();
    if let Some((t, mine)) = last {
        const NAMES: [&str; 5] = ["size", "diet", "walking speed", "swimming speed", "armour"];
        let mut best = (0.0, 0);
        for i in 0..5 {
            let d = (rt[i] - mine[i]).abs() / (rt[i].abs().max(mine[i].abs()).max(0.1));
            if d > best.0 {
                best = (d, i);
            }
        }
        if best.0 > 0.25 {
            let i = best.1;
            text += &format!(
                "; they differ most in {}: {:.2} for lineage {rival}, {:.2} for this one",
                NAMES[i], rt[i], mine[i]
            );
            cites.push(Cite::Sample { tick: t, lineage });
        }
    }
    Ok(Some(Link::new(CauseKind::Selection, text, cites)))
}

fn extinction_links(deaths: &[DeathRow], tick: u64) -> Vec<Link> {
    let mut links = Vec::new();
    let n = deaths.len();
    if n == 0 {
        return links; // all its deaths are older than the window: nothing recorded to cite
    }
    let cites = |ds: &[&DeathRow]| {
        ds.iter()
            .take(8)
            .map(|d| Cite::Death(d.row))
            .collect::<Vec<_>>()
    };
    let of = |c: &str| deaths.iter().filter(|d| d.cause == c).collect::<Vec<_>>();
    links.push(Link::new(
        CauseKind::Direct,
        format!("its last {n} deaths, in the {EXTINCTION_LOOKBACK} ticks up to {tick}:"),
        cites(&deaths.iter().take(1).collect::<Vec<_>>()),
    ));
    let eaten = of("eaten");
    if !eaten.is_empty() {
        let mut by: BTreeMap<u32, Vec<&DeathRow>> = BTreeMap::new();
        for d in &eaten {
            by.entry(d.killer_lineage).or_default().push(d);
        }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
        let (k, ks) = &by[0];
        let mean_p = eaten.iter().map(|d| d.attack_chance).sum::<f64>() / eaten.len() as f64;
        links.push(Link::new(
            CauseKind::Direct,
            format!(
                "{}% eaten ({}), most by lineage {k} ({}); attacks succeeded with {:.0}% chance on average",
                pct(eaten.len(), n),
                eaten.len(),
                ks.len(),
                100.0 * mean_p
            ),
            cites(ks),
        ));
    }
    let starved = of("starved");
    if !starved.is_empty() {
        let food = starved.iter().map(|d| d.food_here).sum::<f64>() / starved.len() as f64;
        let mean = starved.iter().map(|d| d.food_mean).sum::<f64>() / starved.len() as f64;
        let crowd = starved.iter().map(|d| d.crowd as f64).sum::<f64>() / starved.len() as f64;
        links.push(Link::new(
            CauseKind::Condition,
            format!(
                "{}% starved ({}): food they could eat where they died averaged {food:.2} (world average {mean:.2}), {crowd:.1} creatures per cell",
                pct(starved.len(), n),
                starved.len()
            ),
            cites(&starved),
        ));
    }
    let exposed = of("exposure");
    if !exposed.is_empty() {
        let off = exposed
            .iter()
            .map(|d| (d.temperature - d.temp_opt).abs() - d.temp_tol)
            .sum::<f64>()
            / exposed.len() as f64;
        links.push(Link::new(
            CauseKind::Condition,
            format!(
                "{}% died of exposure ({}): on average {off:.1}° outside the temperatures they tolerate",
                pct(exposed.len(), n),
                exposed.len()
            ),
            cites(&exposed),
        ));
    }
    let old = of("old_age");
    if !old.is_empty() {
        links.push(Link::new(
            CauseKind::Condition,
            format!(
                "{}% died of old age ({}), at their inherited lifespan",
                pct(old.len(), n),
                old.len()
            ),
            cites(&old),
        ));
    }
    if n <= 3 {
        links.push(Link::new(
            CauseKind::Chance,
            format!("only {n} were left at the end: with so few, single deaths decide whether a line survives"),
            cites(&deaths.iter().collect::<Vec<_>>()),
        ));
    }
    links
}

fn death_links(d: &DeathRow) -> Vec<Link> {
    let me = || vec![Cite::Death(d.row)];
    let place = d
        .habitat
        .and_then(|h| HAB_NAMES.get(h as usize))
        .copied()
        .unwrap_or("?");
    let starving = |links: &mut Vec<Link>| {
        links.push(Link::new(
            CauseKind::Condition,
            format!(
                "food it could eat left in its cell ({place}): {:.2}; world average {:.2}",
                d.food_here, d.food_mean
            ),
            me(),
        ));
        links.push(Link::new(
            CauseKind::Condition,
            format!("{} creatures shared its cell", d.crowd),
            me(),
        ));
        links.push(Link::new(
            CauseKind::Condition,
            format!("its body cost {:.3} energy per tick to keep", d.upkeep),
            me(),
        ));
    };
    let mut links = Vec::new();
    match d.cause.as_str() {
        "eaten" => {
            links.push(Link::new(
                CauseKind::Direct,
                format!(
                    "eaten at age {} by a hunter of lineage {} (size {:.1} against its {:.1})",
                    d.age, d.killer_lineage, d.killer_size, d.size
                ),
                me(),
            ));
            links.push(Link::new(
                CauseKind::Chance,
                format!(
                    "the attack had a {:.0}% chance of succeeding, and did",
                    100.0 * d.attack_chance
                ),
                me(),
            ));
            if d.defence > 0.0 {
                links.push(Link::new(
                    CauseKind::Condition,
                    format!(
                        "its armour ({:.2}) cut that chance by {:.0}%",
                        d.defence,
                        100.0 * d.defence
                    ),
                    me(),
                ));
            }
        }
        "starved" => {
            links.push(Link::new(
                CauseKind::Direct,
                format!("ran out of energy at age {}", d.age),
                me(),
            ));
            starving(&mut links);
        }
        "exposure" => {
            links.push(Link::new(
                CauseKind::Direct,
                format!("ran out of energy at age {} while too hot or cold", d.age),
                me(),
            ));
            links.push(Link::new(
                CauseKind::Condition,
                format!(
                    "temperature {:.1}°; it tolerates {:.1}° ± {:.1}°, so it paid extra energy to survive",
                    d.temperature, d.temp_opt, d.temp_tol
                ),
                me(),
            ));
            starving(&mut links);
        }
        _ => {
            links.push(Link::new(
                CauseKind::Condition,
                format!("reached its inherited lifespan of {} ticks", d.lifespan),
                me(),
            ));
        }
    }
    links
}
