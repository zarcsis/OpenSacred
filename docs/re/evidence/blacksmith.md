# The evidence of docs/re/blacksmith.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The smith's window and socket work at 50,44

**Seen** 2026-11-01 for #1067 and #1662 in the running original under the driver (#448, docs/03 §3.8), at the smith of 50,44 (creature 464, type 688, level 4, tier 0), the Seraphim at level 1.

- Opening the window showed it at (0, 0), 640 × 352, with its grid at the left (image 169, 96 × 160), the smith's portrait and the three round buttons at the right, and neither the sockets nor the work's button shown while the grid was empty.
- The title `UI_BLACKSMITH_MAKE` drew its letters from y 37 to 53.
- Placing a dagger of two sockets in the grid showed its sockets' frames and the arrow between them, with the work's button dark.
- Putting button 0's upgrade into the first socket lit the work's button and showed the price 2,744 under it, which the work took from the hero's gold exactly.
- After the work, the socket showed filled and the work's button was dark again.

The claims it bears: docs/re/blacksmith.md, "The window (`cUI_Blacksmith`)".

## Frame thread x87 control word for blacksmith price

**Seen** 2026-11-21 for #2844 in the running original under the driver (docs/03 §3.8), using `exec fpu`.

- The window's draw (`0x6A33A0`, each frame) and its input (`0x6A4380`, on a click into it), which call the price calculation, ran on the frame's thread, whose x87 control word read `0x027F` (53 bits).

The claims it bears: docs/re/blacksmith.md, "The price (`0x6A2B20`)".

## Blacksmith window sounds and grid refusal at 50,44

**Seen** 2026-11-03 for #1821 in the running original under the driver (docs/03 §3.8), muted, `playSFX` traced, the Seraphim at the smith of 50,44.

- Showing the window by clicking the smith played the inventory's four sounds (7112, 7000, 7000, 7112), then the smith's show's event `0x32` selecting the items page (7112), then the smith's 7108, all in one frame; three runs matched alike.
- Doing the work of an upgrade waiting for the one socket of a sword played the gold's 7100 (`0x57FD80`, docs/re/sound.md) and the smith's 7108.
- Silent actions: placing an item into the grid and taking it out onto the cursor, clicking an upgrade's button, clicking a second button with an upgrade held, clicking on the window's ground to drop it, placing an upgrade into an empty socket, and clicking on the filled socket.
- The grid refused the Seraphim a bow (1732) and her wings (2149), tinting the grid and the equipment's slots red as she held them, and took her sword (7901), matching query `0xE` because the bow and the wings have no sockets and the sword has one.

The claims it bears: docs/re/blacksmith.md, "Who opens it" and "The work".

## Dwarf smithing button, tooltip and window at level 1 with skill 33 at 5

**Seen** 2026-11-03 for #1820 in the running original under the driver (docs/03 §3.8), a Dwarf at level 1 given skill 33 at 5 (`skills learn 33 5`, #1925).

- In the equipment window, the smithing button appeared darker while the smith's window was shown.
- Resting on the button showed its tooltip with lines 2, 20 and 1.19 at skill 5, its panel centred 48 along and 16 above the control's corner.
- Left-clicking the button opened the smith's window with the Dwarf's own portrait and his third button's picture 1606.
- A second press hid the smith's window while leaving the inventory open.

The claims it bears: docs/re/blacksmith.md, "The Dwarf's smithing".

## Blacksmith tooltips and waiting lines at 50,44

**Seen** 2026-11-03 for #1821 in the running original under the driver (docs/03 §3.8), the Seraphim at level 1 at the smith of 50,44, with a sword of one socket in the grid and button 0's upgrade waiting for it.

- Hovering upgrade 8000 showed an empty first line, then its level, its `A`, the level it asks and its two bonuses, because no text for its type's number exists in `global.res`.
- Hovering the grid's item with the pointer in cell (1, 2) showed its tooltip at (96, 144).
- The waiting upgrade's lines appeared beside the grid as five lines, 20 pixels apart, with their letters starting from y 66.

The claims it bears: docs/re/blacksmith.md, "The window (`cUI_Blacksmith`)".
