# The evidence of docs/re/sets.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## Set 46's teleport at a champion, a boss and an ogre

**Seen** 2026-12-09 for #4859 under the driver of #448, in two runs, the second with its sounds playing muted (`--mute`):
- the setup: a Mage's new game on bronze under the god mode, the spell 1 learnt to the level 3 (`arts learn 1 3`), the hero put at 4133,2657 at 12:00 with the clock stopped;
  goblin warriors 76 of level 5 made peaceful about him, plain ones at +6,0 and 0,−6, a boss at −6,0 (−4,+2 in the second run) and a champion at −4,+5, and an ogre 39 of level 5, a big type, at −5,−5 (−7,−5);
  each order by the driver's `arts make 1 ID`, the regenerations ended by `arts ready` before it;
- the probes: `0x5225F5`, past the act's start of the regeneration; `0x522742`, the teleport's case; `0x52278F` with the creature's `+0x4F0` (the stats' `+0x148`) and the order's target; `0x5227C5` with the target's `+0x1F4`, `+0x2B8`, type and id;
  `0x5227F9`, the admitted creature's run; `0x522812`, the steps; `0x522CC1`, the act's end; in the second run `playSFX` (`0x693510`) with its arguments;
- without the set (`+0x4F0` 0), the order at the boss in the first run and at the champion in the second: the act went from `0x52278F` to `0x522812` and `0x522CC1`, and the hero landed beside the target (4127,2657 and 4129,2661), which moved a cell or two aside;
  the frames showed the teleport's sights at his old place and at his new;
- the five pieces 7664 to 7668 put on by the driver's `wear` (the slots 0, 5, 1, 2 and 16): `+0x4F0` read `0x1` at every act after;
- at the champion (the low byte of `+0x2B8` `0x40`) twice, at the boss (`+0x1F4` `0x80000`) twice and at the ogre (neither) once: the act went from `0x52278F` to `0x5227C5` and `0x522CC1` in the same frame, reaching neither `0x5227F9` nor `0x522812`;
  the hero and the target kept their cells, read before the order and some 5 s after, and the target its AI's and action's states;
- the frames from about 0.7 to 4.7 s after the orders of the first run showed the hero's cast, its clip and the ring at his feet, and no sight of the teleport anywhere;
- the hero's spell 1 had 19.3 to 19.5 s of its 20 s to run some 0.6 s after the order, and 10.4 to 14.4 s some 4 to 6.5 s after; his fireball (5) 4.3 to 4.5 s of its 5 s;
- the sounds: `playSFX` of 2023 at the hero 0.2 s before the act, at the refused order at the boss as at a teleport to a point of the ground clicked with the right button; in the next 5 s nothing else of the hero's or of the act's, the town's voices and ambience alone;
- at the plain goblins (`+0x2B8`'s low byte 0, `+0x1F4` 0): the act went from `0x52278F` to `0x5227C5` and `0x5227F9`, then ran again in the same frame (`0x5225F5`, `0x522742`, `0x522812`, `0x522CC1` twice);
  the goblin at 0,−6 landed at 4133,2640 and the one at +6,0 at 4151,2657, 17 and 18 cells from the hero, who did not move, the teleport's sight showing at the goblin; neither goblin held a combat art.

The claims it bears: docs/re/sets.md, "Set 46's teleport".
