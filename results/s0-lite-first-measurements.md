# S0-lite: first measurements (2026-11-09)

**Status:** partial. Determinism passes. Throughput is measured. The chase measurement is still to do, because it needs the E2 viewer.

**Machine:** Apple Silicon Mac (aarch64-macos), release build, one thread. Chip and RAM model are not yet recorded.

## Determinism

`sim-cli determinism --ticks 20000` on a 128×64 grid:

| Check | Result |
|---|---|
| Final hash | `3fd0028c90aa3af7` |
| Stored hashes | 200, all identical between a single-batch run and an irregular-batch run |
| Saturations | 0 |
| Population at the end | 3,934 |
| Generations elapsed | about 941 (generation time ≈ 21 ticks in this run) |
| Runtime | 39 s for 20,000 ticks, about 2.0M creature-updates/s |
| Verdict | **PASS** |

The second reference machine (x86-64) has not been run yet. That check is S1.

## Throughput

`sim-cli timing --ticks 500 --warmup 500 --repeats 1`. This is a single run, not the planned median of 5.

| Grid | Mean population | Updates/s | Generation time (ticks) | Generations/min |
|---|---|---|---|---|
| 64×32 | 534 | 1.70M | 49.7 | 3,850 |
| 128×64 | 2,364 | 1.54M | 47.9 | 815 |
| 192×96 | 4,761 | 1.35M | 41.4 | 409 |
| 256×128 | 10,283 | 1.11M | 41.2 | 158 |

**Against the provisional target** of at least 300 generations by minute 25:
*   Every size measured clears it at maximum speed. Even 256×128 manages about 158 generations a minute.
*   Watching a followed creature at 30 or more ticks per second is not yet measured.
*   The code is unoptimised and single-threaded (no struct-of-arrays layout, no parallel sense/decide).

## Not yet done

*   **Chase measurement** (Q1): needs the E2 viewer.
*   **Survival and diversity check:** at least 8 of 10 seeds surviving 2,000 generations with at least 5 trait clusters. This needs the `batch` subcommand.
*   **Contest-order bias test** (Q9).
*   **Hours spent:** not recorded for this session.

## Chase clips (tooling ready; viewer judging not done)

`sim-cli chase-clips --scales 1,2,4,8 --clips 4` (seed 1, 64×32, 1,000 reference ticks of warm-up).
`tick_scale = s` divides per-tick rates by s and multiplies lifespans and periods by s.
`tick_scale = 1` leaves history bit-identical (hash `25414f3850ed5e42` at 3,000 ticks, before and after).

| Scale | Encounter ticks (median of 4) | Measured ticks per lifetime (generation time) |
|---|---|---|
| 1 | 2 | 50 |
| 2 | 2 | 96 |
| 4 | 6 | 180 |
| 8 | 31 | 502 |

- "Encounter ticks" = consecutive ticks before the kill with the prey inside the predator's sense range.
- At the reference scale a hunt is 1–3 ticks, so it will almost certainly read as "appearing next to each other".
  That is a prediction; the measurement is the 3-viewer judgement on the shuffled clips.
- Cost: from the timing run, ~1.7M updates/s at 64×32. At scale 8 (~500 ticks per generation, ~530 creatures)
  that is ~380 generations per minute, still above the provisional 300-by-minute-25 target. Needs confirming
  at the world size the opening uses.

## Whole-world export, side observation

`sim-cli export` (seed 1, 96×48, 2,000 ticks): 68% of deaths (95,032 of 139,310) are predation (S0-lite constants untuned).
Predation this dominant is a tuning question for S0, not a tooling bug.

## Survival and diversity check — survival PASS, diversity FAIL

`sim-cli batch --seeds 10 --generations 2000 --configs base,tides-off` (64×32, ~63 s on 10 threads).
Full table: `runs/batch/summary.tsv` (not committed; re-run to regenerate).

| Config | Survived 2,000 generations | ≥ 5 trait clusters | Births on tidal flats |
|---|---|---|---|
| base (moon) | 10/10 | 0/10 | 29.8–41.6% |
| tides-off (no moon) | 10/10 | 0/10 | 0% |

- Every run ends as **one founder lineage** of near-maximum-size omnivores (size ≈ 4.97 of 5, diet ≈ 0.55):
  317 of a 318-creature sample fall in one cluster. 70–80% of all deaths are predation, mostly within that lineage.
