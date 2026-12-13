# godsim

Universe god simulator, first build. Right now the repo holds **S0-lite**: a headless, deterministic
world with creatures that evolve. There is no game window yet. You run things from the terminal and
watch replays in a throwaway browser viewer.

## Walkthrough

### 1. One-time setup

Rust is installed through rustup. If a new terminal says `cargo: command not found`, run:

    source "$HOME/.cargo/env"

(or add that line to `~/.zshrc`). The repo pins its Rust version in `rust-toolchain.toml`; rustup
fetches it on first use.

### 2. Build and check everything

From the repo folder:

    cargo build --release          # builds target/release/sim-cli
    cargo test --release --all-features   # arithmetic, RNG, grid, determinism, body growth
    cargo clippy --all-targets -- -D warnings

Always use `--release`: the debug build is many times slower.
After changing code, run `cargo build --release` again before using `./target/release/sim-cli`,
or use `cargo run --release -p sim-cli -- <command>`, which rebuilds first.

### 3. Run the simulation

Every command is `./target/release/sim-cli <command> [flags]`. Flags are listed at the top of
`crates/sim-cli/src/main.rs`.

| Command | What it does | Time | Output |
|---|---|---|---|
| `determinism --ticks 20000 [--bodies]` | Runs one world three ways (straight, uneven batches, saved and reloaded halfway); hashes must match | ~40 s | PASS/FAIL in the terminal |
| `timing` | Throughput at four world sizes | ~1 min | table in the terminal |
| `records [--ticks 3000]` | S2: runs seed 7 with the records on; prints storage, recording cost, usefulness and sample "Why?" answers | ~15 s | `runs/records/records.sqlite` |
| `export` | Records a world for the viewer | ~5 s | `runs/export/world.jsonl` |
| `chase-clips` | Records kills at tick scales 1, 2, 4, 8, shuffled | ~10 s | `runs/chase-clips/` |
| `silhouettes` | Evolves a world with bodies on (1,000 generations), takes 30 creatures from 3 lineages, shuffled, for the E4 grouping test | ~1 min | `runs/silhouettes/sheet.html` (open in a browser: group, then it scores itself) and `answer-key.txt` |
| `fork-pairs` | E3: 10 seeds (61–70) run with and without the moon for 1,000 generations, shown as anonymous worlds L and R; you guess the moon world, the page scores you | ~8 min | `runs/fork-pairs/pairs.html` (open in a browser) and `answer-key.txt` |
| `batch --seeds 10 --generations 2000 --configs base,tides-off` | Survival and diversity check, tides on/off | minutes | `runs/batch/summary.tsv` plus one report per run |
| `batch --configs bodies,bodies-tides-off` | The same check with E4 bodies deciding abilities | minutes | as above |
| `body-selection --seeds 10 --generations 500` | E4: do body features evolve differently from neutral drift? (sign test per feature) | a few minutes | table and PASS/FAIL in the terminal |

Add `--seed N` to most commands to get a different world. Add `--bodies` to `export` to watch a world with E4 bodies. The same seed always gives the same world.
`runs/` is not committed; delete it whenever you like.

### Godot (display layer, Phase C)

Godot 4.8 in `/Applications`. Build the bridge, import once, then run the S1 port check (prints PASS):

    cargo build --release -p sim-godot
    /Applications/Godot.app/Contents/MacOS/Godot --headless --path godot --import
    /Applications/Godot.app/Contents/MacOS/Godot --headless --path godot --script s1_check.gd

The game opens on the **universe**: a 3D star system starting with Terra (seed 7, 96×48, bodies on; the
same world as the E2 export). **+ New planet** makes another world (orbit distance sets sunlight and warmth;
size, sea level, tilt, moon); every planet runs its own simulation on one shared clock. Select a planet for
god controls (heat/cool, raise/lower sea: recorded in history) and **Open surface** for the follow view below.
**Create a species…** designs one (walker, swimmer or amphibian; shell; diet; size; liked temperature) and
releases it; in a surface view, **Carry 30 of its lineage to** copies a lineage to another world, barren moons
included. Moons are worlds: select one and seed life on it. **Save / Load** in the universe keep every world
with its records and creature stories (`user://universe.save`). **Fork timeline** copies a world exactly into a parallel
timeline on the same clock; the panel says "identical so far" until you act differently on one, then compares them.
Run: open `godot/` in Godot and press Run, or `/Applications/Godot.app/Contents/MacOS/Godot --path godot`.
In the surface view: Space plays/pauses; click a
creature or any `#number` for its story; Follow tracks it down its family line; Lineages and Deaths tabs;
Save/Load keep one world in Godot's user folder.

### 4. Watch a world

    ./target/release/sim-cli export --ticks 1000

Open `tools/e2-viewer/index.html` in a browser (double-click it), click **Choose file**, and pick
`runs/export/world.jsonl`. Press **Play**, drag the slider, and click a creature to see its life.
Colours are founder lineages; a red ring is a hunter. More in `tools/e2-viewer/README.md`.

### 5. Change something and see the effect

Most tuning lives in two places:

- `crates/sim-core/src/config.rs`: world size, moon, sea level, founders (`InitialWorldConfig`)
  and constants like plant cap, tide range and mutation step (`SimParams`).
- `crates/sim-core/src/abilities.rs`: how traits, or the grown body (`from_body`), become abilities (speed on land and in water, bite, armour, upkeep, what can eat what).
- `crates/sim-core/src/body.rs`: the body grammar (module types, attachment rules, growth, mutation).

A typical loop:

    # edit a constant
    cargo test --release                       # still deterministic?
    cargo run --release -p sim-cli -- batch --seeds 3 --generations 300
    cargo run --release -p sim-cli -- export --ticks 1000   # then look at it in the viewer

Changing a rule or constant changes history, so old hashes no longer match. That is expected. What must
never happen is two runs of the *same* code and seed giving different hashes.

### 6. Save your work

    git status
    git add -A
    git commit -m "Describe the change"

There is no remote yet.

## Where things are

- `crates/sim-core`: the simulation. Deterministic, engine-independent, no floating point
  (enforced by `clippy::float_arithmetic = deny`). Start reading at `src/world.rs` (`step` is one tick).
- `crates/sim-cli`: the terminal commands above.
- `tools/e2-viewer`: the throwaway replay viewer.
- `results/`: written-up measurements. Start with `results/s0-lite-first-measurements.md`.
- Planning: `concepts_brief.md` (concept), `validation_plan.md` (tests and thresholds),
  `docs/designs/universe_god_simulator_first_build.md` (design, status: In Review).
