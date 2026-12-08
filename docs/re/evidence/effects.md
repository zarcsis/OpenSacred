# The evidence of docs/re/effects.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The ring of poison: the Daemon's start by night

**Seen** 2026-11-04 for #1092 under the driver of #448: the Daemon's new game at 352,1722 by night, his form 1099 and its ring 1101 made among three goblins, frames taken.
The frames showed green twirls shrinking at his feet, a white fountain of sparks over him, and a green ring spreading past the twirls.

The claims it bears: docs/re/effects.md, "The ring of poison".

## The ring of poison: its start timed after the order

**Seen** 2026-12-04 for #4105 in the running original (the driver of #448; `load all-arts-daemon` at 4133,2657 at 12:00 under the god mode, his 1099 made on himself 4 s before, a goblin warrior 76 of level 1 spawned hostile at −2,+2 and held by `hold`, `arts make 1101` on it; the order's call `0x617030`, the clips' player `0x593320`, the objects' making `0x5FBA82`, the ring's start `0x7AF840` and the strikes traced; frames by the wall clock): his clip 155 began at the blend 0.5 0.07 s after the order, and the ring, the object 1008, was made at his place and started at 1.47 s, 1.40 s into the clip, some 0.07 s past its 0.7 at `GameSpeed` (as 1018's act, docs/re/arts.md, "Her lift and the staff raised"); the goblin took 26 at 1.57 s and 26 more at 2.60 s.
Its frames show his hands' green sparks alone at 1.3 and 1.4 s, a bright green disk about him some 220 pixels across at 1.5 s, wider and reaching the goblin at 1.6 and 1.7 s, widest and fading at 1.8 to 2.0 s, some 390 pixels across, and none at 2.2 s.
`tools/game/arts.py capture` of the original the same day (#4119's time base, the goblin held, 1099 made 4 s before): its frames show his hands' sparks alone at 1.4 s, the ring about the goblin at 1.7 s, and the ring widest and faint at 2.0 s.

The claims it bears: docs/re/effects.md, "The ring of poison".

## The level-up's sparks: the Dwarf's frames beside the game's

**Seen** in the frames of #4094, filed 2026-12-03: the original under the driver of #448 beside `opensacred-game`, the Dwarf's level-up at 4133,2657 at the zoom 1, frames from 0.2 s to 0.9 s after it.
The original's sparks were a pale see-through shell about the figure, rounder and some 10 to 20 pixels larger than its outline, its rim brightest, the Dwarf's own colours showing through its middle; the game's were an opaque, saturated yellow over the whole figure, hugging its outline.
Measured on the issue's frame at 0.2 s over the figure: of the yellow pixels, 58 were near white (red 250 and green 240 or more) in the original against 5,053 in the game, their mean (190, 181, 84) against (239, 222, 82).

The claims it bears: docs/re/effects.md, "The level-up's sparks".

## The level-up's sparks in three facings

**Seen** 2026-12-04 for #4094 in the running original under the driver of #448: `load all-arts-dwarf` at 4133,2657 at 12:00, the zoom 1; in each of three facings in turn (`go +3,-3`, `go -3,+3` and `go +3,+3`, each followed by 3 s standing) the console's `level 2`, frames at 0.1, 0.2, 0.3 and 0.5 s after it.
In each facing the yellow shell followed his outline as that facing showed it, its rim brightest and a little outside the figure, fainter at 0.5 s with his colours through it.
So the sparks' figure turns with him: their points are not an unturned figure of the model's own frame.

The claims it bears: docs/re/effects.md, "The emission at a figure"; docs/re/effects.md, "The level-up's sparks".

## The models' states' world transforms

**Seen** 2026-12-04 for #4160 in the running original under the driver of #448: the Dwarf at the arena with a goblin beside him; probes in the model's draw `0x405C90` at `0x405ECA` and `0x405EFA` over a frame.
At `0x405ECA` each of the frame's eight rendering states had its matrix's flag 1, and at `0x405EFA` the matrix handed to `SetTransform` was the identity for all eight; the product's branch (`0x405EE6`) was never reached.
The eight states: the goblin's of 1,408, 1,006 and 130 vertices; the Dwarf's of 1,017, 584 and 110; his goggles' of 204; and one of 85, his warhammer by its count (its mesh in the converter's master has 94 vertices, 85 distinct).

The claims it bears: docs/re/drawing.md, "The models"; docs/re/effects.md, "The emission at a figure".

## The level-up's sparks' points on the Dwarf

**Seen** 2026-12-04 for #4094 in the running original under the driver of #448: `load all-arts-dwarf`, the console's `level 3`; a probe after the rendering state's lock in `0x767FB0`, at `0x768094`, and one at each spark's place as it is written, at `0x7680E8`.
The Dwarf's model gave three rendering states of 1,017, 584 and 110 vertices, each vertex three floats (the state's stride, its `+0x34`, 3, the same that the model's draw `0x405C90` reads at `0x405F09`), so `V` 1,711, `N` 500 and the step 3.
The sparks took every third vertex of the first state, 339, then of the second's first 483 vertices, 161, and none of the third.
The 500 places lay within 28 units across, 39 deep and from 0 to 54 over the ground about the hero, the first state's from his feet to 47 up and the second's from 13 to 54: his body, then his head and beard, in the world and turned with him.
The spark of the body's vertex 720, the second of its two position slots that no corner uses, lay half a unit under the ground at his feet.
His goggles' state of 204 vertices, a worn item drawn after him, was not among them.

The claims it bears: docs/re/effects.md, "The emission at a figure"; docs/re/effects.md, "The level-up's sparks"; docs/re/fight.md, "The hero's levels"; docs/02 §4.5.

## A Granny rendering state's streams read whole

**Seen** 2026-12-04 for #4167 in the running original under the driver of #448: `load all-arts-dwarf`, the console's `level 2`; a second Frida session at `0x768094` reading whole the six streams of each of the Dwarf's three states: the posed positions, the two sources, the posed normals and the indices.
The texture coordinates of all 1,017, 584 and 110 vertices were those of the render mesh's rule (docs/02 §4.5), vertex for vertex in its order, and the triangles were the passes' rows in order, each with its first two corners swapped: 4,152, 2,472 and 408 indices.

The claims it bears: docs/02 §4.5; docs/re/effects.md, "The emission at a figure".

## The level-up's sparks' light facing the camera

**Seen** 2026-12-04 for #4094 in the running original under the driver of #448 beside `opensacred-game` with #4148, both at 1024 × 768: the Dwarf walked by `go +1,+1` and stood 2.5 s before the console's `level 2`, facing the camera in both; frames at 0.1, 0.3, 0.5, 0.9, 1.3 and 2.6 s after the order.
The light was each frame's rise in red, green and blue over the frame at 2.6 s, the sparks gone, in a box of 200 × 220 pixels about him, his figure the pixels of that last frame unlike the grass.
- Over his figure the original's sparks added 1.10, 0.99, 0.84, 0.46 and 0.18 million at 0.1 to 1.3 s, and about it 1.36, 1.14, 0.89, 0.43 and 0.16 million; the game's, each quad then laid 2 world units before its vertex, 1.55, 1.40, 1.21, 0.72 and 0.29 million over it and 1.65, 1.33, 1.05, 0.52 and 0.17 million about it.
- The pixels near white over his figure (each channel 235 or more) were 261, 181, 124, 47 and 29 in the original against 819, 600, 441, 134 and 22 in the game.
- In the original the round of his tunic over his left shoulder and arm, the screen's right of his figure, stayed its own pale colour at 0.1 to 0.5 s, a little yellowed, inside a bright rim along its outline, and gained sparks over it only as they shrank, by 0.9 s; the game's was yellow-white over the whole figure from the first frame.
- The game again, its quads at their vertices' own depths, the same setup: 1.38, 1.23, 1.06, 0.63 and 0.26 million over his figure and 1.59, 1.25, 1.01, 0.50 and 0.15 million about it; near white over it 570, 399, 262, 53 and 6; his goggles, face and beard showing through the sparks.
- Measured again for #4160 on those frames, the light taken per pixel of each game's figure (9,978 pixels of the box in the game, 9,355 in the original, of the mean colours (99, 87, 57) and (100, 88, 54)): the game's sparks added 1.17, 1.17, 1.19, 1.30 and 1.31 times the original's per pixel over the figure at 0.1 to 1.3 s, and 1.17, 1.10, 1.13, 1.16 and 0.94 times about it (**estimate**).

The claims it bears: docs/re/effects.md, "The level-up's sparks".

## The level-up's sparks' light at matched ages

