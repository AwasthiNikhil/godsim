# E2 solo session, seed 7 (2026-12-13) — *author-rated, deviation*

Log: `sim-cli export --bodies --ticks 3000 --every 10 --seed 7` (96×48, 576 founders). The author watched in
`tools/e2-viewer` and typed 30 questions. Answers below are looked up afterwards from the log (`L`), from the
rules in the code (`R`), or marked as not answerable from the log (`N`). Requests for the viewer are `V`.
Population figures are frame counts; "hunter" means diet ≥ 0.3 (the red ring).

## Answers

| # | Tick, creature | Question (short) | Kind | Answer |
|---|---|---|---|---|
| 1 | t100 | Eaten at age 1 on tick 0? | L R | Founders get random diets: 280 of 576 start as hunters (diet ≥ 0.3), so hunting starts on tick 0. The four killers belonged to lineages 441, 337, 34 and 552. |
| 2 | t100 | What do the colours mean? | R V | Your map guess is right: tan = tidal flat, light blue = shallow, dark blue = deep, green = lowland, grey = highland. Dot colour = founder lineage (fixed per lineage), dot size = body size. No legend: viewer gap. |
| 3 | t100 #1126 | What let #1126 live 186 ticks? Show traits? | R N V | Lifespan is an inherited gene (see 9); #1126 (lineage 42, a hunter, size 2.4, diet 0.47, in the west) carried a long one and kept fed. 68.5 is the generation time (parent age at birth), not lifespan: most creatures die long before old age. Body traits and movement are not in the log. |
| 4 | t100 #1126 | Is food the limit everywhere? | L N | Starvation is similar in the north and south halves (68k vs 66k). Finer regions: the log has no death position (only last-seen frame). |
| 5 | t400 #1126 | Do the flats flood and drain? | R | **No.** A tidal flat is a fixed band between low and high tide; in this log no cell ever changes habitat. The moon's only effect is tidal food growing on the flats. (A flooding version was tried and reverted.) |
| 6 | t450 #1126 | Which lineage is which in the chart? | L V | Same colours as the map. The bottom band is the biggest over the run: lineage 23 (violet). Legend/hover missing. |
| 7 | t450 #1126 | What sets the ceiling? | L N | Mostly food: 60% of deaths are starvation, 23% exposure, 12% eaten. Plant amounts are not in the log, so it cannot show which food runs out where. |
| 8 | t450 #13309 | Is 312 outgrowing its food in the west? | L | 312 never crashed: it stayed at 140–260 all run. Before t600 its median age at death was 32–38 (half its deaths were from being eaten); after, 10–20, mostly starved. Crowding, not collapse. |
| 9 | t450 #13309 | Is lifespan inherited? | R | Yes. Founders get 120–239 ticks; each child shifts by −5…+5; the range is 40–400. #13309 (559) and #1126 (42) came from different lines. |
| 10 | t450 #13309 | What is exposure? | R | Running out of energy while outside one's temperature tolerance (heat/cold adds upkeep). Starvation made worse by climate. Not about tides. |
| 11 | t800 #29638 | Why so many deaths at age 4–5? | L R N | 43% of all deaths are at age ≤ 10 (118k), mostly starved. Young deaths happen on the same habitats as all births, so not bad birth spots. A child starts with the parent's `repro_energy` (an evolving gene); the parent pays 1.25× that and breeds once it holds 2×. Births rose from ~4k to ~16k per 100 ticks while median age at death fell from ~40 to ~11: the world drifted toward many cheap children. That gene is not in the log, so this is a likely, not a shown, cause. |
| 12 | t800 #29638 | Is 23 winning by spreading? What trait? | L R | 23 is the **tidal-flat grazer**: never a hunter (diet 0.06–0.15), 62–91% of it on tidal flats, the only big lineage there. Tidal food can only be eaten by walk+swim bodies, so it must be one. It wins by having the flats (a third of the map) mostly to itself; it spreads because the flats are everywhere. Its speed is not in the log. |
| 13 | t800 #29638 | Did 312's colour change? | L V | No, colour is fixed per lineage. The red patch in the west at t450 was mostly **lineage 42** (red), living there with 312; 42 was gone by t800, leaving 312 (yellow). Also: **312 and 545 have the same colour** (viewer bug). |
| 14 | t800 #29638 | What caused the dip near t600–700? | L | Population fell from ~3,500 (t300) to ~2,100 (t700). That is peak predation (1,500–2,300 eaten per 100 ticks) and lineages 418, 42 and 559 dying out (150 and 338 shrank to almost nothing). It recovered as predation fell. |
| 15 | t1200 #46257 | Did 312 evolve something new? | L N | 312 shrank from 258 (t800) to 142 (t1200); its diet eased from 0.39 to 0.34. #46257 starved at 144 (not old age). Nothing in the log shows a new trait. |
| 16 | t1200 #46257 | Who is #38724? | L V | A big hunter (size 4.8, diet 0.41) of **lineage 440**. In its 211-tick life it killed 70 creatures, switching prey: lineage 34, then 221, then 23, and in its last 50 ticks it hunted the 545 cluster (14 kills) before dying of old age at t1234. Clickable killers: viewer request. |
| 17 | t1600 #46257 | Why did the ceiling rise? | L | Lineage 23 spread from 236 cells (t450) to 1,118 (t1600) across the tidal flats, and its bodies shrank from size 2.7 to 1.7 (smaller bodies cost less upkeep). 221 tripled at the same time. Both: more flats used, and cheaper bodies. |
| 18 | t1600 #46257 | Is 23 a walk+swim generalist? | L R | It lives on flats (63%), shallow water (16%) and lowland (17%); 3% in deep water. Yes, effectively walk+swim (see 12). Yes, that niche explains it. |
| 19 | t1600 #46257 | Did predators die out? | L | They got rarer, then came back. Kills per 100 ticks: 2,297 at t500 → 400–600 at t1000–1400 → 1,000–2,300 at t2100–2900. Hunters fell from 1,446 (t300) to ~500. Births grew much faster, so kills became a small share of the feed. |
| 20 | t2100 #136185 | Why is the south half-empty? | L N | Habitats are about the same in both halves. Exposure deaths are higher in the south (28.6k vs 23.5k) despite fewer creatures, so the south is likely harsher in temperature for the current kinds. Temperature is not in the log. |
| 21 | t2100 #136185 | What happened to 221 around t1700? | L N | 221 grew 275 → 754 → 1,259 (t1200 → 1600 → 2100) while its diet fell from 0.43 to 0.27 and it moved north (66% → 78%). It became more of a plant eater while still hunting 23. When each trait changed is not in the log. |
| 22 | t2550 #136185 | What wiped out the blue band? | L | That is **lineage 418** (blue). In t300–600 it had 1,178 deaths: 605 eaten (51%, mostly by 526 and 39), 263 old age, 217 starved. Gone by t650. Predation finished it, during the population dip. |
| 23 | t2550 #136185 | Is 23 losing ground to 221 and 545? | L | Mostly different ground: 23 lives on tidal flats, 221 and 545 on lowland (59–75%). They meet through predation: 221 eating 23 is the most common kill all run. |
| 24 | t3000 #136185 | Why did 312 spread east? | L N | 312 stayed a hunter (76%, size 3.3) and moved: its middle half ran x 5–37 at t2100 and x 15–81 at t3000. Its kills jumped at t2700–2900 (eating 23, 221 and 545). It became the top predator of the late run. Whether its movement genes changed is not in the log. |
| 25 | t3000 #136185 | How does 39 hang on? | L | 39 is third largest at the end (497). It switched from hunting (86% hunters at t450–800) to grazing (diet 0.07 by t2100) on lowland in the south-middle (x 40–56). |
| 26 | t3000 #136185 | Would population level off? | L | Yes. A longer run of the same world: 4,217 (t3000), 4,905 (t5000), 5,252 (t6000), 4,762 (t7000), 4,348 (t9000). It levels off around 4,300–5,300. |
| 27 | t650 #136185 | Who hunted 23 at t550–700? | L V | **Lineage 221**: 506 kills of 23 in t600–700, plus 39, 312, 440 and 526. They did not crash; predation fell because 39 switched to plants and 221's diet eased. Killer's lineage in the feed: viewer request. |
| 28 | t650 #136185 | Is 418 or 526 the blue band? | L | 418 (see 22). 526 (pink) lingered as a small hunter line until t2100, then starved out. |
| 29 | t650 #136185 | Per-frame counts of births/deaths? | V | Viewer request. (The table behind 14 and 19 is that chart.) |
| 30 | t650 #19391 | What does the red ring mean? | R V | Hunter: diet ≥ 0.3. Not armour. Needs a key. |