- Likely cause, from the rules: size has no counterweight. A bigger body bites more plants (bite ∝ size),
  can eat everything its own size or smaller (prey size ≤ predator size), and costs little (upkeep 0.1·size,
  plus movement ∝ size·speed²). So "be the biggest omnivore" beats everything, and peers eat each other.
- Trait-cluster definition used (the design does not fix one) **[Provisional]**: single-linkage on
  `Genome::distance` ≤ 0.5 over a ≤400 sample, clusters ≥ 2% of the sample. The monoculture result does not
  depend on it: one lineage, one tight trait cloud.
- E3 side note: with the moon, about a third of births happen on tidal flats; without it, none. The habitat
  attribution works; whether that makes lineages *differ* can't be seen while every run is a monoculture.

## Survival and diversity, after the size rules (S0 tuning step 1)

Changes in `abilities.rs` **[Provisional]**: prey ≤ 0.7 × predator size (was 1.0); body upkeep 0.04·size²
(was 0.1·size); bite ∝ √size (was ∝ size). Same command and seeds as above (~20 min on 10 threads).

| Config | Survived | ≥ 5 clusters | Clusters per seed (1–10) | Mean |
|---|---|---|---|---|
| base (moon) | 10/10 | 0/10 | 3 1 1 3 2 1 3 2 1 3 | 2.0 |
| tides-off | 10/10 | 0/10 | 2 1 1 1 1 2 2 1 2 1 | 1.4 |

- Still fails the ≥ 5 clusters gate, but no longer a single strategy: runs now split into distinct niches,
  e.g. big slow semi-hunters (size ~3, diet ~0.3) alongside small fast grazers (size ~0.4, speed ~1.0–1.4).
- Predation fell from ~70% to ~25% of deaths; starvation is now the main cause.
- E3 hint: worlds with a moon average more clusters (2.0 vs 1.4). Too few seeds to call it; E3 proper decides.
- Populations doubled (~1,700–2,500 on 64×32) and generation time rose to ~72–80 ticks, so a 2,000-generation
  run takes ~10 min each.

## Refuges experiment (S0 tuning step 2) — no effect, reverted

Tried habitat refuges: deep water admits only bodies of size ≤ 1; highland admits only creatures whose
temperature tolerance covers the cell; deep-water fertility 0.2 → 0.5, highland 0.4 → 0.7.
Code kept as `results/refuge-experiment.patch` (apply with `git apply`).

| 5 seeds × 500 generations | Clusters per seed | Mean |
|---|---|---|
| before | 2 2 1 2 1 | 1.6 |
| with refuges | 1 1 1 2 3 | 1.6 |

Why it likely did nothing: the dominant group is small grazers (size ~0.8, diet ~0.1) that could already enter
deep water, and hunters are rare (~25% of deaths), so a refuge from hunters protects almost no one.

## Diagnostic: is variety missing, or hidden by the cluster rule?

`batch --seeds 5 --generations 500` with cluster counts at stricter links and the trait spread of the final population.

| Seed | link 0.50 | 0.35 | 0.25 | 0.15 | size spread | speed spread | temp_opt spread |
|---|---|---|---|---|---|---|---|
| 1 | 2 | 3 | 1 | 2 | 44% | 61% | 33% |
| 2 | 2 | 1 | 1 | 2 | 17% | 45% | 20% |
| 3 | 1 | 3 | 5 | 0 | 50% | 72% | 42% |
| 4 | 2 | 1 | 4 | 0 | 49% | 67% | 38% |
| 5 | 1 | 1 | 6 | 0 | 48% | 62% | 34% |

