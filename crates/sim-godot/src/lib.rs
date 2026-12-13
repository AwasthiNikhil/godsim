//! Godot bridge for the S0-lite core (Decision C1: same process). Read-only view of the world plus `advance`.
use godot::prelude::*;
use sim_core::{BodyMode, InitialWorldConfig, SimParams, World};

struct GodsimExtension;

#[gdextension]
unsafe impl ExtensionLibrary for GodsimExtension {}

#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
pub struct Sim {
    world: World,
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
        Gd::from_object(Sim { world: World::new(seed as u64, cfg, params) })
    }

    #[func]
    fn advance(&mut self, ticks: i64) {
        self.world.advance(ticks as u64);
    }

    #[func]
    fn tick(&self) -> i64 {
        self.world.tick() as i64
    }

    /// First 8 bytes of the state hash as hex, the same string `sim-cli determinism` prints.
    #[func]
    fn hash_hex(&self) -> GString {
        let s: String = self.world.state_hash()[..8].iter().map(|b| format!("{b:02x}")).collect();
        GString::from(s.as_str())
    }

    #[func]
    fn creature_count(&self) -> i64 {
        self.world.creatures().len() as i64
    }
}