## Findings for the plan

- **Picked creatures/lineages and asked what happened next:** yes (#1126, #38724; lineages 23, 312, 221, 418, 39).
- **Asked "why" questions the log can answer:** yes. 30 questions: 22 answered fully or mostly from the log
  and rules, 8 only partly (traits over time, temperature, food, death position); 0 not at all.
- **Rated interesting (author):** #38724's hunting story (best: one individual's story the viewer could not
  give), lineage 418 (explained something seen: band loss = population dip = predation), lineage 23 (corrected
  a wrong guess), 312 as late top predator (surprise). Least interesting: population levelling off (expected).
- **Following = reading, not watching.** The author never played the replay: jumped between frames, read the
  feed, life histories and chart, used the map only to locate clusters by colour. So this question set is how a
  *text reader* follows; motion-only things (chases, migrations, one cluster pushing into another) could not be
  noticed. A tester who plays the replay may ask different questions. For the follow view this points to
  **life-history and per-individual stories** (like #38724's) as the thing to build first.
- **Colour bug misled the session:** questions about 312 at t450 were about lineage 42's dots, and 312/545 were
  confused. Fixed afterwards in the viewer (12 largest lineages get distinct colours, others grey, with a legend).
- **What S2 must record** (questions the log could not answer):
  1. **Traits per lineage over time**: size, diet, movement, lifespan, repro energy; when a change appeared
     (3, 11, 12, 15, 21, 24). The most-asked gap.
  2. **Temperature and food per place** (4, 7, 10, 20).
  3. **Where each death happened** (4, 20).
  4. **Killer's lineage** next to the victim (16, 27).
- **Follow view needs:** a legend for habitats, lineage colours and rings; hover on the lineage chart;
  clickable killer/parent IDs; a births/deaths-by-cause chart; distinct lineage colours (312 and 545 collide).
- **Design gap surfaced:** the tide is invisible. The author expected flats to flood and drain; they never do.