(Spread = 10th–90th percentile as a share of the trait's full range.)

1. **Variety exists but as one continuous cloud.** Size and speed span roughly half their ranges, but the
   cluster count jumps around with the threshold (0.25 → 6, 0.15 → 0 in seed 5). There are no stable, separate
   groups for any threshold to find. The count is measuring the rule, not the world.
2. **Two traits are pinned at their limits because they cost nothing:**
   - `temp_tol` sits at 18–25 (max 25). Wide tolerance is free, so everyone tolerates every climate and
     climate cannot split populations into regional types.
   - `repro_energy` sits at 2–5.5 (min 2): offspring as cheap as allowed.
   A trait with no cost always runs to its limit; these two remove the main source of regional niches.

## Temperature tolerance costs energy (S0 tuning step 3)

Upkeep gains `0.004 · temp_tol` (tolerance 25 adds 0.1 per tick) **[Provisional]**. Same 5 seeds × 500 generations.

| | Clusters at link 0.50 (seeds 1–5) | Mean | at 0.35 | Mean | temp_tol range | temp_opt spread |
|---|---|---|---|---|---|---|
| before | 2 2 1 2 1 | 1.6 | 3 1 3 1 1 | 1.8 | 18–25 (pinned at max) | 20–42% |
| after | 3 1 1 3 3 | 2.2 | 3 3 4 4 4 | 3.6 | 8–24 (spread out) | 43–63% |

- Tolerance is no longer pinned: creatures now range from climate specialists to generalists, and
  preferred temperature spreads much wider. Size spread also rose (17–50% → 57–67%).
- Still 0/5 reach 5 clusters at the provisional link 0.50; stricter links now give 4–9. The verdict
  depends on the cluster definition (open question for the author).
- `repro_energy` is still pinned near its minimum (2–6 of 2–40).

## Diversity gate with the peak-based "kinds" measure (author's choice, 2026-11-10)

`batch --seeds 10 --generations 2000 --configs base,tides-off`. Kinds = combinations of distinct peaks in
body size, diet and preferred temperature holding ≥ 2% of the population **[Provisional]**.

| Config | Survived | ≥ 5 kinds | Kinds per seed (1–10) | Mean |
|---|---|---|---|---|
| base (moon) | 10/10 | 0/10 | 3 2 2 2 2 2 3 2 3 2 | 2.3 |
| tides-off | 10/10 | 0/10 | 3 2 2 2 2 2 2 2 2 2 | 2.1 |

- **S0-lite diversity: FAIL** (needs 8/10 seeds at ≥ 5 kinds).
- The kinds are real and stable across seeds: small grazers (size ~0.8, ~75%), large grazers (size ~3) and,
  in some seeds, large hunters (size ~3.5, diet ~0.55). Size and diet split; **preferred temperature never
  shows more than one peak**, so climate is not yet creating regional types even with tolerance costed.
- Moon vs no moon: 2.3 vs 2.1 kinds. Too small a difference to read anything into.

## E4 step 2: body → abilities, and "body traits measurably change survival"

With `SimParams::bodies = On`, abilities come from the grown body (`Abilities::from_body`):
size from body area, land speed from limbs, water speed from fins (segments help both),
armour from shell share, sense range from sensors, largest prey from mouth size. All constants
are [Provisional]. With bodies `Off`, history is bit-identical to before (hash `dbf5015fe655dc63`
at 3,000 ticks on 64×32; a 300-tick export is byte-identical).

Deviation from the design: bodies are a run-time switch (`BodyMode::Off | Neutral | On`), not
the `body-graph` compile feature, so one binary can run the drift control below.

**Test** (`sim-cli body-selection --seeds 10 --generations 500`, 64×32): each seed runs twice
from the same founders and bodies. `On`: the body decides abilities. `Neutral`: bodies are
inherited and mutate but abilities come from the stand-in traits, so body change is drift.
Two-sided sign test per feature over the paired seeds (population means).

| feature | founders | neutral | selected | selected > neutral | p |
|---|---|---|---|---|---|
| parts | 3.80 | 2.08 | 7.71 | 10/10 | 0.002 |
| segments | 0.35 | 0.08 | 3.08 | 9/9 | 0.004 |
| limbs | 0.63 | 0.20 | 0.29 | 4/9 | 1.0 |
| fins | 0.50 | 0.29 | 0.28 | 3/6 | 1.0 |
| mouths | 0.41 | 0.26 | 2.07 | 10/10 | 0.002 |
| sensors | 0.46 | 0.28 | 0.86 | 7/10 | 0.34 |
| shells | 0.45 | 0.13 | 0.72 | 6/8 | 0.29 |
| size | 1.07 | 0.63 | 1.56 | 10/10 | 0.002 |
| land speed | 0.45 | 0.21 | 0.60 | 10/10 | 0.002 |
| water speed | 0.40 | 0.20 | 0.60 | 10/10 | 0.002 |
| defence | 0.11 | 0.04 | 0.12 | 5/8 | 0.73 |
| sense range | 1.77 | 1.52 | 1.71 | 6/10 | 0.75 |

**PASS** (6 of 12 features differ from drift). Under drift, bodies shrink toward a bare core
(mutation removes more than it adds). Under selection they keep about 8 parts, mostly segments
and mouths.

**Finding:** limbs and fins are *not* selected. Segments give the same speed on land and in water
(the "wriggle" term), so a segmented worm beats a specialist in both. That removes the land/water
split the per-terrain speeds were meant to create. Next tuning step: make segments much weaker
propulsion (or water-only), so limbs and fins have to earn their place.

**Silhouettes from evolved lineages** (`sim-cli silhouettes`, seed 1, 300 generations): one founder
lineage took over, so the 3 lineages are clades that split 133 generations in. The author's own
(non-blind, not evidence) grouping matched the key almost completely; the three clades look
visibly different (four-lobed, sensor-stalked long body, three-petalled).

### Segments swim but do not walk; diversity gate with bodies

With segments counting toward both speeds, a segmented worm beat every specialist. Segments now help
only in water. Re-run of `body-selection` (10 seeds × 500 generations): **PASS, 7 of 12 features**.
Limbs are now selected (1.35 vs 0.18 under drift, 10/10 seeds); sensors too (10/10). Segments 8/10
(p 0.11), fins still not selected (5/9). Most births are on land and tidal flats.

Before the change (segments in both media), bodies gate, with the moon: 10/10 survived, kinds
2 2 2 2 2 2 2 1 2 4, 0/10 reach 5. (The tides-off half was stopped; it used the old rule.)

After the change, `batch --configs bodies --seeds 10 --generations 2000`, with the moon:

| seed | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|
| kinds (gate measure: size, diet, temp_opt) | 3 | 2 | 2 | 2 | 2 | 2 | 3 | 2 | 2 | 2 |
| kinds incl. body axes (diagnostic: + water share, armour) | 3 | 4 | 2 | 4 | 2 | 5 | 4 | 6 | 2 | 5 |

Survival 10/10. **Gate: 0/10** (mean 2.2 kinds, unchanged from the stand-in traits). Counting body
axes too, 3/10 reach 5 kinds (mean 3.7). Armour shows 3 peaks in half the runs, and walker/swimmer
balance has 2 peaks in most, so bodies add real kinds that the gate's trait list cannot see.
Whether the gate should count body axes is the author's decision; the gate measure is unchanged.
Hunting persists with bodies (seed 1: a 37% kind at diet 0.35, size 2.6).

### Gate measure counts body axes (author decision, 2026-11-10)

With bodies on, the ≥ 5 kinds gate now counts kinds over size, diet, temp_opt, **water share**
(water speed / (land + water speed)) and **armour**. Without bodies it stays on the three traits.
Re-scored, the run above (segments swim-only, moon on) gives **3/10** reaching 5 kinds (mean 3.7).

### Experiment: richer deep water (fertility 0.2 → 0.8) — reverted

Aim: give swimmers a niche so fins pay off. 5 seeds × 1,000 generations looked promising
(mean kinds 3.6 → 4.4), but the full gate did not confirm it:

| config | kinds per seed (1–10) | mean | ≥ 5 kinds |
|---|---|---|---|
| bodies, deep 0.2 (kept) | 3 4 2 4 2 5 4 6 2 5 | 3.7 | 3/10 |
| bodies, deep 0.8 | 4 3 4 3 5 5 3 4 2 3 | 3.6 | 2/10 |
| bodies-tides-off, deep 0.8 | 2 7 3 5 2 7 4 5 4 2 | 4.1 | 4/10 |

Deep-water births rose 3–4×, but fins were still not selected (7/10 seeds, p 0.34). No gain on the
gate, so the change is reverted. (There is no tides-off control at 0.2 with bodies yet, so the
tides-off row is not a comparison.)

### Experiment: bigger world (128×64, 4× the area) — no gain

Bodies on, current rules, 5 seeds × 1,000 generations, founders scaled with area (1,024).

| world | kinds per seed (1–5) | mean | ≥ 5 kinds |
|---|---|---|---|
| 64×32 (control, same rules and length) | 5 5 2 4 2 | 3.6 | 2/5 |
| 128×64 | 3 2 4 4 3 | 3.2 | 0/5 |

All survived; 1–3 founder lineages remain. Space alone does not split kinds. Across the
experiments so far (size rules, refuges, tolerance cost, bodies, deep-water food, world size) the
count stays at 2–4. A likely reason: competitive exclusion. The world has one plant resource,
eaten the same way by everyone, plus prey; roughly as many kinds coexist as there are distinct
ways to make a living.

### Two plant types: soft and tough (kept)

Bodies on only (S0-lite hash unchanged). Soft plants are the old ones. Tough plants grow at half
the soft rate from light alone, on dry land only (highland 1.0, lowland 0.6), and need a big mouth:
none below 0.8 total mouth length, full bite at 1.8.

**First version, no trade-off:** 99–100% of every population evolved a big mouth and grazed tough
plants bare. Gate 3/10, mean 4.0 (control 3/10, mean 3.7). A free upgrade adds food, not kinds.

**With a trade-off** (a grinding mouth halves the soft-plant bite at full grip; total bite stays
full), 10 seeds × 2,000 generations, moon on:

| seed | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|
| tough-plant eaters % | 73 | 80 | 83 | 63 | 55 | 73 | 77 | 53 | 64 | 56 |
| kinds, gate measure | 2 | 4 | 2 | 7 | 2 | 3 | 6 | 7 | 2 | 3 |
| kinds + mouth grip axis (diagnostic) | 4 | 6 | 5 | 12 | 5 | 6 | 8 | 8 | 4 | 5 |

Survival 10/10. **Gate: 3/10** (mean 3.8). Populations now split into grinders and soft-food
grazers in every run (53–83% grinders), and mouth grip shows 2–5 peaks per run. With mouth grip
counted as a body axis, **8/10** reach 5 kinds, which would meet the threshold.

Caveat: grip is built from mouth lengths, and mouth count is discrete (0, 1, 2 …), so some grip
peaks may be "1 mouth vs 2 mouths" rather than distinct ways of life; 12 kinds in seed 4 looks
like over-splitting. Whether the gate counts grip is the author's decision.

`body-selection` with the trade-off: PASS, 7 of 12 features (mouths 10/10, limbs 10/10,
segments 9/10, size 9/10, both speeds 10/10).

## Stricter mouth axis: grinder yes/no (2026-11-11)

The grip diagnostic counted mouth size in steps, so "1 mouth vs 2 mouths" could add kinds. Replaced it
with a binary axis: grinder (mouth can eat tough plants) or not. Gate measure unchanged. 10 seeds ×
2,000 generations, with and without the moon (`runs/batch-grinder/`).

| Seed | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | mean | ≥ 5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Moon, gate | 2 | 4 | 2 | 7 | 2 | 3 | 6 | 7 | 2 | 3 | 3.8 | 3/10 |
| Moon, + grinder yes/no | 3 | 5 | 3 | 10 | 3 | 6 | 7 | 8 | 3 | 4 | 5.2 | 5/10 |
| No moon, gate | 3 | 4 | 5 | 5 | 2 | 3 | 3 | 4 | 2 | 3 | 3.4 | 2/10 |
| No moon, + grinder yes/no | 4 | 5 | 7 | 6 | 3 | 5 | 4 | 5 | 3 | 5 | 4.7 | 6/10 |

- All 20 worlds survived; every world splits into both groups (grinders 53–92%).
- The graded grip count (8/10) was partly the step artefact: the strict version gives 5/10.
- The moon does not raise diversity with bodies on (no moon 6/10 vs moon 5/10 on this measure).
- Seed 4 still reaches 10 kinds with a binary axis, so its high count comes from the other axes.

## Why the moon adds no diversity, and upkeep for both speeds (2026-11-11)

Correction: tides never raised diversity, even before bodies (2.3 vs 2.1 kinds, section above). With
bodies, nearly every creature had land speed ≈ water speed (water share one peak at ~0.5 in most
seeds): upkeep charged only the faster speed, so being good at both was free and tidal flats were just
a rich strip anyone could use. Change: movement upkeep uses land + water speed (`from_body` only;
bodies-off hash unchanged, `dbf5015fe655dc63`). 10 seeds × 2,000 generations (`runs/batch-sumspeed/`).

| Seed | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | mean | ≥ 5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Moon, gate | 5 | 3 | 8 | 4 | 4 | 6 | 6 | 5 | 2 | 6 | 4.9 | 6/10 |
| Moon, + grinder yes/no | 6 | 4 | 7 | 4 | 7 | 8 | 7 | 6 | 3 | 7 | 5.9 | 7/10 |
| No moon, gate | 2 | 4 | 4 | 7 | 7 | 4 | 3 | 7 | 3 | 7 | 4.8 | 4/10 |
| No moon, + grinder yes/no | 3 | 5 | 4 | 8 | 8 | 4 | 4 | 9 | 4 | 10 | 5.9 | 5/10 |

- Gate with moon: 3/10 → 6/10 (mean 3.8 → 4.9). All 20 worlds survived.
- Walker/swimmer now splits: water-share peaks per seed average 2.7 with moon, 2.2 without (old rule
  1.8 vs 1.9). Moon − no moon per seed: 5 higher, 1 lower, 4 equal (sign test p ≈ 0.22, not significant).
- Total kinds, moon vs no moon: mean 4.9 vs 4.8, per seed 4 higher / 6 lower. **The moon still does not
  measurably add kinds.**
- First time preferred temperature shows 2 peaks (moon 3/10 seeds, no moon 2/10).
- body-selection still PASS but 4/12 (was 7/12): parts, limbs, mouths, size. Speeds and segments are no
  longer selected above drift, as expected once speed costs more.

## Tidal flats that flood and drain (2026-11-11, reverted)

Tried: tidal flats count as water when the tide is above their height and land otherwise, instead of
the mean of the two speeds. 10 seeds × 2,000 generations with the moon (`runs/batch-flood/`; the no-moon
half is unchanged by construction and matched the previous run exactly).

| Seed | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | mean | ≥ 5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Moon, gate (flooding) | 5 | 6 | 6 | 3 | 5 | 5 | 6 | 2 | 3 | 2 | 4.3 | 6/10 |
| Moon, gate (mean speed, kept) | 5 | 3 | 8 | 4 | 4 | 6 | 6 | 5 | 2 | 6 | 4.9 | 6/10 |
| No moon, gate | 2 | 4 | 4 | 7 | 7 | 4 | 3 | 7 | 3 | 7 | 4.8 | 4/10 |

- Water-share peaks per seed: 2.0 with flooding vs 2.2 without the moon. Moon − no moon on the gate:
  5 higher, 4 lower, 1 equal. **No moon effect.**
- Why, in hindsight: the tide turns every 10 ticks and a generation is ~90 ticks, so a creature lives
  through many tides and its time-averaged speed on a flat is the mean again. Flooding cannot create a
  niche at this tide period. Reverted: same behaviour as the mean, lower mean kinds.
- Conclusion so far: in S0-lite the moon changes where life is born (a third of births on tidal flats)
  but not how many kinds there are. A moon effect on diversity would need a mechanism other than
  movement, e.g. food that exists only on flats, or a tide period near a generation.

## Tidal food: a moon-only niche for walk-and-swim bodies (2026-11-11)

Tidal food grows only on tidal flats (soft-plant rate from light), so it exists only with a moon. Eating
it needs a body that both walks and swims: none below 0.25 for the slower of land and water speed, full
bite from 0.5. Upkeep already charges for both speeds, so being amphibious pays only where this food is.
Bodies-off hash unchanged. 10 seeds × 2,000 generations (`runs/batch-tidalfood/`; the no-moon half has no
tidal food and matches the previous run exactly).

| Seed | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | mean | ≥ 5 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Moon, gate | 4 | 10 | 5 | 6 | 5 | 9 | 4 | 4 | 5 | 7 | 5.9 | 7/10 |
| Moon, + grinder yes/no | 7 | 9 | 5 | 9 | 7 | 12 | 6 | 5 | 7 | 7 | 7.4 | 10/10 |
| No moon, gate | 2 | 4 | 4 | 7 | 7 | 4 | 3 | 7 | 3 | 7 | 4.8 | 4/10 |
| No moon, + grinder yes/no | 3 | 5 | 4 | 8 | 8 | 4 | 4 | 9 | 4 | 10 | 5.9 | 5/10 |

- First run where the moon adds kinds: +1.1 mean on the gate (6 seeds higher, 3 lower, 1 equal; sign test
  p ≈ 0.51 at 10 seeds, so not yet significant). Water-share peaks 2.6 vs 2.2.
- Births on tidal flats rose from 33% to 46%. 25–46% of creatures can eat tidal food with the moon (in
  no-moon worlds 7–53% happen to have the speeds, unused).
- Gate with moon: 7/10 (needs 8). With grinder yes/no counted: 10/10.

### Tidal food at 30 seeds (seeds 11–30 added: `runs/batch-tidalfood-11-30/`, `batch --first-seed 11 --seeds 20`)

| Measure (30 seeds) | Moon mean | Moon ≥ 5 | No moon mean | No moon ≥ 5 | Moon higher / lower | Sign test p |
|---|---|---|---|---|---|---|
| Gate kinds | 5.77 | 20/30 (67%) | 5.10 | 15/30 (50%) | 15 / 8 | 0.21 |
| + grinder yes/no | 7.20 | 30/30 | 6.10 | 21/30 | 18 / 7 | 0.043 |
| Water-share peaks | 2.53 | – | 2.13 | – | 13 / 5 | 0.096 |

- All 60 worlds survived.
- Gate with moon: 67% of seeds reach 5 kinds; the threshold is 80% (8/10). **Still FAIL on the gate measure.**
  With grinder yes/no counted: 100%.
- The moon effect points the same way on all three measures, but only one reaches p ≤ 0.05, and three
  measures were looked at, so that p is not strong evidence alone. Honest reading: the moon probably adds
  about one kind; 30 seeds do not prove it.
- seeds 1–10 gave gate 7/10 with moon; seeds 11–30 gave 13/20. The 10-seed gate is noisy at ±1 seed.
- body-selection with tidal food: PASS 8/12 (parts, segments, limbs, mouths, shells, size, land speed,
  defence); fins and water speed still not above drift. `runs/body-selection-tidalfood.txt`.

## Gate measure fixed: grinder counts (author decision, 2026-11-11); rules frozen

With bodies on, the gate counts kinds over size, diet, preferred temperature, water share, defence and
grinder yes/no (`BODY_KIND_TRAITS`). The separate grinder diagnostic is gone. Rules and measure are frozen
at this commit for the confirmatory run on fresh seeds 31–60 (seeds 1–30 were used for tuning).

### Confirmatory run on fresh seeds 31–60 (rules frozen at tag `s0-bodies-frozen`)

`batch --configs bodies,bodies-tides-off --first-seed 31 --seeds 30 --generations 2000` (`runs/confirm-31-60/`).

| Config | Survived | ≥ 5 kinds | Mean kinds | Kinds per seed (31–60) |
|---|---|---|---|---|
| bodies (moon) | 30/30 | **27/30 (90%)** | 6.43 | 5 4 7 8 4 6 8 11 5 4 5 7 8 6 6 5 12 6 7 5 6 5 6 7 5 6 8 8 5 8 |
| bodies, no moon | 30/30 | 22/30 (73%) | 5.97 | 9 4 5 8 8 4 3 4 6 7 8 5 4 8 6 4 5 5 9 6 8 6 6 6 7 4 3 6 8 7 |

- **S0-lite with bodies: survival PASS (30/30), diversity PASS (90% of seeds ≥ 5 kinds; threshold 80%).**
  Fewest kinds in any moon world: 4.
- By blocks of 10 seeds: 7, 10, 10. A single 10-seed run can still land at 7/10; the 30-seed rate is the
  better estimate.
- Moon vs no moon on fresh seeds: moon higher in 14, lower in 12 (p ≈ 0.85). **The moon's effect on kinds
  did not replicate.** It does still change where life is born (45% of births on tidal flats vs 0%).
  E3's diversity claim stays open; the rules were not tuned further to chase it.

## E4 silhouettes regenerated under the frozen rules (2026-11-15)

`sim-cli silhouettes` (seed 1, 64×32): 30 creatures, 10 from each of 3 lineages, shuffled. Output in
`runs/silhouettes/` (`sheet.html` for raters, `answer-key.txt` for the author only).

- At 300 generations the lineages split only 62 generations in, and two of the three looked alike (two
  lobes plus a small part, differing mostly in angle). Default raised to 1,000 generations: the split is
  145 generations in and the three lineages show three different body plans (author's non-blind check:
  one upright form on a wide base, one clover of three lobes, one more varied horizontal form).
- This is not E4 evidence. E4 needs 5 stranger raters grouping the sheet blind.
- The sheet is now a rating page: pick a group colour, click creatures into groups (2–6), answer "which
  would you follow, and why?", then Finish shows the adjusted Rand index against the true lineages
  (pass per rater ≥ 0.5). The key is embedded hex-encoded and only shown after finishing.
- **Deviation (author decision, 2026-11-15):** no stranger raters are available, so the author rates the
  set. That result is tagged *formative*, not *gate*: validation_plan.md requires stranger judges for E4,
  and the author has already read a description of the three body plans above.

### E4 grouping, author self-rating (2026-11-15) — *formative*

| Rater | Groups used | Adjusted Rand index | Meets 0.5 bar |
|---|---|---|---|
| Author | 3 | 1.000 (all 30 placed in their true lineage) | yes |

- "Which would you follow, and why?": **01**: "Looks like some bipedal creature, resembling penguin. i wonder
  how they would evolve." The reason is body-based (a walking upright form) and forward-looking (curiosity
  about its future), the kind of answer E4 hopes for.
