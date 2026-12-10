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

## `CreateNPC`'s items at the items' level 0

**Seen** 2026-12-10 for #4892 under the driver of #448 (two Seraphim's new games on bronze, the hero raised to level 20 by the driver's `level`, `god on`):
- the traces: `0x47F8E0` with its type, the hero's level and the items' level, and its return; `0x5C7FA0` with its arguments and its return; the item maker `0x5D5080` with its level, key, type and fourth argument;
  the probes of `sdk_CREATENPC`'s block of the third item, `0x484B0E` (its id), `0x484B49` (its object), `0x484B53` (the creature's id), `0x484B9B` (before the maker) and `0x484BFF` (the equipping), and in the second game's golems the rules' search, `0x47F982` (the vector's ends) and `0x47FA72` (a rule found);
- the driver's `script Kopfgeldauswahl`, 56 times at the start (50,39) in the first game and 40 times in the second, which made each of the 21 bounty targets once in the first and 20 of them in the second; `script grab_uw_149`, the hell golem 204 made at the hero, once at the start and 15 times in 10,25, whose `Enter` names 204 in a rule of the pool 203 at 23 %;
- every call of `0x47F8E0` from `CreateNPC` passed the hero's level 20 and the items' level 0;
- the general maker's choices, 12 in the first game and 19 in the second: the category 5 of the kinds 1, 2, 5, 7 and 12 at the level 0, the third argument 0, and after each kind 1 the category 13 of any kind, the third argument 100; each returned no type, and the chooser's log line named lists of 1,199 weapons and 168 shields;
- the thief 307 drew the bow (7) in the first game and the kind 5 in the second, found none, and its worn piece, 3830 and then 3828, was made at the level 0 with the key 0 and made no more;
  in the second game the third item's block read the piece's object and the creature's id 1372 and reached the equipping without reaching the maker;
- at the start the golem took no item and asked no choice; in 10,25 the rules' vector held six rules, and one golem of 15 took a first item, the guards' weapon 3656, made at the level 0 with the key 0 and then at the level 1, its marker level as a boss, with the key 2.

The claims it bears: docs/re/spawning.md, "`MakeGroup`".
