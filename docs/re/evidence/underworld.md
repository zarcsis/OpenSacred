# The evidence of docs/re/underworld.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## Export, delete and Underworld choice on pedestals

**Seen** 2026-11-08 and 2026-11-11 for #1675, #2552 and #2554 in the original `Sacred.exe` (GOG 2.28) under its driver (docs/03 §3.8), in a 1024 × 768 window.

- Exporting a new Ancaria game's level-1 Seraphim from the menu over a game into slot 0 wrote `save/Hero00.pax` (19,094 bytes, mixed-case filename against the installation's lowercase `save/hero06.pax` and `save/hero07.pax`).
- Export mode showed the pedestals with saved and free slots (`UI_SAVE_EMPTY`), a local-export title (`UI_CHAR_EXPORT_LOKAL`), Back, and Export (`UI_EXPORT`, greyed until a pedestal was chosen); any pedestal could be chosen, clicking a free pedestal's `<empty>` word selected it as its window did, and figures idled on.
- A chosen pedestal in export mode showed neither the name field nor the difficulty bar, and the water had no reflection.
- On the pedestals, slot 0 stood at the front left (where the Ancaria campaign's Gladiator stands, holding the exported Seraphim), slot 1 behind it, slot 6 at the middle right (holding the shipped Dwarf, where the Dark Elf stands), and slot 7 at the front right (holding the shipped Daemon, where the Vampiress stands); figures stood dark until hovered or chosen, wearing their summary equipment.
- Exporting onto a taken pedestal opened `UI_MSG_OVERWRITE_CHAR` with OK and Cancel: OK overwrote the slot and returned to export mode with the new hero on its pedestal, while Cancel returned to export mode writing nothing.
- Deleting a hero freed its pedestal, left that pedestal chosen with its `<empty>` label yellow (`0xFFFFFF80`), and kept the deleted hero's name, difficulty bar, and lit Start Game in the panel until another pedestal was chosen (seen in both Ancaria Import and the Underworld choice).
- In the Underworld campaign's choice, no Import or toggle button showed; clicking a free pedestal did nothing; clicking the exported level-1 Seraphim showed the red level-25 title (`UI_ADDON_MINREQ`) and chose nothing with Start Game greyed; the shipped level-29 Dwarf and Daemon and an exported level-25 Seraphim were selectable and each offered bronze and silver.
- In the Ancaria campaign's choice, Import enabled while `save/` held a hero, switched to the saved heroes on the pedestals where any level (including the level-1 Seraphim) could be chosen, and Back returned to the classes.

The claims it bears: docs/re/underworld.md, "The eight slots", "The pedestals", "When the original writes one", "Import and Delete" and "The choice".

## Shipped Dwarf start in the Underworld campaign

**Seen** 2026-11-08 and 2026-11-09 for #1675, #2360, #2362 and #2370 in the original `Sacred.exe` (GOG 2.28) under its driver (docs/03 §3.8): the shipped Dwarf (`save/hero06.pax`, slot 6) started in the Underworld campaign.

- The game's log recorded `cCommand_armaPlay` with `0x80070000` (slot 6).
- The Dwarf stood on cell `(6265, 3864)` in sector `(97, 60)` on the ground with his home set there; three cells west stood a peaceful creature of type 224 (dialogue 618, with a new-quest icon above it) and a type 271 beside it.
- Start script quests `7609` and `7625` were set up in order after the shared Underworld start quests, and the log book opened empty (no quests taken yet).
- The clock read `08:02`, and neither the new-game first window nor the tutorial opened.
- The loaded Dwarf matched `save/hero06.pax`: level 29, 1,800,000 experience, 977,384 gold, full health, attributes, skills and skill points, combat arts (weapon arts 1080, 1082, 1085 and 1087 in the bar's art slots with 1082 selected), attack `240`, defence `179`, and all 52 items keeping their object ids (15 worn, 33 in the backpack grid, a healing potion in the belt, and the weapon sets).

The claims it bears: docs/re/underworld.md, "`IMPORT_DO` (`0x70DC20`)", "The engine's start", "What the start script sets" and "What the hero's file carries".