- Limits: one rater, the author, told beforehand there were 3 groups of 10. The author reports not
  having taken in the earlier description of the body plans.
- **Author decision (2026-11-15):** no other raters are available, so this rating stands in for the E4
  grouping result and E4 is treated as passed. Deviation from validation_plan.md (5 stranger raters,
  ≥ 4 at ARI ≥ 0.5; the author does not judge experience criteria). Revisit if strangers become available.

### E3 fork pairs, author self-rating (2026-12-13) — *author-rated, deviation*

`sim-cli fork-pairs` (seeds 61–70, 64×32, bodies on, 1,000 generations, rules frozen at d97dff4). Each pair
is the same seed with and without the moon, shown blind as L and R; the key was revealed only after Finish.

| Result | Value | Bar |
|---|---|---|
| Moon world found | 7 of 10 (2 "can't tell", 1 wrong) | ≥ 7 of 10: **met, exactly** |
| Wants to know why | 10 of 10 | ≥ half: **met** |

- The cue the author used most was **walk+swim share** (higher in the moon world in pairs 2, 3, 4, 5, 9, 10;
  equal in 8; reversed in 6 and 7). That matches the mechanism: tidal food is eaten only by creatures that
  both walk and swim. So a single change gives a broad difference that mostly repeats across seeds
  (learnable), while armour, predators and founder lines vary pair to pair (details still differ).