**Seen** 2026-12-04 for #4167 in the running original under the driver of #448 beside `opensacred-game` at #4160's merge, both at 1024 × 768: the Dwarf walked by `go +1,+1` and stood 2.5 s before the console's `level 2`.
The original's frames were aged from the burst `0x767FB0` by the traced draw `0x7969CB` of each frame, the game's by the world's times of the frames its `record` wrote, each pair within 8 ms, at 0.12, 0.23, 0.32, 0.53, 0.72, 0.93, 1.13 and 1.33 s.
The light was each frame's rise in red, green and blue over a frame of its own game at 3.5 s, in a box of 200 × 175 pixels about him less the original's mouse cursor.
- All the light that the game's sparks added was 1.08, 1.06, 1.04, 1.00, 0.94, 0.89, 0.83 and 0.76 times the original's.
- Over each game's own figure (the base's pixels unlike the grass, 7,115 in the original and 6,434 in the game, whose figure stood a few pixels lower in the box) 0.96, 0.95, 0.93, 0.89, 0.84, 0.79, 0.74 and 0.71 times, and about it 1.20, 1.18, 1.17, 1.14, 1.09, 1.04, 0.97 and 0.86 times.
- The original's light fell to 0.66, 0.33 and 0.12 of its first at 0.53, 0.93 and 1.33 s, the sparks' sizes' sum to 0.67, 0.36 and 0.13; the game's to 0.61, 0.27 and 0.08, toward the fall of their areas' sum (0.49, 0.18 and 0.04).
- The bases stood at another pose than the measured frames, so that these falls are not the sparks' alone ("The level-up's sparks held at known ages").

The claims it bears: none; "The level-up's sparks held at known ages" measures the falls again.

## The level-up's sparks' sizes and life

**Seen** 2026-12-04 for #4167 in the running original under the driver of #448, the setup of "The level-up's sparks' light at matched ages"; a second Frida session on the burst `0x767FB0`, the update `0x7640C0` and the draw `0x7969CB` of the burst's system.
The burst laid 500 sparks of sizes from 4.0 to 9.96, spread evenly (their mean 6.99), each shrinking by 5 times the update's time, which was the frame's real time (2.017 s of it over 2.0 s of the clock); the system was updated before each draw from the burst's own frame on, and its last spark was gone 2.0 s after the burst.

The claims it bears: docs/re/effects.md, "The level-up's sparks".

## The level-up's sparks held at known ages

**Seen** 2026-12-04 for #4172 in the running original under the driver of #448 beside `opensacred-game`, both at 1024 × 768, the setup of "The level-up's sparks' light at matched ages": the Dwarf at 4134,2658, a step `go +1,+1` from the save's 4133,2657.
In the original a second Frida session summed the times that the update `0x7640C0` of the burst's system was handed from the burst `0x767FB0` on, and handed it, at the update that would pass the age, the time left and then 0, so that its sparks stood at that age; the driver's `pause on` stood the hero.
In the game the world paused at about the age after the order.
In each, a frame, the sparks' sizes read (from the system's particles in the original, from the burst's particles in a save in the game), and the base: a frame with the sparks put out in the original and with the effects' meshes hidden over Bevy's remote protocol in the game.
Two runs, at 0.12, 0.53, 0.93, 1.33 and 1.6 s and at 0.12, 0.53, 0.93, 1.13 and 1.33 s, the two games' sums of their sparks' squared sizes within a sixth of each other at each age.
- All the light that the game's sparks added, in the box of 200 × 175 pixels about him or in one of 280 × 218 alike, was 1.00 and 1.06 times the original's at 0.12 s, 0.98 and 0.97 at 0.53 s, 1.15 and 1.08 at 0.93 s, 1.26 at 1.13 s, 1.48 and 1.25 at 1.33 s and 1.04 at 1.6 s.
- Each game's light fell from its first to 0.61 to 0.64, 0.27 to 0.30, 0.16 and 0.07 to 0.08 in the original and to 0.58 to 0.59, 0.31, 0.19 and 0.10 in the game at 0.53, 0.93, 1.13 and 1.33 s, in both between the fall of the sparks' sizes' sum (0.65 to 0.71, 0.36 to 0.39, 0.24 to 0.25 and 0.14 to 0.16) and that of their squares' (0.46 to 0.53, 0.19 to 0.20, 0.10 and 0.05).
- Per square unit of the sparks' sizes the game's light was 1.01 and 1.03 times the original's at 0.12 s, 0.99 and 1.08 at 0.53 s, 1.22 and 1.08 at 0.93 s, 1.31 at 1.13 s, 1.27 and 1.22 at 1.33 s and 0.98 at 1.6 s; at 0.12 s 0.91 to 0.96 times over the figure and 1.10 to 1.16 times about it.
- The pixels near white in the box (each channel 235 or more) were 324 and 285 in the original against 549 and 578 in the game at 0.12 s, 109 and 120 against 297 and 249 at 0.53 s, 22 and 24 against 7 and 11 at 1.33 s, and 19 against none at 1.6 s.
- The game's frames before the burst in the recording of "The level-up's sparks' light at matched ages" rose 93,000 to 102,000 over that entry's base, half the sparks' light at 1.33 s (**estimate**): its bases' pose made its faster fall.

The claims it bears: docs/re/effects.md, "The level-up's sparks".

## The level-up's sparks held under the crown

**Seen** 2026-12-04 for #4183 in the running original under the driver of #448 beside `opensacred-game` at #4171's merge, the setup of "The level-up's sparks held at known ages" (the Dwarf at 4134,2658, the light in the box of 200 × 175 pixels); three runs held at 0.12, 0.53, 0.93, 1.13, 1.33 and 1.6 s, the two games' sums of their sparks' squared sizes within a seventh of each other at each age.
- All the light that the game's sparks added was 0.98 to 1.06 times the original's at 0.12 s, 1.00 to 1.10 at 0.53 s, 1.02 to 1.37 at 0.93 s, 1.10 to 1.23 at 1.13 s, 1.13 to 1.37 at 1.33 s and 1.03 to 1.40 at 1.6 s.
- Per square unit of the sparks' sizes, 0.98, 0.99 and 0.95 times at 0.12 s, 1.05, 1.00 and 1.03 at 0.53 s, 1.19, 1.15 and 1.17 at 0.93 s, 1.21, 1.13 and 1.16 at 1.13 s, 1.21, 1.16 and 1.26 at 1.33 s and 1.22, 1.52 and 1.18 at 1.6 s.
- The pixels near white were 308, 281 and 304 in the original against 490, 547 and 549 in the game at 0.12 s, 24, 26 and 30 against 16, 6 and 12 at 1.33 s, and 16, 19 and 21 against 3, 1 and 1 at 1.6 s.
  Of the original's late ones 14 to 19 were its base's own, near white with the sparks put out, at his head (497 to 517 pixels across and 296 to 327 down; his goggles and the top of his beard by their place, **estimate**), where the game's base held 2 or fewer.
  So the sparks themselves turned 5, 9 and 11 pixels white in the original against 15, 5 and 11 in the game at 1.33 s, and 1, 5 and 2 against 3, 1 and 0 at 1.6 s.
- In the third run the held sparks were also lifted 80 units over him, clear of his body, some 137 pixels up the screen, and moved toward the viewer along the line of sight, 300 units in the original and 500 of the game's world, before him and on the same pixels, each frame against its base.
  Lifted, the game's added 1.00, 1.04, 1.10, 1.04, 1.03 and 1.02 times the original's light per square unit at the six ages, in a box of 200 × 190 pixels over him.
  In place the original's showed 0.58, 0.45, 0.31, 0.27, 0.22 and 0.20 of their lifted light and the game's 0.54, 0.44, 0.32, 0.31, 0.27 and 0.23.
  Moved toward the viewer the original's added 0.73 to 0.82 of their lifted light per square unit at every age and the game's 0.94 to 0.98: something dimmed the original's before him as well as behind.

The claims it bears: docs/re/effects.md, "The level-up's sparks".

## The level-up's sparks moved before the Dwarf

**Seen** 2026-12-04 for #4183 in the running original alone, the setup of "The level-up's sparks held under the crown"; the second Frida session moved, laid or put out the held sparks of the burst `0x767FB0`, their update `0x7640C0` handed 0.
- At 1.33 s, moved toward the viewer along the line of sight, they added 0.60 of their light in place at 1 unit back, 1.41 at 1 unit forward, 2.55 at 10 and 3.05 from 30 units on to 300: past 30 units his body hid nothing, and what dimmed them further did not hang on their depth, neither the body's depth test nor the camera's near plane.
- Held so over four later poses of his idle, their light in place stayed within 0.92 to 0.99 of the first.
- 300 units toward the viewer and moved 70 units to the screen's right they added 0.38 of their light there unmoved, and moved 70 to the left 1.29; each spark's light there against the same spark's moved to the left was 0.99 on the cloud's left half and 0.64 on its right half.
- At 1.13 s, 256 sparks of the size 2 laid 300 units toward the viewer on a grid of 18 pixels about him, the rest put out: those left of some 520 pixels across added each the same light (1.00 to 1.04 of the median), and those right of it, but for some in gaps of the leaves, 0.52 within 20 pixels of the point at 514,323, then 0.61, 0.56, 0.50, 0.45, 0.34, 0.24, 0.16 and 0.09 by 20 pixels out to 180.
  The crown faded about his point with `k` 0 lets through `1 − (50 + 205·d/190)/255` at `d` pixels (docs/re/drawing.md, "The trees about the heroes"), 0.67, 0.59, 0.52, 0.43, 0.33, 0.25, 0.18 and 0.09 at those distances, and more within 20 pixels, where the original fades the corners of its pieces and not the point: within 0.06 from 20 pixels on.
  That his point lay at 514,323, where the probes of the crown's fade at 4134,2656 found it (docs/re/drawing.md, "The trees about the heroes"), is an **estimate**.
