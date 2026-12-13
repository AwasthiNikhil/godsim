//! The input log (design §1): every player action, stamped with the tick it applies at.

use crate::fixed::Fx;
use crate::genome::Genome;
use crate::spatial::Pos;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Actor {
    Player,
}

/// S0-lite action kinds. Payloads are already fixed-point (design §2, Inputs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ActionKind {
    /// Add to every cell's temperature.
    TemperatureOffset(Fx),
    /// Set sea level, in terrain-height units.
    WaterLevel(Fx),
    /// Bring in a group of creatures (a designed species, or members carried from another world).
    /// The genomes and places are in the log's batch `batch`; they found lineage `root`.
    Introduce { batch: u32, root: u32 },
}

/// One creature to bring in: its genome and where it appears.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Arrival {
    pub genome: Genome,
    pub pos: Pos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Action {
    pub actor: Actor,
    pub kind: ActionKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    /// Applied at the start of this tick; effects first appear in state `tick + 1`.
    pub tick: u64,
    pub seq: u32,
    pub action: Action,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InputLog {
    entries: Vec<Entry>,
    next_seq: u32,
    /// Payloads of `Introduce` actions, indexed by batch.
    batches: Vec<Vec<Arrival>>,
}

impl InputLog {
    pub fn push(&mut self, tick: u64, action: Action) {
        self.entries.push(Entry {
            tick,
            seq: self.next_seq,
            action,
        });
        self.next_seq += 1;
    }

    /// Entries stamped exactly `tick`, in submission order.
    pub fn at(&self, tick: u64) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| e.tick == tick)
    }

    pub fn add_batch(&mut self, b: Vec<Arrival>) -> u32 {
        self.batches.push(b);
        (self.batches.len() - 1) as u32
    }

    pub fn batch(&self, i: u32) -> &[Arrival] {
        &self.batches[i as usize]
    }

    pub fn batch_count(&self) -> u32 {
        self.batches.len() as u32
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}