- Pair 7 fooled the cue (no-moon world was ~95% walk+swim); pairs 6 and 8 gave mixed signals.
- Limits: one judge, the author, who knew what the moon does (tidal food for walk+swim creatures) and
  read the kinds tables for it. A stranger without that knowledge would have to discover the cue. 7 of 10
  on its own is weak against guessing (p ≈ 0.17 if every pair were a coin flip).
- **Author decision:** no other judges are available, so this stands in for E3 and E3 is treated as
  passed. Deviation from validation_plan.md (stranger judges; the author does not judge experience
  criteria). It also does not settle the open diversity question: the moon changes *what* lives
  (walk+swim share), not reliably *how many* kinds.

### E2 solo session, seed 7 (2026-12-13) — *author-rated, deviation*

Full answers and findings: `results/e2-solo-seed7.md`. The author watched a 3,000-tick bodies-on world and
asked 30 questions; all could be answered at least partly from the log or rules. Most-asked gap: lineage
traits over time. Design gap: tides are invisible (flats never flood). The author rated several answers interesting
(best: one hunter's 70-kill story) and followed by reading text, never by playing the replay. Deviation: one author tester instead of 3–5.

- **E3 note after E2 (2026-12-13):** the author's E3 reasoning assumed tides flood the shores. They don't: the
  flats are a fixed band and the moon only adds tidal food there. The guess still pointed the right way because
  that food is eaten only by walk+swim creatures, so the cue (walk+swim share) was right for a wrong reason.
  The visible effect of the moon is indirect; a player cannot see the cause. Candidate for the design: make the
  tide visible (water edge or a flats overlay) before forks are shown to players.

### G1 experience gate (2026-12-13) — *author decision, deviation*

Recorded as **passed** on the author's own unprompted "what happens next" across the Phase B material: E4
("i wonder how they would evolve"), E3 (wanted to know why in 10 of 10 pairs), E2 (30 questions, many about
what happened next to a creature or lineage). Deviation from validation_plan.md: no 3 non-friend testers and
no separate 30-minute session; the author is not a neutral judge of their own game. Revisit with strangers
when any become available, before Playable 1 is shown to anyone.