- So his late sparks lost some quarter of their light to the crown of the tree of a later row on his right, which `0x62FF60` fades about his point and draws after his cell's effects.

The claims it bears: docs/re/drawing.md, "The effects under a faded tree"; docs/re/effects.md, "The level-up's sparks".

## The level-up's sparks with no crown over the Dwarf

**Seen** 2026-12-04 for #4183 in the running original under the driver of #448 beside `opensacred-game` at #4171's merge: the Dwarf at 4133,2660, a step `go +1,+1` from 4132,2659, the rest as in "The level-up's sparks held under the crown"; three runs, the first at the six ages and the two others at 0.93 to 1.6 s, the two games' sums of the squared sizes within an eighth of each other.
- Per square unit of the sizes the game's light was 0.99 times the original's at 0.12 s, 0.93 at 0.53 s, 0.97, 0.96 and 1.05 at 0.93 s, 0.99, 1.08 and 1.00 at 1.13 s, 1.15, 1.05 and 0.99 at 1.33 s and 0.78, 1.16 and 0.88 at 1.6 s, their means 0.99, 1.02, 1.06 and 0.94 at the last four ages; all the light 0.98, 0.93, 0.99 to 1.19, 0.98 to 1.13, 0.97 to 1.17 and 0.87 to 1.19 times at the six.
- The sparks' own pixels near white, white in the frame and not in its base, were 664 in the original against 748 in the game at 0.12 s, 232 against 227 at 0.53 s, 49, 30 and 48 against 57, 45 and 67 at 0.93 s, 18, 24 and 16 against 24, 19 and 16 at 1.13 s, 9, 16 and 2 against 8, 15 and 10 at 1.33 s, and 3, 1 and 1 against 2, 1 and 3 at 1.6 s.
- Lifted, the game's added 0.93 to 1.03 times the original's light per square unit.
  In place the original's showed 0.69, 0.60, 0.44, 0.38, 0.31 and 0.28 of their lifted light and the game's 0.73, 0.55, 0.44, 0.38, 0.34 and 0.22 in the first run, the two games' shares within 0.06 of each other at every age of the three runs.
  Moved toward the viewer they kept 0.95 to 0.99 of it in the original and 0.93 to 0.97 in the game.
- The crown of that tree lies over the Dwarf at 4134,2656 and 4134,2658 and over the Seraphim's whole figure at 4133,2657 (docs/re/effects.md, "The puffs and the crown, measured"), and over neither at 4133,2660.

The claims it bears: docs/re/effects.md, "The level-up's sparks".

## The braziers of 50,39 by noon and by night

**Seen** 2026-10-27 for #1159, #1092 and #1191 in the running original under the driver of #448, `opensacred-game` beside it for the last two: the four braziers about the cell (3239, 2532) of 50,39 at the zoom 1, by noon and by night.
- By noon each bowl bears a small flame of about 20 pixels, a yellow core and an orange top under a faint grey smoke.
- Measured by noon: 239 of a flame's pixels of red above 200 and green above 150, its brightest (255, 255, 157); the game's then 247 and (255, 255, 165), its extent within two or three pixels of the original's.
- By night the flame keeps its yellow and orange while the scene darkens, its smoke lighter than the ground about it.

The claims it bears: docs/re/effects.md, "The fires and smokes: `cParticleSystem_smoke`".

## The butterflies of 54,42 by noon and by night

**Seen** 2026-10-27 for #1159 in the running original: the sector 54,42 by noon and at 23:30, at the zoom 1.
- Four swarms drawn at once, of 3, 5, 6 and 6 butterflies, each moving some 0.3 units a frame, about 20 a second.
- By noon small coloured specks; by night clusters of three to six yellow-green glowing dots.

The claims it bears: docs/re/effects.md, "The butterflies: `cParticleSystem_butterfly`".

## The magic skeleton's drain beam

**Seen** 2026-10-28 for #1263 in the running original, `opensacred-game` beside it: a Daemon of the level 1 killing a magic skeleton of the level 3, `createLaserbeam` (`0x604030`) traced, frames about every third of a second from the skeleton's fall.
- The trace ran as the skeleton fell, and a beam lay between the Daemon and it, its light showing as a glow.

The claims it bears: docs/re/effects.md, "The laser beams".

## The BFG and the braziers beside the game's by day

**Seen** 2026-11-04 for #2017 in the running original beside `opensacred-game`, both at the zoom 1 by day.
- The Seraphim's BFG at 3262,2560, measured against the hero's height: the starburst's bright core 0.54 of it wide in the original against 0.24 in the game then, the ground glow 1.2 against 0.6.
- The braziers of 50,39 by noon: the original's flames orange, where the game's were then pale and their smoke white.

The claims it bears: docs/re/effects.md, "The BFG (875)" and "In `opensacred-game`" of the bolts.

## The red smoke at a grave by noon and by night

**Seen** 2026-11-03 for #1846 in the running original under its driver: the hero at 1509,1216, `script OMO10251GrabTriggerArea_10251` run by noon and by night.
- A bright red puff over the grave by noon, a dark red one by night.

The claims it bears: docs/re/effects.md, "The generic system's flashes".

## The variant 5's one maker probed

**Seen** 2026-11-03 for #1888 in the running original under its driver: the zombie 33 named `res:R2_special_Zombie` that `grab_special_ok` makes, killed, its death function `special_R2_OD` making two objects at `CPOS:res:R2_special_Zombie` and a `Partikel` of the variant 5 at `cpos:res:R2_special_Zombie`; probes at `0x4A915F`, `0x4A918F` and `0x796E50`.
- The `Partikel`'s name gave the key −1 at the lookup (`0x464BD0`), the creature found was 0 and its cell −1, and no 856 started between the death function's start and its popup.

The claims it bears: docs/re/effects.md, "The generic system's flashes".

## The gold arrows of the Gladiator's quest 30

**Seen** 2026-11-03 for #1846 in the running original under its driver: a Gladiator's new game, `script extquest1`, `extquest2` and `trigger2_2` run.
- A gold arrow pointing down over the stairs, turning, with a thin gold ring climbing about its lower half.

The claims it bears: docs/re/effects.md, "The generic system's flashes".

## The gold arrows through a save

**Seen** 2026-11-22 for #3443 in the running original under the driver of #448: the Gladiator's game of `extquest1`, `extquest2` and `trigger2_2`, the hero by the stairs at 3787,337; a save, then its load through the saves' window.
- After the load the gold arrow stood over the stairs as before, and the load's log rebuilt two systems of the type 856, the two arrows, among the others of the particles' part.

The claims it bears: docs/re/effects.md, "The generic system's flashes" and "Through a save".

## The gold arrow's light by noon

**Seen** 2026-11-23 for #3169 and #3601 in the running original under the driver of #448: the Gladiator's new game, `extquest1`, `extquest2` and `trigger2_2` run, the hero at 3787,337 at 12:00, three frames.
- The arrow a saturated yellow gold: the face turned toward the light an even bright yellow, its edges and the facets toward the upper left a lighter, near-white yellow, the faces turned away a deeper ochre; the thin gold ring about it.

The claims it bears: docs/re/effects.md, "The generic system's flashes".

## The steps' small fire behind the Seraphim

**Seen** 2026-11-02 for #1808 in the running original, `opensacred-game` beside it: the Seraphim's start with the six statues of set 23 carried, after a few steps.
- A trail of flames over glowing cracks behind her in both, the game's flames a little brighter at their cores.

The claims it bears: docs/re/effects.md, "The steps' small fire".

## The big demons' fire's small fire traced

**Seen** 2026-11-19 for #2898 in the running original: a spawned big demon 94 casting its spell 50, the maker of its 878 (`0x527669`) traced.
- The maker ran as the demon 94 cast, and a small fire burned at its feet.

The claims it bears: docs/re/effects.md, "The steps' small fire".

## The Big Demon's steps' fire at 50,39

**Seen** 2026-11-21 for #3028 in the running original under the driver of #448, `opensacred-game` beside it: the Seraphim at 50,39, a Big Demon of the level 2 closing on her; probes of its fire's strikes at `0x5AE5B8` (the sides' predicate's answer) and `0x5AE5F2` (the event's target and caster).
- In both games a small fire at the demon's steps as it closed on her.
- The predicate held for the hero, and the fire sent her its event from the demon once a second.

The claims it bears: docs/re/effects.md, "The steps' small fire".

## The braziers of 50,39 in the renderer's wind

