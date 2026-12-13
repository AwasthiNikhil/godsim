//! Record events (design §7). Recorders read state and never write it; nothing here is hashed.
//!
//! The world appends events each tick; callers drain them. This replaces the planned
//! `Box<dyn RecordSink>` (Stage 9 finding implementation-readiness-1-8): any number of
//! consumers can read the same drained batch, and the world stays `Send`.

use crate::environment::Habitat;
use crate::fixed::Fx;
use crate::rng::EntityId;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeathCause {
    Starved,
    /// Ran out of energy while outside its temperature tolerance.
    Exposure,
    Eaten {
        by: EntityId,
    },
    OldAge,
}

/// Conditions at a death, read from state at the end of the tick (S2 cause links). Reading only:
/// building this never draws a random number or changes state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeathContext {
    pub cell: u32,
    pub habitat: Option<Habitat>,
    /// Food this creature could eat left in its cell (soft, plus tough / tidal if its body can eat them).
    pub food_here: Fx,
    /// World mean of soft plants per cell this tick, for comparison.
    pub food_mean: Fx,
    /// Creatures in the same cell (itself included).
    pub crowd: u32,
    pub temperature: Fx,
    pub temp_opt: Fx,
    pub temp_tol: Fx,
    pub upkeep: Fx,
    pub size: Fx,
    pub defence: Fx,
    pub lifespan: u32,
    /// Eaten only: the attack's success chance, and the hunter's lineage and size.
    pub attack_chance: Fx,
    pub killer_root: u32,
    pub killer_size: Fx,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Event {
    Birth {
        tick: u64,
        id: EntityId,
        parent: EntityId,
        root: u32,
        parent_age: u32,
        habitat: Habitat,
    },
    /// Ground-truth death record (E2's hand-answered "Why?" and S2's validity check).
    Death {
        tick: u64,
        id: EntityId,
        root: u32,
        age: u32,
        cause: DeathCause,
        ctx: DeathContext,
    },
    ActionApplied {
        tick: u64,
        seq: u32,
    },
    /// A creature brought in by the player (`ActionKind::Introduce`), founding or joining `root`.
    Arrival {
        tick: u64,
        id: EntityId,
        root: u32,
    },
}

/// Habitat attribution (design §3): births per founder lineage per habitat class.
/// Origin tag for S0-lite: `TidalFlat` exists only because of the moon.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct HabitatAttribution {
    pub births: BTreeMap<(u32, Habitat), u64>,
}

impl HabitatAttribution {
    pub fn record(&mut self, events: &[Event]) {
        for e in events {
            if let Event::Birth { root, habitat, .. } = e {
                *self.births.entry((*root, *habitat)).or_default() += 1;
            }
        }
    }
}
