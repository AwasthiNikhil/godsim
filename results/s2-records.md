# S2-core: records and "Why?" — slice 1 (2026-12-13)

## Built
- **Core** (`sim-core`): every death event carries its conditions (`DeathContext`): cell and habitat, food it
  could eat left there and the world mean, crowding, temperature vs its preference, upkeep, size, armour,
  lifespan; for kills, the attack's success chance and the hunter's lineage and size. Read-only: integer maths
  outside `Sat`, no random draws. Hashes unchanged (`dbf5015fe655dc63`, `4d9b245eeaa43a14`).
- **`sim-records`** (SQLite): recent-window `deaths` (1,000 ticks [Provisional]), permanent `facts` +
  `cause_links` (lineage extinctions), `lineage_samples` every 50 ticks (count, cells, mean size, diet, walk,
  swim, armour, lifespan, child energy, temperature preference), `actions`. Deaths a fact cites are kept.
- **Why?** for a death and for an extinction, built only from those rows. A link cannot be made without a
  citation; wording is templates filled with recorded values. Cause kinds: direct, condition, chance,
  player (selection not yet produced, see open items).
- **Godot**: a dead creature's story ends with its Why?; the Lineages tab lists lineages that died out, each
  with its Why?.

## Validity (must pass) — PASS
`cargo test -p sim-records` (`why_validity.rs`), bodies off and on, 800 ticks:
- every death in the window is answered, and the answer's direct cause matches the ground-truth event;
- kills always include the chance link; old age is reported as inherited lifespan, never as something else;
- every link of every answer and extinction cites at least one record;
- recording and asking questions leave the state hash unchanged.

## Usefulness (diagnostic), `sim-cli records` (seed 7, 96×48, bodies on, 3,000 ticks, 43 generations)
- 571 extinctions recorded (of 576 founder lineages).
- Chain reaches a condition or player action within 4 links: **71%**. Mentions chance: 81% (mostly "only a
  few were left"). Mean links per answer: 3.1.
- Recording cost: 11.7 s vs 10.3 s (1.1×).

## Storage (provisional target: facts ≤ 5 MB per 1,000 generations)
- Facts + cause links + samples: small (571 facts, 1,798 links, 1,702 samples).
- **The recent-window death record dominates: 39 MB file** (152k death rows kept, ~250 B each, plus SQLite
  not reclaiming deleted pages). Not a facts-target breach, but too big to keep in saves as is. Options, in
  order: store values as integers, drop the 16-byte ID blob for a short name, `VACUUM`/incremental vacuum,
  shorter window. Measure again after.

## Open (next slices)
- **Selection links**: "lost ground to lineage X in the same places" (needs place overlap from samples) and
  trait comparisons against the lineages that grew — the E2 favourite questions.
- Place records: temperature and food per region over time (E2 questions 4, 7, 20).
- "Why not?" from failed requirement checks; replay for deaths older than the window (Reconstructed).
- Records saved with the world (the Godot view keeps them in memory and restarts them on Load).
- Interest rating (measure 3) needs raters; author-rated stand-in as before if none.
