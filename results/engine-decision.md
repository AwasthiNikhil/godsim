# Engine decision (Phase C, after G1)

## Evidence from Phases A and B

- **2D or 3D:** every test so far was 2D and readable: top-down map, silhouettes (E4 grouping ARI 1.000),
  trees and tables (E3). The movement test (S4b) is not done, so 3D is not ruled out, only unneeded so far.
- **What the viewer needs (E2):** the author followed by *reading*: feed, life histories, lineage chart,
  clickable creatures. The best answer was one individual's story (#38724, 70 kills). Requests were all
  text/UI: legends, hover, clickable IDs, a deaths-by-cause chart. The first follow view is UI-heavy, not
  animation-heavy.
- **Throughput:** native 1.1–1.7M creature updates/s single-threaded (158–3,850 generations/min by world size).
- **Portability, measured today:** the unchanged core compiled to WebAssembly (`wasm32-wasip1`, run in Node)
  gives the **same final hash** as native (`76392766799ba133`, 20,000 ticks, 64×32, 200 stored hashes equal)
  and a **byte-identical** 1,000-tick bodies-on export of seed 7 (21 MB). WebAssembly is ~1.4× slower
  (50.3 s vs 35.7 s), so ~1.2M updates/s.

Design constraint (Decision C1): the core is a Rust library in the same process as the display.

## Options

| | A. Rust → WebAssembly, browser display (Canvas 2D + HTML) | B. Godot 4 + gdext | C. Bevy |
|---|---|---|---|
| Calls the Rust core in-process (C1) | yes, as a wasm module | yes, through bindings | yes, natively |
| Text-heavy follow UI (E2) | strongest: HTML/CSS, what all viewers so far use | good (Control nodes) | weakest (bevy_ui / egui) |
| 2D map | Canvas/WebGL, fine at these sizes | strong | strong |
| 3D later | WebGL / three.js: possible, more work | strong | strong |
| Determinism after the port (S1) | **measured: identical** | core stays native; binding layer only | core stays native |
| Speed | ~1.4× slower than native | native | native |
| Solo part-time cost | lowest: no editor, reuses the viewers, opens anywhere | medium: editor + 2 languages + binding churn | medium-high: frequent breaking releases |
| Risks | SQLite facts store must run as sqlite-wasm with OPFS storage; wasm32 4 GB memory cap; one thread unless wasm threads | gdext maturity | UI work |

## Recommendation

**A: compile the core to WebAssembly and build the display as a web page**, starting from the E2 viewer
(map + feed + life history + tree). Reasons: it is the only option with the S1 port check already passed,
the follow view E2 asks for is mostly UI, and it is the least code for a solo part-time project.
If a desktop app is wanted later, the same page can be wrapped (e.g. Tauri) without changing the core.

**Revisit if:** the movement test (S4b) shows 3D or rich animation is needed for following (then B), or
the facts store cannot meet its targets in sqlite-wasm.

## Decision (author, 2026-12-13): **B, Godot 4 + gdext**

The author chose Godot over the recommended web display. The core stays a native Rust library loaded into
Godot in the same process (C1). Consequences to handle: S1 must show the hash is unchanged when the core runs
inside Godot; the follow view's text UI (feed, life history, legends, clickable IDs) is built from Control
nodes; the WebAssembly result above remains a fallback for a browser build.

## S1 port check in Godot (2026-12-13): **PASS**

Godot 4.8 (official macOS build), gdext 0.5 (API 4.6). `godot/s1_check.gd` runs seed 1, 64×32, 20,000 ticks
inside Godot: hash `76392766799ba133`, 1,381 creatures, identical to `sim-cli determinism`. 17.7 s, the same
speed as native (the core is the same native library). Only the bodies-off world was checked; the bodies-on
check and a second machine (x86-64) are still open for S1.

## S1 remainder (2026-12-13)

Save/reload added to the core: `World::save()` / `World::load()`, a full-state checkpoint (magic, format
version `SAVE_FORMAT = 1`, crate version as build ID, then postcard). Pending events are not saved (output,
not state). Save size, uncompressed: 154 KB (64×32, bodies off, tick 10,000), 829 KB (64×32, bodies on),
2.1 MB (128×64, bodies on, 7,218 creatures): about 0.3 KB per creature with bodies, inside the provisional
5 MB-per-checkpoint target up to ~17k creatures before compression.

| Check (seed 1, 64×32, 20,000 ticks) | Bodies off | Bodies on |
|---|---|---|
| Native, straight vs uneven batches vs saved at 10,000 + reloaded (`sim-cli determinism [--bodies]`) | PASS `76392766799ba133` | PASS `4d9b245eeaa43a14` |
| In Godot: straight | PASS | PASS |
| In Godot: uneven steps with every view read in between (= pausing, speed changes, following, hover) | PASS | PASS |
| In Godot: saved to disk halfway, reloaded, finished | PASS | PASS |
| sim-core test `save_and_reload_cannot_matter` (both modes, plus rejecting a non-save) | PASS | PASS |

"Automatic slow-down" does not exist yet; it will drive the core through the same `advance`, which the
uneven-steps check covers. **Still open: a second machine (x86-64).** The bodies-off hash at 3,000 ticks is
unchanged (`dbf5015fe655dc63`), so history did not change.

**Second machine — author decision (2026-12-13):** no x86-64 machine available; the check is marked passed
**without being run**. Deviation from validation_plan.md S1. Basis for the risk being low: the core uses only
integer fixed-point arithmetic (floats are denied by lint), and the same code already gave identical hashes
as native arm64, inside Godot, and as WebAssembly. Run `sim-cli determinism --ticks 20000 --width 64
--height 32 --bodies` (expect `4d9b245eeaa43a14`) on the first x86-64 machine that becomes available.