**Seen** 2026-11-24 for #3154 in the running original under the driver of #448: a Wood Elf's new game, the hero at 3232,2528, the clock set to 00:00, 6:00, 12:00 and 18:00 in turn and held by `day-speed 0`, six frames at the zoom 1 from 8 to 10 s after each, the two braziers above the statue on the screen measured; for #3661 the same frames beside `opensacred-game`'s at 1024 × 768.
- At 00:00 each flame lies over toward the screen's left as a slanted tongue roughly 30° above the horizontal, its grey smoke trailing on up and to the left as far as about 35 pixels from the bowl's middle.
- Its bright part (red above 200) then reaches about 21 pixels left of the bowl's middle, where it reaches 9 at the other three times, and its middle lies about 7 pixels left of where it stands at 6:00 and 18:00.
- At 12:00 the flame stands upright, its middle about a pixel to the right; at 6:00 it stands taller, its top about 5 pixels above noon's; at 18:00 it is squat, its top about 5 pixels below noon's and its smoke spread low over the bowl.
- The two braziers' bright pixels a frame: 255 and 226 at 00:00, their middles 6.9 and 6.7 pixels left of their bowls' and reaching 20.9 and 20.1; 197 and 208 at 18:00.
- The game's beside them, its flames and smoke drawn as one mesh in their slots' order: 262 and 238, 8.0 and 6.2, reaching 19.7 and 18.1, and 204 and 177; drawn as two meshes, 162 and 134, 3.7 and 2.3, and 133 and 153; at 6:00 and 12:00 as many as the original's.

The claims it bears: docs/re/effects.md, "The renderer's wind".

## The breath's fires with no burnt ground

**Seen** 2026-12-05 for #4221 in the running original under the driver of #448, `opensacred-game` beside it: the Daemon's 1102 at 4133,2657.
- From 2.8 to 6.0 s after the order the breath's fires burned on the grass with no cracks on the ground about her; the game's then laid yellow glowing cracks of `FX_GROUNDSTEP` about her feet.

The claims it bears: docs/re/effects.md, "The steps' small fire".

## The Seraphim's puffs probed

**Seen** 2026-12-04 for #4185 in the running original under the driver of #448: `load all-arts-seraphim` at 4133,2657 at 12:00, a goblin of the type 76 held two cells off, the art made, the world paused at a time after the order; a second Frida session at the start `0x7773D0`, the draw `0x776CA0`, the billboards `0x761B00` and the device's `DrawPrimitive`; `opensacred-game` beside it, its sights read from its save and its base frame with the two sights' meshes hidden alone.
- Her 21 at 6.0 s: two sights of the style 8, one at each hand, their clocks 7.06 to 7.08 at the rate 1.2, of 45 to 49 particles each; the block's colour `0x505080` and its spread `0x101030`, its buoyancy −30 ± 10, its size 6 ± 2 and its interval 0.025 s, the layer's life −1 and size −6 a second.
- Each particle's red and green bytes lay within 64 to 95 and its blue within 80 to 174, each at random.
- At the sights' draw the device held `PARTICLE_GLOW03` as a 64 × 64 surface of A4R4G4B4, texel for texel the converter's master of it (the surface read under a lock); its states the depth tested and not written, `ONE` and `ONE`, the stage's `MODULATE` of the texture and the vertices' colour, linear filtering and no mipmaps, no fog.
- Each live particle was one quad of the half side its size, square to the view: its corners at ±1 across and ±(0, −0.447, 0.894) up, times its size, from its place (the vertices read); every live particle of a sight drawn in one call.
- Like particles of the colour (32, 32, 32) and the size 8 stacked at one place over her head added 32 each at the quad's middle until white, and 19,725 each over the frame in the three channels, as a quad of 30.6 pixels a side at the zoom 1 gives (1.915 pixels a unit).
- The same particles lifted 80 units over her body added 623,000 over the frame against 415,000 in place, the three channels summed, and turned 640 pixels white against 10.
- A depth test set off through the device at `0x776CA0` changed the frame by some 6% alone.
- Her 18 at 2.0, 2.4 and 2.8 s: one sight of the style 7 at her right hand, its block's colour `0x505050` and spread `0x303030`, its size 10 ± 5 and interval 0.1 s, the layer's size −6 a second; 4, 9 and 13 particles, each channel of each within 32 to 127: cyan (35, 119, 120), green (72, 113, 46), pink (127, 57, 90) and olive (102, 125, 34) among them.
- The game's 21 at the same moment: the same counts, sizes, colours and places within the rolls' spread, its light over the same pixels, each cluster's spread on the screen within a pixel of the original's, but 444,000 at her hands against the original's 285,000 and 21% less above them, and 479 pixels white against 8.

The claims it bears: docs/re/effects.md, "The casts' sights".

## The Seraphim's energy bolts' start probed

**Seen** 2026-12-04 for #4185 in the running original under the driver of #448: `load all-arts-seraphim` at 4133,2657 at 12:00, her 1019 made on herself with a goblin held two cells off, a second Frida session at the starts `0x796E10`, `0x790CE0` and `0x7773D0`, timed from the order; four casts; `opensacred-game` beside it.
- At 1.38, 1.41, 1.42 and 1.48 s after the order one 856 of the variant 2 in `0xFF8080FF` (500 slots, at her sword, the one item in her hands) and the two 844s (200 slots each) started in the same frame, and no cast's sight (791) at all.
- Frames at 1.3, 1.5, 1.7 and 2.0 s: the sword still in her hand at 1.3 s; at 1.5 and 1.7 s a pale grey-white puff at each hand and a smaller one by her foot at the sword's tip; at 2.0 s the bolts' arcs about her hands, the puffs fading.
- The game's act came at 1.31, 1.33, 1.35 and 1.36 s after the order in four casts (one at 1.81 s, after a slow start of the art), the sword's sparks and the bursts with it.

The claims it bears: docs/re/effects.md, "The Seraphim's casts".

## The Seraphim's puffs and the crown

