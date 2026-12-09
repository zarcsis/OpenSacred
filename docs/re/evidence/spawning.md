# The evidence of docs/re/spawning.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## A fill's undead and wounded at a sector's exit

**Seen** 2026-12-09 for #4834 under the driver of #448 (a Seraphim's new game on bronze, `god on`):
- the probes: at the sector exit's tests of a fill's creature, each with the creature (`EBP`), the health `0x495848` (`EAX`), the class 5 `0x49586D` (`AL`) and the keep `0x495884`;
  at `FillSector`'s tests of the area, `0x47CD11` (`AX` and the sector's `+0x59C`) and `0x47CD51` (`AX` and `CX`, the area last filled);
- the hero put by the driver's `sector` into 54,48, then 55,48, whose 3 × 3 (54 to 56 by 47 to 49) are all of the area 18; 55,48's fill held five skeleton warriors 32 of the levels 16 and 17, an orc champion 37 and eight crows 513, each marked a fill's;
- at the first coming into 54,48 the fills' tests of the area read 18 against the start's 1, then 15 against 18 (53,49, the one sector of the area 15 about 54,48) and 18 against 15;
- set by the driver's `heal --to` in 55,48: a skeleton to 200 of 485, the orc to 600 of 1,343, three crows to 50 of 107, 2 of 108 and 1 of 108; the other skeletons and crows whole;
- the hero then put into 59,48, its 3 × 3 (58 to 60 by 47 to 49) of the area 18, whose fills read 18 against 18;
- at 55,48's exit the five skeletons, the one at 200 among them, passed the test of the health and were refused at the class's (`AL` 1); the crow at 1 was refused at the health's; the crows at 2 and 50, the four whole crows and the orc, then 2 cells over into 55,49, passed both and were kept;
- back in 55,48 17 s later: seven sectors of the 3 × 3 read a kept time, the real clock of their exit, and the area 18 at `0x47CD11`, three records each, and made no fill; four other records, of the sectors that had kept no time, went on to fill (18 against 18 at `0x47CD51`);
- 55,48 came back with its seven kept crows, six on their cells and one walking a few cells off, and the orc on its cell, new objects marked a fill's, each at its level and rank and at its most health (the crows at 50 and 2 back at 107 and 108, the orc at 1,343); no crow at 1, and no skeleton within 60 cells of the hero.

The claims it bears: docs/re/spawning.md, "The sectors' functions".
