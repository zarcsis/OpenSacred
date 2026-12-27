# The evidence of docs/re/cursor.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## Stargate hover and click on foot and mounted

**Seen** 2026-12-25 for #6362 under the driver (`--mute`, docs/03 §3.8) in a Seraphim's new game of the Ancaria campaign on bronze at Bellevue's portal `(3355, 2457)` (`god on`).

- Before unlocking the portal (no `FX_STARGATE` `802` spawned), moving the cursor over the dormant stone arch base at `(755, 507)` (cell `(3355, 2457)`) showed `mouse_action.tga` (the open hand) with no tooltip text.
- After unlocking the portal and spawning `FX_STARGATE` (`802`), moving the cursor over the active swirling vortex showed the default pointer `MOUSE_MAIN.TGA` with no tooltip or label.
- On foot beside the active portal, left-clicking the upper vortex at `(749, 420)` walked the hero to ground cell `(3353, 2455)` behind the arch and did not open `DEFAULT_BUSYDLG`.
- Mounted on spawned horse `1668` (`550`) beside the active portal, left-clicking the upper vortex at `(581, 290)` rode the horse straight onto `(3355, 2457)`, ran `WorkFunktion (11 "OMO-1Wegpunkte_Schoenblick", 1668, 0)`, and opened `DEFAULT_BUSYDLG` (mode 5).

The claims it bears: docs/re/cursor.md, "The stargates (`FX_STARGATE`, `FX_STARGATE_UW`)".

## Creature pick rectangles at 50,40

**Seen** 2026-11-19 for #2873 under the driver (docs/03 §3.8), with the Seraphim at 50,40 and the item maker's pick list probed (`0x63145B`):

- Her own rectangle measured 77 × 170 about her feet, a warrior 32 the same, a small spider 71 (of 20 and 20) 77 × 35, a big demon 94 (of 30 and 430) 115 × 430, type 52 (of 100 and 280) 384 × 280, and type 54 (of 40, 230 and lift 80) 153 × 230 from 266 above its feet to 36 above them; at zoom 2 the Seraphim measured 39 × 85 and the spider 39 × 35.
- With a hostile big demon 94 and a hostile small spider 71 spawned about the paused Seraphim at 50,40, the cursor picked nothing (0) over the demon's head or feet and picked the demon over its middle; the spider was picked 35 pixels beside its feet and not 45 beside them; over the Seraphim herself the chooser picked her own id.

The claims it bears: docs/re/cursor.md, "The chooser's tests, in order (`0x611E70`)".

## Cursor glow with Seraphim's 1071

**Seen** 2026-10-29 for #1461 under the driver (docs/03 §3.8), with the Seraphim's weapon art 1071 selected:

- No lookup of `MOUSE_MAGIC.TGA` occurred over a foe.
- No glow appeared over a goblin on the ground while the hero stood on the monastery's first floor; the soft white halo of about 6 pixels appeared over goblins outside on the hero's level, and disappeared once `arts use 1071` started its regeneration.

The claims it bears: docs/re/cursor.md, "The chooser's tests, in order (`0x611E70`)" and "The point, the size, the tint and the buttons".

## Unowned horse cursor for Seraphim and Dwarf

**Seen** 2026-11-21 for #2936 under the driver (docs/03 §3.8): a horse of no owner made beside the Seraphim showed `MOUSE_RIDE.TGA` and its description beside the cursor, and beside the Dwarf showed `MOUSE_CANTRIDE.TGA` (the horseshoe crossed) and the same description.

The claims it bears: docs/re/cursor.md, "The horses' looks".

## Chooser looks in Seraphim's new game

**Seen** 2026-10-27 for #1147 under the driver (docs/03 §3.8), in a Seraphim's new game (`god on`) with the chooser (`0x611E70`) probed and screenshots inspected:

- The chooser probe fired twice each frame.
- The arrow's tip, the sword's tip, and the hand's and speech bubble's top-left corners stood within a pixel of the probed cursor pixel.
- Holding the left mouse button over a foe left the cursor's pixels unchanged.

| Under the cursor | Look |
|---|---|
| the main menu, the floor | `MOUSE_MAIN`, its tip at the pixel |
| the novice of a dialogue | `MOUSE_DIALOG04` |
| a bow dropped with `item 1732` | `mouse_action`, the name beside it |
| a goblin warrior made hostile | `MOUSE_ATTACK`, the enemy's panel |
| the merchant of 50,40 (`+0x200` `0x2000`) | `MOUSE_TRADER` |
| a goblin, a bow worn (`wear 1732`) | `MOUSE_ATTACKA` |
| a goblin, a musket worn too (`wear 1849`) | `MOUSE_GUN` |
| a chest, the merchant's open door | `mouse_action` |
| the bottom panel | nothing chosen |
| the world map's top edge, its pin | `MOUSE_DIRN`, `MOUSE_PUSHPIN` |

The claims it bears: docs/re/cursor.md, "Where the cursor comes from", "The chooser's tests, in order (`0x611E70`)", "The point, the size, the tint and the buttons" and "The foe's panel".

## Ground item name label colour and width

**Seen** 2026-11-02 for #1777 under the driver (docs/03 §3.8): hovering a lying set piece showed its name in green beside the hand cursor, and a helm's name of 21 characters measured 162 pixels wide.

The claims it bears: docs/re/cursor.md, "The chooser's tests, in order (`0x611E70`)".

## Hover highlight pulse and ambient share

**Seen** 2026-10-29 for #1460 and #3692 under the driver (docs/03 §3.8):

- On three frames of the chest by the chapel at the Seraphim's start under the hand cursor, the chest's shaded side took 0.64, 0.92 and 0.91 of its unhighlighted pixel values.
- Reading the ambient share at `0x631C24` gave 0.3 for the Seraphim at noon.

The claims it bears: docs/re/cursor.md, "The point, the size, the tint and the buttons".

## Foe panel frames for goblin warrior, champion and boss

**Seen** 2026-10-29 for #1459 under the driver (docs/03 §3.8): screenshots of the foe panel over a level-5 goblin warrior, its champion and its boss showed white, light blue (`0x87CEFA`) and yellow (`0xF2FA6C`) text, the shaded health bar, the resistance icons at y 624 and the 1-pixel grey border lines.

The claims it bears: docs/re/cursor.md, "The foe's panel".

## Dark Elf cave mouth treppe.bin cursor

**Seen** 2026-11-10 for #2508 under the driver (docs/03 §3.8): at the Dark Elf's cave mouth at `(3431, 2697)`, `mouse_action.tga` showed over its two `bin/treppe.bin` cells alone.

The claims it bears: docs/re/cursor.md, "The chooser's tests, in order (`0x611E70`)".

## World map edge arrow tip alignment

**Seen** for #2933 under the driver (docs/03 §3.8): on the world map's north, east, south-east and west edges, each edge arrow (`MOUSE_DIRN`, `MOUSE_DIRE`, `MOUSE_DIRSE`, `MOUSE_DIRW`) stood with its tip at the pointer pixel.

The claims it bears: docs/re/cursor.md, "The point, the size, the tint and the buttons".