**Seen** 2026-12-04 for #4188 in the running original under the driver of #448 and in `opensacred-game` at `a460e255`, both at 1024 × 768 and the zoom 1: `load all-arts-seraphim` at 12:00, a goblin 76 of level 1 held two cells off, her 21 made on herself, at 4133,2657 and at 4133,2660 (`cell 4132,2659` and `go +1,+1`), the world paused 6.0 s after the order.
In the original a second Frida session at the start `0x7773D0` read and moved every live particle of the two sights; in the game the sights' meshes were moved over Bevy's remote protocol and their particles read from a save.
Frames with the sights in place, moved 300 units toward the viewer along the line of sight (500 of the game's world), lifted 80 units, and put out or hidden for the base; the light each frame's rise in red, green and blue over its base in a box of 160 × 290 pixels about her and the lift, per unit of the particles' sizes squared times their three colour bytes; four runs at 4133,2660 and two at 4133,2657 in each game.
- In both games she faced as at the load and stood alike at 6.0 s: in the original her facing `(1.12, 1.12, 0)` before and after, `0x44DBF0` not called for her.
- At 4133,2660: moved toward the viewer the original's sights kept 1.00 of their lifted light and the game's 0.99; in place the original's shed 1.54 per unit (1.52 to 1.57) and turned 545 pixels white (464 to 650), the game's 1.49 (1.37 to 1.58) and 507 (457 to 569); in place 0.93 and 0.92 of their light moved before her in the two games.
- The original's puffs at 4133,2660 were bright white cores in pale blue-violet halos, as the game's.
- At 4133,2657 the crown of the tree on her right lay over her whole figure in the original, its veil dimming her own colours: moved toward the viewer the original's sights kept 0.69 of their lifted light and the game's 0.96; in place the original's shed 1.11 per unit and turned 12 pixels white, the game's 1.46 and 425; lifted 80 units, some 137 pixels up the screen, 1.73 per unit against 1.75.
- Her 1019's two 844 bursts held 1.55 s after the order, their sparks alone moved or put out and their comets' glows kept in the base, the game's Seraphim turned to the original's facing first, the ages by the sparks' life: at 4133,2660 at 0.18 to 0.22 s, lifted, the original's added 882,000 and 911,000 in the box against the game's 887,000 and 925,000; in place they turned 736 and 754 pixels white against 756 and 784, and kept 0.90 and 0.96 of their light moved toward the viewer against 0.91 and 0.92; two runs of the original's and three of the game's near those ages.
- At 4133,2657 the original's bursts turned 40 pixels white against the game's 524.

The claims it bears: docs/re/effects.md, "The casts' sights" and "The Seraphim's casts"; docs/re/drawing.md, "The effects under a faded tree".

## The Seraphim's bursts over her figure

**Seen** 2026-12-04 for #4196 in the running original under the driver of #448 and in `opensacred-game` of #4188's build, both at 1024 × 768 and the zoom 1: `load all-arts-seraphim` at 12:00, `cell 4132,2659` and `go +1,+1` to 4133,2660, where no crown lies over her, a goblin 76 of level 1 held two cells off, her 1019 made on herself, the game's Seraphim turned to the original's facing first; the world paused so that the 844s' sparks were 0.13 to 0.33 s old in twelve runs of the original's and 0.07 to 0.25 s old in fifteen of the game's.
In the original a second Frida session at the starts `0x790CE0` and `0x796E10` read and moved every live particle of the two 844s and of the 856 apart, and logged at each run of `0x790680` each 844's place and its sparks' mean place; in the game the sights' meshes were hidden or moved over Bevy's remote protocol and their particles read from a save.
Frames with all in place, with the 856 put out, with the 844s' sparks then moved toward the viewer or lifted 80 units, with both put out for the base, with the 856 back alone, and with it moved toward the viewer, alone and under the 844s' sparks; the light each frame's rise over its base in #4188's box, in thousands.
- With the 856 put out the 844s' sparks added in place 706 to 783 in the original at 0.18 to 0.22 s against 661 to 757 in the game at 0.185 to 0.202 s, moved toward the viewer 752 to 818 against 704 to 801, lifted 899 to 964 against 863 to 932; at 0.166 s in each, 647, 693 and 867 against 653, 693 and 859.
- Over the 856 in place they kept 0.61 to 0.67 of that light in the original and 0.68 to 0.74 in the game, 455 to 520 against 469 to 546; over the 856 moved toward the viewer 0.58 in the original (one run at 0.2 s) and 0.56 to 0.60 in the game (four runs).
- Under their footprint the original's 856 held 1,907 to 2,196 pixels' channels at 250 or more and the game's 1,398 to 1,805.
- The 856's own light in place was 683 to 740 in the original and 569 to 666 in the game; per square unit of its sparks' sizes 0.20 to 0.25 in the original (six runs, 0.2 to 0.33 s) and 0.16 to 0.20 in the game (nine runs); moved toward the viewer 0.222 in the original at 0.2 s and 0.212 to 0.229 in the game.
- In place the original's 856 kept 0.90 to 0.99 of its light moved toward the viewer (six runs) and the game's 0.75 to 0.79 (four runs).
- The original's glare at her right hip spread over her hip and thigh, where the game's stopped at her body's outline, and the game's glare at her foot was cut on the side of her leg.
- In the original's twelve runs her hands stayed within 3 units of the burst's place until 0.25 to 0.3 s after it and then moved 16 to 18 units by 0.45 to 0.5 s, while the sparks' mean place moved 2 to 5 units, 13 to 15 behind the hand.

The claims it bears: docs/re/effects.md, "The Seraphim's casts".

## The Daemon's 66, 65 and 64 at two cells

**Seen** 2026-12-05 for #4221 by `tools/game/arts.py capture` in the running original and in `opensacred-game`: `load all-arts-daemon` at 12:00, a goblin warrior 76 of level 1 held two cells off, the spell at the level 1 on it, frames from 0.2 to 6.0 s after the order; at 4133,2657, and at 4133,2660 by `cell 4132,2659` and `go +1,+1`.
- At 4133,2657 the original's Daemon faced left after the load where the game's faced the camera, and the crown of the tree on her right lay over her in the original alone; the game's black puffs of 66 at her hands covered 1.5 to 2 times the original's dark pixels, and its fire trails of 65 and 64 looked a third of the original's one wide arc.
- At 4133,2660, under no crown, both facing the camera: the puffs of 66 darkened 3.8, 8.9, 10.2 and 7.7 thousand pixels anew in the original at 0.5, 0.9, 1.4 and 2.0 s against 4.2, 9.4, 10.6 and 8.7 thousand in the game, their summed darkening within 3%; 65's and 64's trails were the same two curls and upright column of flame in both, of one size and time.

The claims it bears: docs/re/effects.md, "The casts' sights".

## The crown over the Dwarf in the greed's frames

**Seen** in the original's frames of the greed's runs of 2026-12-04 (the driver of #448; `load all-arts-dwarf` at 12:00, 1024 × 768, the zoom 1, `arts make 55` on himself), read for #4623.
- The first run's frames at 4133,2657, the save's cell, at 2.0, 2.8 and 4.0 s after the order: the faded leaves of the crown of the tree on his right lie over his whole figure and over the ring on the ground about him.
- The frames of #4160, each facing from a fresh load and a step before the order (`go +1,+1` to 4134,2658, `go -1,+1` to 4132,2658, `go +1,-1` to 4134,2656), eight frames with the billboards' depth test and eight of the same cast without it.
  The stars' light is each pixel's rise of red, green and blue over the eight frames' per-pixel median, summed where it is 60 or more, in a box from 70 pixels left of x = 514 to 70 right of it and from 250 to 419 down; x = 514 is where his point lay at 4134,2656 (docs/re/drawing.md, "The trees about the heroes").

| Cell, his facing | The light right of x = 514 over the light left of it, the test on and off | The pixels of 250 or more in every channel a frame, left and right, the test on | The same, the test off |
|---|---|---|---|
| 4134,2658, the camera | 0.48, 0.52 | 26.2, 0.4 | 48.6, 0.4 |
| 4132,2658, the screen's left | 0.67, 0.78 | 38.9, 15.5 | 72.5, 28.1 |
| 4134,2656, the screen's right | 1.75, 1.27 | 0.6, 2.1 | 0.0, 2.0 |

- At 4134,2658 the crown's faded leaves lie by eye over his screen-right arm and shoulder and over the right of the ring, his left side and the ring's left clear of them; at 4132,2658 nothing lies over him or the ring.

The claims it bears: docs/re/effects.md, "The Dwarf's greed".

## The light manager's slots probed

**Seen** 2026-11-08 for #2282 in the running original under the driver of #448: a probe of `0x642B90` while the Wood Elf's thorns' plants (848) made their lights.
- The manager's `+0x04`, its count of the device's lights, was 8.

The claims it bears: docs/re/effects.md, "The systems' Direct3D lights".

## The casts' sights beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448 and in `opensacred-game` beside it: the Mage's fireball and the Daemon's fire form cast in each.
- The original's Mage: small orange glows at his left hand as he cast, as in the game.
- The original's Daemon in his fire form: tongues of flame about his raised hands, where the game showed orange sparks at his hands.

The claims it bears: docs/re/effects.md, "The casts' sights".

## Anducar's demon's cast sights probed

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448: Anducar's demon casting his fire bolt, a probe of the sights' draw `0x776CA0`.
- His sights were drawn of the style 13, their system's `+0xA9` 2.

The claims it bears: docs/re/effects.md, "The casts' sights".

## The style 22's twirls by day and by night

**Seen** 2026-12-04 for #4090 in the running original under the driver of #448: `load all-arts-daemon` at 4133,2657 under the god mode, a goblin warrior 76 of level 1 held two cells off, his 60 at the level 1 made on it; a probe at the twirl's quad `0x777185` reading the system's clock `+0x20A4`; frames by `tools/game/arts.py capture` at 12:00 and at 22:30, `opensacred-game` beside it at 22:30.
- The twirls were drawn at every frame from 1.535 s after the order, their clock then 1.82, to the probe's end at 6.0 s, their clock 7.16 to 7.18.
- By day the frames do not show them.
- At 22:30 a warm orange-brown brightening of the ground at his feet showed from 1.6 s, wide, smaller at 4.0 s with faint red rays, faint at 6.0 s and gone by 9.0 s; the hell disk's light lay over him from 3.2 s.
- At 2.0 and 2.8 s a dark-brown ring with a star in it lay on the ground some 1.5 cells from him toward the goblin, beside the goblin while the hell disk circled its head.
- The game's frames at 22:30 showed a warm brightening at his feet at 4.0 and 6.0 s, gone by 9.0 s; at 1.4 s a pale grey star on the ground at his feet, white by night, its hell disk drawn white in its rest pose in its first frame, where the original's showed the disk at his shins over a faint dark-brown star.

The claims it bears: docs/re/effects.md, "The casts' sights".

## The greed's stars in the first frames beside the game's

**Seen** 2026-12-03 for #4084 in the running original under the driver of #448 and in `opensacred-game` beside it: the Dwarf of level 1 making his 55 on himself.
- The original's frames: 10 to 40 gold pixels about his upper body.
- The game's: 130 to 250, its stars larger and down to his legs.

The claims it bears: docs/re/effects.md, "The Dwarf's greed".

## The greed's sparks probed

**Seen** 2026-12-04 for #4084 in the running original under the driver of #448: `load all-arts-dwarf` at 4133,2657 at 12:00 under the god mode, a goblin warrior beside him, `arts make 55` on himself; frames at 2.0, 2.8 and 4.0 s after the order at the zoom 1.
A second Frida session read after the particles' update `0x7BB660` the dead slots' count `+0x2080`, the vector `+0x68`, the clock, the position and the origin, and each particle that the billboards draw at `0x761F87`.
- The object 1155 came 1.17 s after the order; its vector held 100 slots, of which 12, 26, 41 and 45 lived at its clock's 0.12, 0.22, 0.32 and 0.43 s, and 45 or 46 from then on.
- Its position and its origin were one point, the neck, 37 to 42 units over the ground, the cell's height 0.
- Each particle's place relative to it: its `y` within −18 and +18 and its `z` within −35 and +5, from about 3 to 47 units over the ground; the sizes 1.1 to 5.3, the mean 3.0; each drawn twice, the gold at its size and the white at 0.4 of it, some 92 quads a frame.
- The frames: some 8 to 12 small four-pointed gold stars at once, each a bright core of 2 or 3 pixels in a star some 7 pixels across, from his head and shoulders down to his belt, none over his legs.

The claims it bears: docs/re/effects.md, "The Dwarf's greed".

## The greed's stars beside the game's

**Seen** 2026-12-04 for #4084 by `tools/game/arts.py capture` in the running original and in `opensacred-game` (its build of the same day): `load all-arts-dwarf` at 4133,2657 at 12:00, the zoom 1, `arts make 55` on himself, frames at 1.5, 2.0, 2.8 and 4.0 s after the order.
- The original's Dwarf stood turned from the camera, the game's toward it.
- Stars at once: 10, 9, 6 and 7 in the original against 12, 8, 9 and 10 in the game.
- The original's cores peaked near (236, 242, 197), the game's at 255 in every channel; the original's bright blobs covered 10 to 20 pixels, the game's 20 to 47, its large bright stars 2.5 to 3 times as many.
- The original's stars showed at his outline about his head and shoulders, the game's over his face, beard and chest.

The claims it bears: docs/re/effects.md, "The Dwarf's greed".

## The greed's stars in three facings

**Seen** 2026-12-04 for #4084 by `tools/game/arts.py capture --setup` in the running original and in `opensacred-game` of #4148, both at 1024 × 768 and the zoom 1, the game at the detail 2: `load all-arts-dwarf` at 12:00, a step of one cell, 2.5 s standing, then `arts make 55` on himself; frames at 1.5 to 4.3 s after the order.
A white core is a blob whose red and green are 235 or more and whose blue rose 70 or more over the frames' median.

| Step, cell, facing | The original | The game |
|---|---|---|
| `go +1,+1`, 4134,2658, the camera (eight frames each) | 16.6 white cores a frame, of 88 pixels; 278 gold pixels, some 65 his own lit colours; some 7 stars at once to the eye; the cores' places' standard deviation 11 pixels across, 27 up and down | 18.2, of 87 pixels; 308 gold pixels, some 65 his own; some 9 stars; 23 across, 23 up and down |
| `go +1,-1`, 4134,2656, the screen's right (eight frames) | 2.2; the stars about as many to the eye, dim gold with no white core | 18.5, bright |
| `go -1,+1`, 4132,2658, the screen's left | 29.4 | 23.0 |

The claims it bears: docs/re/effects.md, "The Dwarf's greed".

## The greed's draw probed in three facings

**Seen** 2026-12-04 for #4160 in the running original under the driver of #448, the setup of "The greed's stars in three facings", each facing from a fresh load; a second Frida session.
- `0x405C90`, `0x7BB830` and `0x761B00` traced over some 15 frames, turned right and turned left: in each frame five models were drawn before the greed's draw and its two passes of `0x761B00`, turned left a sixth after them.
- At each billboard's colour's write (`0x7622BD`: its colour, its particle's size and life, its ramp and two corners, some 50 quads a frame), turned right and turned left: the gold pass's colours averaged (173, 119, 13) and the white's (197, 197, 197), the sizes 3.1 and 3.3, the white quad's half side 0.4 of the gold's, the quads facing the camera alike.
- The level-up's 500 places (`0x7680E8`) and the greed's position (`0x7BB620`) in each facing: the neck 38 to 41 units over his feet; the box's centre, 15 below it, within 1.5 units across and 1.5 along the line of sight of the centroid of his figure's places in all three facings; his head's and beard's places 6.5 units before the neck whichever way he faced.
- The billboards' depth test turned off by turning `0x761B00`'s `0x643430(1, 1)`, at its return `0x761B5B`, into `(1, 0)`, eight frames of the same cast before and eight after: the white cores a frame 2.4 with the test and 1.6 without it turned right, 23.9 and 32.8 turned left, 13.5 and 15.1 facing the camera; without the test his stars over his figure pale yellow with no white core.
- At 4134,2656 the leaves of the crown of a tree of a later row showed over his figure, faded about him, the cores under them dimmed to some 200 of 255; the pixels a frame of 250 or more in every channel about him were 2 or 3 turned right, with the test and without it, against 54 and 101 turned left.

The claims it bears: docs/re/effects.md, "The Dwarf's greed".

## The flashes of the variants 0, 6 and 8

**Seen** 2026-11-22 for #3081 in the running original under the driver of #448: the Seraphim's new game, the view at its closest, `zoom 0.5`, frames at set times after a probe's record; the probes, the items worn and the counts are in docs/re/fight.md, "The poison", "The rare effects" and "The undead that rise again".
- The variant 6 at a poison's strike, on the hero and on a goblin warrior of the size 25: at 0.03 s small bright green glints all over the figure, which swelled and climbed; a green rim about the whole outline at 0.13 s, a halo about the upper body at 0.27 and 0.37 s, near white where the glows crowded, a green cloud over the head at 0.45 s, nothing at 0.53 s.
  The body hid the glows behind it and stood dark within its halo.
  Of the 12,000 pixels that the hero's halo turned greener at 0.37 s, 7,000 held a green of 250 or more, its top climbing 93 pixels in 0.42 s; the goblin's halo covered 5,900 pixels and climbed 40.
  At 00:00 the ground was dark and the halo as bright as at 12:00, 12,900 pixels with 6,800 of them whole.
- The variant 0 in the critical hit's red, (255, 32, 32): sparks over the goblin's whole figure from 0.03 s, red at their rim and yellow-white where they crowded, staying where they were made as the goblin was knocked aside.
  A bright heap on the ground at 0.6 s, up again about the figure's middle at 0.9 and 1.4 s, smaller, a few at the feet at 2.4 s and none at 3.2 s; the objects ended 3.4 and 3.5 s after their making.
- The variant 0 in 842's red, (240, 64, 64), at an alpha of 38 and of 25 of 255: over the hero's own figure, as bright as the critical hit's of a whole alpha, the same red rim and yellow-white middle; a flash at every strike, the sparks of one still falling as the next was made.
- The stun of 862's burning light: three bursts beside the goblin's head and shoulders at 0.05, 0.22 and 0.40 s, each a white ball as it was made, which scattered into small pale blue sparks, fell, and were gone 1.2 s after the stun.
- The variant 8 at three magic skeletons 48 that died their last death in one frame: pale blue-white flames taller than a skeleton from 0.5 to 1.0 s after the death, gone at 1.6 s, a black scorch left under each and no corpse.
- Not seen: 846's white flash, the variant 9, the glows of the effects 62 and 31, and a rider's second flash at its mount.

The claims it bears: docs/re/effects.md, "The generic system's flashes" and "The burning light and the holy conversion"; docs/re/fight.md, "The rare effects".

## The type 56's dash figures

**Seen** 2026-12-04 for #4133 in the running original under the driver of #448: `load all-arts-vampiress` at 4133,2657 at 12:00 under the god mode, a type 56 of level 10 made hostile 8 cells west by the driver's `spawn`, dashing at her (docs/re/ai.md, "The other marks"); frames at the zoom 1.
- The 24 figures of a dash of four ticks made one streak, which fell and spread into a pink sheet on the ground, gone by 2.6 to 3 s.
- Its lone sparks were round, some 15 pixels across, red at their rims with a white middle.

The claims it bears: docs/re/effects.md, "The generic system's flashes".

## The Vampiress's dash figures counted

**Seen** 2026-12-04 for #4148: the original's frames of the Vampiress's 1028 of #4126 (docs/re/arts.md, "The Vampiress's": `load all-arts-vampiress` at 4133,2657 at 12:00, a goblin warrior 76 of level 1 spawned hostile at −2,+2, recorded running free at 1024 × 768) beside `opensacred-game`'s by `tools/game/arts.py capture` at 12:00 in a release build of #4148 and its frames before #4148.
The same box over her three figures at 0.35, 0.5, 0.8, 1.2 and 1.6 s after the order; a white pixel one whose every channel is 220 or more.

| Frames | White pixels | Red pixels |
|---|---|---|
| The original's | 3,209, 2,462, 1,618, 1,062, 228 | 3,793 to 1,916 |
| The game's of #4148 | 3,320, 2,794, 2,019, 1,430, 269 | 4,749 to 3,157 |
| The game's before | 918, 618, 267, 128, 25 | 6,107 to 4,032 |

- The game's figures of #4148 were as broad as the original's to the eye; its frames of the Daemon's 60 and the Dwarf's 55 so captured showed no change to the eye beside the original's.

The claims it bears: docs/re/effects.md, "The generic system's flashes".

## The thorns' light on a goblin

**Seen** 2026-11-05 for #2106 in the running original under the driver of #448: a goblin standing in the Wood Elf's thorns (848), frames beside `opensacred-game`'s of the same day.
- The goblin's legs and an arm were lit green by the plant's light, about the vine before it.

The claims it bears: docs/re/effects.md, "The systems' Direct3D lights".

## The twirls' swirl measured

**Seen** 2026-12-05 for #4281 in the running original under the driver of #448 and in `opensacred-game` beside it: both at 4133,2660 at the zoom 0.5, 37 made, frames 1.7 to 3.0 s after the order.
- The light each frame adds against its frame at 0.9 s, laid back onto the ground by the health ring's ellipse and the hero's legs left out, gave the mean of `sin 2φ`, `φ` the angle from the radius about the hero to the light's gradient, weighted by the gradient's square.
- The mean was +0.03 to +0.10 in the original's four frames and −0.01 to −0.06 in the game's.
- `PARTICLE_TWIRL02` as stored gave −0.13 and flipped top to bottom +0.13; rings of ten twirls drawn at random angles and offsets as the system draws them gave −0.05 to −0.12 and +0.06 to +0.13.
- The grown ring's twirls overlap, so the measure is an estimate.

The claims it bears: docs/re/effects.md, "The turns about the upright and the quads' sides".

## The hell disk at a goblin's neck

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Daemon's 60 at the level 5 cast at a goblin.
- In both a whirling ring of lava at the goblin's neck in a bright orange glow, a curving trail of orange glows behind it.

The claims it bears: docs/re/effects.md, "The hell disk".

## The hell disk's shadow in #4090's frames

**Seen** 2026-12-03 for #4090 in the running original under the driver of #448: the Daemon of level 1, his 60 cast at a goblin two cells from him; frames at 2.0 and 2.8 s after the order.
- A dark-brown ring with a star in it lay on the ground some 1.5 cells from him toward the goblin: the disk's shadow, beside the goblin while the disk circled its head and under the disk on its way back.
- `opensacred-game`'s frames of the same day showed its disk striking the goblin at about 1.9 and 2.6 s after the order.

The claims it bears: docs/re/effects.md, "The hell disk".

## The hell disk's flight timed

**Seen** 2026-12-04 for #4090 in the running original under the driver of #448: `load all-arts-daemon` at 4133,2657 at 12:00 under the god mode, a goblin warrior 76 of level 1 spawned hostile at −2,+2, 124 units off, and left free, `arts make 60` on it; the objects' making `0x5FBA82`, the disk's flight `0x5A7DCD` and the strikes traced; frames by the wall clock; three runs.
- The casts' three objects 791 came at his place 0.03 to 0.05 s after the order, and the disk, the object 1005, at his place at 1.35 to 1.40 s.
- In one run the disk was 29 units from him at 1.47 s, 63 at 1.57 s, 104 at 1.68 s and at the goblin at 1.78 s, the goblin taking 27 at 1.54 s.
  It circled within some 20 units of the goblin, 21 to 40 units up, until its second strike killed it at 2.53 s, then flew back, 103 units from him at 2.64 s, 75 at 2.74, 46 at 2.85 and 16 at 2.97, and from 3.07 s stayed over him, some 111 units up from 3.19 s.
- In another run it struck at 1.59 and 2.59 s and was back over him by 3.27 s.
- The frames by day showed the disk just made at his shins at 1.4 s, a ring of lava in an orange glow over a faint dark-brown star on the ground.
  At 1.7, 2.0 and 2.4 s, while the disk circled the goblin's head, the dark-brown ring with a star in it lay on the ground beside the goblin toward him, where the goblin's own shadow falls.

The claims it bears: docs/re/effects.md, "The hell disk".

## The hell disk's ground beside the game's

**Seen** 2026-12-04 for #4090 by `tools/game/arts.py capture` of the Daemon's 60 in the running original and in `opensacred-game`: the save `all-arts-daemon` at 4133,2657 at 12:00 under the god mode, a goblin warrior 76 at −2,+2; the original's frames at 1.30 to 2.80 s after the order, the game's at 1.46 to 2.81 s at the details 2 and 1.
- In the original three things lay on the ground: the disk itself, flat at his shins as it was made and rising from there; its shadow, the three rings and the star dark and sharp to the pixel under the disk's place shifted by half its height, beside the goblin at 2.0 s and toward him at 2.8 s; and the style 22's twirls, a dim brown added that the day's frames did not show.
- In the game the same three: its disk flat at his feet in the lava's colours as it was made, rising from there, its shadow under it and the twirls.
- The game's first frame of a disk, or every frame while the game was paused then, drew its model white and in its rest pose, a pale grey star at his feet by day and a white one by night.
- At the game's highest detail its shadow was a soft dark blot wider than its rings' lines; at the medium detail it was as sharp as the original's.

The claims it bears: docs/re/effects.md, "The hell disk".

## The hell disk's speed probed

**Seen** 2026-12-05 for #4229 in the running original under the driver of #448: `load all-arts-daemon` at 4133,2657 at 12:00 under the god mode, `arts make 60` on a goblin warrior 76 held at −3,+3; `0x5A8543` probed at each of its moves.
- From its start its position went 247 to 250 frame units a second in three dimensions, and its world place 355 to 369 world units a second toward the goblin across the screen, part of its motion upward; then it circled the goblin's neck.

The claims it bears: docs/re/effects.md, "The hell disk".

## A creature's poison trap without its circle

**Seen** 2026-11-16 for #2746 in the running original under the driver of #448, beside `opensacred-game`: the Daemon's new game at the graveyard of his start (the sector about 55,38), where a creature of the type 34 throws its poison trap (1052) at the hero.
- The original's trap showed its green stain and smoke with no circle under them; the game's showed the turning circle too.

The claims it bears: docs/re/effects.md, "The traps' landings".

## The traps' landings' sizes measured

**Seen** 2026-12-03 for #4067 in the running original under the driver of #448, beside `opensacred-game`: the Dark Elf of level 1 with every art at level 1, at 4133,2657 at 12:00 under the god mode, a goblin warrior 76 of level 1 spawned hostile at −2,+2, each trap of level 1 made on it; frames at 1024 × 768 and the zoom 1 at fixed times after the order (1051 at 2.0 s, 1052 at 2.8 s).
- The pentagram's star of 1050 was 152 px across in both games.
- The confusion's circle was 232 × 114 px in the original and 367 × 193 px in the game; the poison's 188 × 100 px and 305 × 160 px: the game's about 1.6 times as wide.

The claims it bears: docs/re/effects.md, "The traps' landings".

## The traps' landings beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Dark Elf's traps 1050, 1051 and 1052 at the level 5 by goblins.
- In both the poison's green stain over its turning circle in green smoke, the confusion's turquoise rune circle with its small purple one, and the pentagram's bluish ring and star of sparks drawing themselves.

The claims it bears: docs/re/effects.md, "The traps' landings".

## The guard's fire's flight probed

**Seen** 2026-12-05 for #4229 in the running original under the driver of #448: `load all-arts-daemon` at 4133,2657 at 12:00 under the god mode, the Daemon taught the guard's spell 70 by `arts learn 70`, `arts make 70` on a goblin warrior 76 held some four cells off at 4129,2661; `0x5A8543` probed at each move.
- After its charge 1164's position went 4.17 frame units a frame of 16.7 ms, 250 a second in three dimensions, and its world place 6.0 to 6.4 world units a frame, about 375 a second across the screen (150 world units in 0.4 s), its height falling from 65 to 47.7 toward the goblin's neck.
- The Daemon taught 910's spell 50 made his fire, which charged at his hand, but its system stayed at the bone's place after the charge and never flew, its world place his own.

The claims it bears: docs/re/effects.md, "The homing fires".

## The Daemon's fire stopped at its charge's end

**Seen** 2026-12-08 for #4652 in the running original under the driver of #448: `load all-arts-daemon` (the Daemon at 352,1722 at 08:03) under the god mode, the spell 50 taught by `arts learn 50`, a goblin warrior 76 of level 1 spawned hostile and immortal at −4,+4 and held by the driver's `hold`, `arts make 50` on it four times, each with probes added to the last's.
- The probes: the charge's end (`0x7A6C31`), the homing flight's branch (`0x5A7DCD`, its target and flags), the target's stamp's test (`0x5A7E30`), the cell test before the step (`0x5A7DB1`), the hit (`0x5AF3AE`), the flight's two setters of the bit 2 (`0x5A8029`, `0x5A8495`), the first step's place (`0x5A848B`) and the run's stop (`0x7A6C55`).
- Each cast's charge ended and in the next frame the flight's branch ran once, its target the goblin, its flags `0x10001`, the stamp matching; it never ran again.
- The second cast: the run's stop came in that same frame, and neither the hit nor the cell test before the step was reached.
- The third: the stop's bit came from the setter after the step's cell test (`0x5A8495`), the object's `+0x48` 3; the other setter and the aim at the target (`0x5A7F25`) were not reached.
- The fourth: at the charge's end the system's origin was (−34292.9, 57997.9, 0) and its position (−30.1, −14.9, 41.0); its first step's position (−38.1, −12.5, 41.0) went to the place (−52, 28) for the cell test, and the stop came in that frame.

The claims it bears: docs/re/effects.md, "The homing fires" and "The Vampiress's casts"; docs/re/arts.md, "The creatures' own spells".

## The whirlwind and the fire bolt beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Mage's whirlwinds at her start; the fire bolt of the spell 52 taught to the Mage in the original, Sharifo's in the game.
- In both the whirlwinds' dark green dust about her and along their way, gone where a tree stopped them.
- The fire bolt's teal and white glow at the caster's hand and at its target, alike in size and colour.

The claims it bears: docs/re/effects.md, "The whirlwind and the fire bolt".

## The fire bolt taught to the Mage, not sent

**Seen** 2026-11-22 for #3443 in the running original under the driver of #448: the Mage taught the spell 52 by the driver at the levels 1 and 6, the spell selected and made by a right click on a goblin four cells away.
- The Mage turned to the goblin but sent no bolt, three times, where the spell 5 selected so was made at once.

The claims it bears: docs/re/effects.md, "The whirlwind and the fire bolt".

## The fire bolt stopped by the firs

**Seen** 2026-11-23 for #3492 in the running original under the driver of #448: at the Mage's start, the spell 52 taught by the driver, selected and made by a right click on a goblin with firs between them.
- The order sent the bolt: the glow at the caster's hand and the ball flying toward the firs, and the goblin struck by nothing.
- In the open the bolts struck.

The claims it bears: docs/re/effects.md, "The whirlwind and the fire bolt".

## The fire bolt's end probed

**Seen** 2026-12-08 for #4652 in the running original under the driver of #448: `load all-arts-mage` (the Mage at 3289,2503 at 08:18) under the god mode, the spell 52 taught by `arts learn 52`, a goblin warrior 76 of level 1 spawned hostile and immortal at +3,−3 in the open and held by the driver's `hold`, `arts make 52` on it; the bolt's run probed on its end's path (`0x7AAACC`, which only its word `+0x74` bit 2 reaches) and after its burst (`0x7AAB46`).
- The bolt struck the goblin, and in the frame of the strike the end's path ran once and its burst returned; neither ran again.

The claims it bears: docs/re/effects.md, "The whirlwind and the fire bolt".

## The ice splinters beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Mage's splinters of the level 5 cast at a goblin.
- In both a cluster of white icicles and pale rings, alike in size and colour, flying to the goblin, and their sparks at their end.

The claims it bears: docs/re/effects.md, "The ice splinters".

## The bubble beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Wood Elf's bubble of the level 5 cast at a goblin.
- In both an orange ball of vines and green leaves, alike in size, flying from her hand.
- The original's arrow struck the goblin before it reached the bubble; in the game her arrow burst it over a chasm, its green puff and the ring spreading on the chasm's floor.

The claims it bears: docs/re/effects.md, "The bubble".

## The bubble's shadow

**Seen** 2026-12-05 for #4220 and #4245 by `tools/game/arts.py` in the running original and in `opensacred-game`: the Wood Elf's all-arts save at 4133,2657 at 12:00 under the god mode, a goblin warrior 76 of level 1 spawned hostile and immortal at −2,+2, the art at its level 1 ordered on it, frames 0.2 to 6.0 s after the order.
- The original's bush laid its dark shadow on the ground beside it in every frame it stood.
- The game's at its highest detail showed none to be seen in any frame, its branches' shadow a faint haze; at the medium detail its branches' shadow lay sharp on the ground beside the bush.

The claims it bears: docs/re/effects.md, "The bubble".

## The soulcatcher and the souls beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Dark Elf's soulcatcher of the level 5, goblins killed by him under it.
- In both a gold vortex over his head, alike in its place, its colour and its spiral, the game's a little smaller.
- In both a goblin's figure in pale green sparks streaming up and to the Dark Elf, its sparks vanishing at his soulcatcher.

The claims it bears: docs/re/effects.md, "The soulcatcher" and "The souls".

## A goblin's soul traced with and without the soulcatcher

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448: goblins killed by the Dark Elf, the 780's start `0x76CD50` traced.
- A goblin killed without his soulcatcher started no 780, one killed with it one.

The claims it bears: docs/re/effects.md, "The soulcatcher".

## The spikes beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: Anducar's demon casting its rings at the Mage.
- In both a field of dark red spikes with glowing tips about the Mage, the game's a little shorter and thinner.
- In the game alone, the demon prince 250's fan, its smaller spikes' tips orange, along his line to the Mage.

The claims it bears: docs/re/effects.md, "The spikes".

## The Kernland's stargate beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Kernland's waypoint (2642, 3057, `OMO-1Wegpunkte_Kernland`).
- In both a window of a sector's map inside the stone arch, a violet and blue whirl about it, alike in size and colour.

The claims it bears: docs/re/effects.md, "The stargates".

## The stargate's states probed

**Seen** 2026-12-08 for #4652 in the running original under the driver of #448: `load all-arts-mage`, the hero put at 2645,3060 by `cell` and walked onto the Kernland's waypoint at 2642,3057, which ran its waypoint's function and made the gate; the switch's call at the head of the gate's draw (`0x7807A5`) probed with the state object's cached bits (`[ecx+4]`).
- At each of the window's draws the cached bits were `0x3E17`, the alpha test's `0x4000` not among them.

The claims it bears: docs/re/effects.md, "The stargates".

## The dwarves' magic beside the game's

**Seen** 2026-11-05 for #1092 in the running original under the driver of #448, beside `opensacred-game`: 4510, 915 in the dark elves' cave (70,14).
- In both the blue stars twinkling over the blue crystal lamps, alike in size, colour and count.

The claims it bears: docs/re/effects.md, "The dwarves' magic".

## The flamethrower's axis probed

**Seen** 2026-12-04 for #4098 in the running original under the driver of #448: the save `all-arts-dwarf` with the cannon 1700 worn, at 4133,2657 at 12:00 under the god mode, a goblin warrior 76 of level 1 spawned at −2,+2, straight along the models' frame's −x from him, `arts make 1085` on it; the system's run `0x7B35F0` probed each frame for its clock, its position and its matrix's rows; times from the order.
- Its first run came 1.29 s after the order, its position 42 to 44 units over the ground.
- The `x` row of its matrix, the axis along which each flame is born, pointed 7° from the goblin away from the viewer then, and swung on with the muzzle's bone as his clip ran: about 0° at 1.45 s, 32° toward the viewer at 1.92 s, 0° at 2.30 s, 48° away from the viewer at 2.80 s and 53° at 2.99 s, 0° at 3.65 s and 35° toward the viewer at 4.17 s.
  Its upward part was 0.05 to 0.12: a sweep of some 85° to and fro over about 2.2 s.
- The frames: at 2.0 s the stream ran straight at the goblin, at 2.8 s it bent up and away to the screen's upper left from a white-yellow blaze on the goblin.

The claims it bears: docs/re/effects.md, "The Dwarf's guns' fires".

## The burning light and the halo beside the game's

**Seen** 2026-11-06 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Seraphim's irritation (18) and conversion (19) on a goblin.
- In both the irritation's bursts of white and pale blue sparks about the goblin, and the conversion's white halo over its head, alike, the game's halo a little bluer.

The claims it bears: docs/re/effects.md, "The burning light and the holy conversion".

## The teleport's rings

**Seen** 2026-11-22 for #3443 in the running original under the driver of #448: the Mage taught the spell 1 by the driver, selected and made by a right click on the ground four cells away; frames at 1024 × 768.
- The two rings opened as arcs, closed into rings and rose into cylinders at the Mage's feet and at the arrival, white and blue.
- The stars were a few pixels each and the rings saturated to white where they crowded, so that no star's turn could be told.

The claims it bears: docs/re/effects.md, "The teleport".

## The teleport's two pillars

**Seen** 2026-12-03 for #4079 in the running original under the driver of #448: the Mage of level 1 with every art at level 1, at 4133,2657 at 12:00 under the god mode, a goblin warrior 76 of level 1 spawned hostile at −2,+2, `arts make 1` of level 1; frames at fixed times after the order.
- Two pillars stood after its jump at about 3.17 s after the order, the old one standing until between 4 and 6 s.

The claims it bears: docs/re/effects.md, "The teleport".

## The Vampiress's casts beside the game's

**Seen** 2026-11-06 for #1092 in the running original under the driver of #448, beside `opensacred-game`: the Vampiress's change (1022).
- In both her change's ribbons alike: chains of magenta glows with bright heads rising over her head and sweeping about her, turning orange, with golden stars among them.

The claims it bears: docs/re/effects.md, "The Vampiress's casts".

## The Vampiress's change at 2.8 s

**Seen** 2026-12-05 for #4222 by `tools/game/arts.py` in the running original and in `opensacred-game`: the Vampiress's all-arts save at 4133,2657 at 12:00 under the god mode, a goblin warrior 76 of level 1 spawned hostile and immortal at −2,+2, 1022 at its level 1 ordered on it, frames 0.2 to 6.0 s after the order.
- At 2.8 s the original's ring about her held a low smoke of grey-white and orange, her figure seen through it, and the game's a bright white glow standing over her whole figure.

The claims it bears: docs/re/effects.md, "The Vampiress's casts".

## The Vampiress's change every 0.2 s

**Seen** 2026-12-05 for #4249 in the running original under the driver of #448 and in `opensacred-game`: the setup of "The Vampiress's change at 2.8 s", frames every 0.2 s from 2.0 to 3.2 s and at 4.0 s after the order.
- The game's white disc stood over her figure at 2.6 and 2.8 s alone; the frames before and after them were alike in both, the ribbons among them.

The claims it bears: docs/re/effects.md, "The Vampiress's casts".
