# The evidence of docs/re/saves.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The quest bits: new games after another, and an import

**Seen** 2026-12-08 for #4592 under the driver of #448, in one run of the program.
The games, each left by the menu over the game to the main menu:
1. the Seraphim's new game on bronze, the scripts' function `malorka_belohnung`, which sets the quest bit 6, run by the driver's `script`;
2. the Gladiator's new game on bronze, the same function run again;
3. the Dwarf's new game on bronze;
4. the Ancaria campaign's import of the shipped Dwarf, `save/hero06.pax`, by the choice's Import, on bronze.

Traced: the statistics' tick (`0x424A60`, the statistics `0xAA5598`) with their first two dwords of the quest bits (`+0x5724`, `+0x5738`), the time played (`+0x56F8`, `+0x56FC`, `+0x5700`) and the survival counter (`+0x570C`); their clear (`0x423E60`); the hero file's loader (`0x61D0F0`); the local client's test (`0x606AF8`) and the copy of the section `0xCE` past it (`0x606B11`).

- The Seraphim's game: the bits 0 at its start, `0x40` once the function ran, the time played 2 minutes and 17.8 s at its last tick traced.
- The game's log told the statistics' manager destroyed as each game was left, and made again as each next game started, before its engine.
- The Gladiator's game: its first tick read the bits 0 and the time played 0, 0 and 0; the function set `0x40` again.
- The Dwarf's game: the clear ran as it started, before its engine; its first tick read the bits 0 and the time played 0.
- The import: the clear ran as it started; the engine's constructor called the loader with `Save\Hero06.pax` and the player 1 (its return `0x60BE91`); the test compared 1 with 1 and the copy ran.
  Its first tick read the bits 0, the time played 0 hours, 46 minutes and 37 ms, and the survival counter 2,000 ms.

The claims it bears: docs/re/saves.md, "The hero's quest bits"; docs/re/underworld.md, "What the hero's file carries".
