# The world map (`UI_WND_MEGAMAP`, `cUI_Megamap`)

Status: **confirmed** by code in GOG `Sacred.exe` 2.28 unless marked otherwise.
"Measured" means compared pixel by pixel against frames of the running original at 1024 × 768.
All places are pixels of the 1024 × 768 screen; "image N" is the entry N of the interface's images' table at `0x9ECEB0` (docs/02 §11, docs/re/interface.md); a "map pixel" is the map's own (0 to 2,047 across, 0 to 2,815 down) before its scroll is taken off.
Implemented in `opensacred-data` (`tables`), `opensacred-game` (`explored`, `lens_creatures`, `minimap`, `overview`, `place_names`, `regions`, `world_map`) and `opensacred-rules` (`explored`, `fight/items`, `quests`, `regions`, `set_bonuses`) (generated from the code's citations of this note).

## The window

- `cUI_Manager_createGameWindows` (`0x759AF0`, at `0x759CCF`) makes it, its class's vtable `0x896714`, its constructor `0x6C7540`, over the whole screen; its methods: the show and hide `0x6C7BB0`, the render `0x6C9F60`, the input `0x6C8140`, the init `0x6CB530`; `0x6C7800` and `0x6CBBB0` destroy it.
- The map is 2,048 × 2,816 (`+0xC0160`, `+0xC0162`), 88 pictures of 256 × 256 in 11 rows of 8 (`0x6CB530`): rows 0 to 2 `ui_worldMapUW<row><column>.TGA`, the Underworld, and rows 3 to 10 `ui_worldMapX<row − 3><column>.TGA`, Ancaria.
- Its children (`0x6CB530`): the ornament under the buttons, images 228 at (432, 685) and 229 at (512, 685), each 80 × 65 (`GUI_main_07`, the left half with the pin's button and the right with the close button).
  The pin's button (230, its other image 231) stands at (432, 685) with the tooltip `UI_TOOLTIP_MAP1` and the close button (232 and 233) at (558, 685) with `UI_TOOLTIP_MAP2`, 34 × 34; the bar where the edges do not scroll runs from 32 left of the ornament to 32 right of it, (400, 685) 224 × 65.
- Its frame (`0x725870`, the style 1, about (48, 48) 928 × 672, images 310 to 321 of `GUI_main_12`, **measured** to the pixel): the corners 318 to 321 stand outside the rectangle's corners.
  The top edge 311 runs along it from its left, the edge's width apart, its count the rectangle's width over it, 44 above it, and the bottom edge 313 at 12 below it; the left edge 310 runs down its left, 41 left of it, its count the height and the corner's over the edge's height, less 1, and the right edge 312 at 15 right of it.
- The show (`0x6C7BB0`): the cursor's item is put aside, the inventory and the quest book hidden, the taskbar's `UI_TB_MAP` pressed, and a single player's game paused (`0x6413E0(1)`, `0x641720(1)`).
  The hero's world point is projected into the scroll so that it stands at the screen's middle (**measured**: the scroll whole pixels, the map's pictures 1 pixel left at its fraction); the hide gives the item back, ends the pin's mode and goes on.
- The keys (`cUI_Manager_receiveEvent`, `0x757840`): M shows it, unless another of the manager's windows or a dialogue shows, and hides it; the other letters do nothing while it shows; Esc closes it before the quest book (`cUI_Manager::handleEsc`, `0x7572C0`).

## Its projection (`0x6CB3B0`)

- A world point goes to the iso plane (`0x622620`: sx = (x − y) · 48 / 53.66563, sy = (x + y) · 24 / 53.66563, the globals `0xAD7790` to `0xAD77A4` written once by the C runtime's static initialisers; `0x622660` the inverse), then to the map pixel (sx · 0.007446 + 1018.74994, sy · 0.014914 − 186.94739).
- In cells (cx, cy) the map pixel is ((cx − cy) · 0.35741 + 1018.75, (cx + cy) · 0.35794 − 186.95): a view from above turned by 45°, about the same scale on both diagonals.

## The render (`0x6C9F60`)

1. The scroll: outside the pin's mode, the pointer within a pixel of the screen's edge (x below 1 or above 1022, y below 1 or above 766) and off the bar scrolls the map 4 pixels a frame toward each edge it is at, with the edge's cursor (`0x6C7920`: `MOUSE_DIRNW` …, docs/re/cursor.md); the right button held drags it by the pointer's motion; the scroll held within (0, 0) and (1,024, 2,048).
2. The 88 pictures (`0x6C9C60`), each at its place less the scroll; `ui_worldMapShadow.tga` is loaded but never bound: the map has no fog.
3. The places' names, the people's icons and the 13 portals (`0x6C8A40`), the frontier of the land walked (`0x6C8800`) and the pacified areas (`0x6C9330`), below.
4. The hero (`0x6C9520`): the active player's hero projected each frame, drawn as a white cross, the diagonals of a 22-pixel square about its map pixel less the scroll (a line list of two lines); in a network game the party's heroes as the image 121 too.
5. The pin (the marker 3's first value, the player's pin of the marker 2), below.
6. The quests' icons (`0x6C9A60`), each entry of the log at its compass's cell (`0x497540`: its `+0x18` and `+0x1C`, the cell the compass resolved, (cell + 0.5) · 53.66563 the world point): image 138 (22 × 18) for a main quest, 139 (14 × 11) for another, each a square of 2 · ⌊w / 3⌋ (14 and 8) about its map pixel less the scroll.
   They are coloured by the entry's state (`0x4972E0`): running `0xFFFFFF80` for a main quest and `0xFF006CFF` for another, 100 `0xFF00FF00`, 101 and any other `0xFFFF0000`.
   The titles (`+0x24`) of the icons whose 16 × 16 box holds the pointer are gathered into a tooltip, in the font 2 at the pointer's right, 34 along (or at its left where it would pass the screen's edge), over grey `0x7F7F7F7F` (**seen**: the first quest's title so at the start, docs/re/evidence/maps.md, "World map quest tooltip at the Seraphim's start").
   An entry without a compass has the cell (0, 0), above the map.
7. The lens about the pointer (`0x6CCBD0`), below.
8. The black edge: quads from black at the screen's edge to clear 70 pixels in.
9. The ornament, the buttons and their tooltips.

## The input (`0x6C8140`)

- The window's two buttons take an event first; a left press on the close button hides it as M does.
- A left press off the bar, outside the pin's mode, shows the lens, and its release hides it; the pin's button, the pin's mode and the pin's place and removal are under "The pin" below.
- No wheel and no zoom: the map's scale is fixed, the lens its only magnification.
- Alt and a left press, under the debug toggle `0x182EE38` bit `0x2000000`, teleport the hero to the point's cell and close the map (a developer's).

## The places, the people, the portals, the frontier and the pacified areas

- `SetMapIcon` (97, `0x4A81F0`) takes a text and up to four numbers, a cell and two more, and appends an entry of `0x18` bytes to the script manager's vector `+0x430` (`0x499F80`, no test of repeats): with a text and four numbers the third and the fourth bytes go at `+0x10` and `+0x11` and the text at `+0x14`; else the third's low byte, a kind, and no text.
  The start scripts hold both: 51 with a text, the places' names, and 318 with a kind of 1 to 4, the lens's places (`0x49A230`: 1 the image 125, 2 the image 126, 3 and 4 the images 139 and 138 in green, drawn only where the text is 0 or −1, so that the lens writes no name).
- The places' names (`0x6C8A40`, the entries with a text, `0x49A150`), each whose sector has been seen (`+0x30` bit `0x400`): the font 3 (vtable `0x892268`) writes the text with the flags `0x820` in the rectangle of the place's map pixel less the scroll, 256 × 16, white:
  - the flag `0x20` lays the glyphs on an arc: the third number is a curvature R, the inner radius `5120 / |R|`, the glyphs from it to it plus their height, 0.01 rad of the arc a pixel of the text's width, and the text's middle at the fourth number, an angle in degrees.
    For R > 0 the arc's centre lies at (x, y − r), the text under it, a positive angle counter-clockwise; for R < 0 the centre lies at (x, y + r), the text over it, a positive angle clockwise (**measured**: a place by the monastery's middle and tilt as computed).
  - the flag `0x800` fills the letters with `ui_worldMapFontBg.tga` (stage 0 the texture times the vertex colour, stage 1 the alpha times the glyph's), its coordinates the map pixel over 512, wrapped.
    It lays black ink whose opacity is the texture's alpha, clouds from 34 to 204, times the glyph's coverage, nothing behind the letters (**measured**: the letters' cores within 0.04 of the texture's alpha).
- The people's icons (`0x49A350`): the vector `+0x388` of entries of 16 bytes (the area, the cell, the kind), which `0x46F9B0` fills from `bin/merc.bin`'s 117 records as the engine is made and as a game loads, each with its cell's sector's area.
  `sdk_DIALOG_APPLY` appends one more as a `SetNPCState` makes a creature a trader (its flags `0x10` the smith's, 4 the trader's, 8 the combat master's, `0x20` the horse trader's; `+0x200` bits `0x1000`, `0x2000`, `0x4000`, `0x4000000`), its cell taken from the creature's x for both coordinates (a defect), repeated at each apply until the next load drops it.
  The map draws those whose area is initialised (the areas' table's `+8` bit 0) as a white quad of 32 × 32 about the cell's map pixel holding the whole 64 × 64 cursor picture of its kind (0 `MOUSE_TRADER`, 1 `MOUSE_BLACKSMITH`, 2 `MOUSE_COMBO`, 3 `mouse_horsetrader`), so the picture at half its size; the horse trader's picture holds a bag beside its horseshoe.
  In a game of one player an area is initialised once a walk has first marked a sector of it seen (`+0x30` bit `0x400`, below) and run its `Init`, the new game's walk about the default view's sector 33,39 among them, whose 3 × 3 is of the areas 24 and 6 (docs/re/spawning.md, "The sectors' functions"); a save keeps the flags with the areas' table (docs/re/saves.md, "The file").
  **Seen** at a new game's start, the map opened before a step (docs/re/evidence/maps.md, "The people at a new game's start"): the Seraphim's areas 1, 6 and 24 flagged and 12 icons drawn, the area 1's 5 about the monastery and the area 6's 7 in the walled town far to the north-west.
  The Daemon's areas 0, 6, 24 and 59 flagged, and the same 7 drawn with the area 59's one, which lies below the map's pictures.
- The 13 Ancaria portals (`0x6C8A40`): `cUI_Megamap::receiveEvent` (`0x6C8140`) has no click handler for portal icons and no portal mode, so the layer is purely visual.
  Switch `0x6C92C0` holds all 28 `EE_USEPORTAL` cases (docs/re/netscript.md, "Quick-travel portals (`Teleporter`, `EE_USEPORTAL`)"), yet the loop check at `0x6C923D` stops at `i < 13`, so Underworld portals `14..20` are never drawn on `UI_WND_MEGAMAP` (**seen**, docs/re/evidence/maps.md, "Portal icons on the world map and detailed maps").
  Each Ancaria portal `0..12` is shown whenever its sector exists, is not hidden (`0x6238C0`: `+0x2E` bit 2 clear, or inside columns 2–11 of rows 26–33 or columns 40–47 of rows 1–8), and has been visited (`+0x30` bit `0x1000`), completely ignoring hero `+0x578`.
  None of the 13 sectors is hidden in `sectors.keyx` (`+0x1CC` bit 2 clear, **confirmed** by data).
  Visited locked portals draw the same `UI_MAP_TELEPORTER` icon (image 125 at `0x9EF7B4`, `GUI_main_01.TGA` `(97, 89, 127, 120)`, in a 32 × 32 white quad centred on the map pixel) as unlocked ones (**seen**, docs/re/evidence/maps.md, "Portal icons on the world map and detailed maps").
- The frontier (`0x6C8800`): a grid of 100 × 100 bytes at the world's `+0xB73C`, a byte a sector, rebuilt at each sector entered (`0x6331D0`, `0x6333F0`) and as a game loads (`0x633130`).
  Each not entered sector has bit k set where its k-th neighbour (the row above from the left, the row's two, the row below; rows from 1, columns from 0) has been entered (`0x20000`).
  Each set bit draws a red 2 × 2 dot at the sector's corner cell's map pixel 20 down, offset by (0, −20), (10, −10), (20, 0), (−10, −10), (10, 10), (−20, 0), (−10, 10), (0, 20) (**measured** at the start).
  At a new game the sector 33,39 is entered too, by the walk about the default view, so that its eight neighbours carry a dot each (**seen**, docs/re/evidence/maps.md, "The people at a new game's start").
- The pacified areas (`0x6C9330`): each area pacified (`0x61DB10`) with a place draws image 364 (`GUI_main_15`) 32 × 32 about its cell's map pixel.
  `0x61DBA0` reads the cells at `0xAD6F38`, written as immediates by `0x61DC20` when the areas' table is first built (none for 0 and 11):
  - 1 (3387, 2555), 2 (2962, 2869), 3 (2588, 3167), 4 (2163, 3114), 5 (2071, 3564), 6 (1841, 3520), 7 (1854, 3037), 8 (1364, 2773), 9 (1507, 2248);
  - 10 (1826, 2421), 12 (2491, 2272), 13 (2665, 2043), 14 (2463, 2026), 15 (2710, 2570), 16 (3156, 2325), 17 (3047, 2163), 18 (2784, 1711), 19 (3481, 1525);
  - 20 (3945, 1733), 21 (3727, 2228), 22 (4254, 2001), 23 (4151, 2575), 24 (3520, 3514), 25 (1937, 4091), 110 (2162, 2528), 111 (1723, 2072).
- The sectors' flags (`+0x30`): `0x400` seen, set on the sector entered and its eight neighbours at each sector change (`0x6263B0`), the first time running the sector's scripts' init; `0x1000` visited, set on the sector entered (`0x622AE0`), counted in the statistics; `0x20000` entered, kept by the saves.
  The sector entered is the centre of the view's walk (docs/re/spawning.md, "The sectors' functions"), so a new game's walk about the default view sets `0x400` on the sectors 32 to 34 by 38 to 40 and `0x1000` and `0x20000` on 33,39, which the statistics count as visited (**confirmed** by code, `0x6263ED`).
- The arc in the font's draw (`cFontTTF2`, `0x64E9C0`): the map sets `+0x0C`/`+0x10` to scroll over 512 and `+0x14`/`+0x18` to curvature and angle before each name (`0x6C8A40`, setter `+0x34` with 1, 2, 4, 5).
  The starting angle is the angle in radians less `0.005` times `cFontTTF2_textWidth` (`0x650F70`, which subtracts 1 per glyph pair).
  Each glyph quad runs from its angle to `(hdmx + 2) · 0.01` rad further (`0x650550`/`0x65065A`), with no `−1` kerning subtraction between glyphs, between the inner radius and it plus the cell's height (`tmHeight + 2`, 27 for font 3; top at inner radius under the centre, bottom over it).
  Each space steps `space · 0.01` rad (`6 · 0.01` for font 3, `0x64FE8B`; docs/re/interface.md, "The fonts' pen and the kerning (`cFontTTF2`)").
  The ink's coordinates are the quad's screen pixel over 512 plus the scroll over 512: the map's pixel over 512, so that the texture of 256 × 256 spans 512 of the map's pixels, each texel 2 × 2 of them.
- The glyph cells (**confirmed** unless marked): the font draws each glyph once by GDI (`TextOutW`, `0x64E1D0`) into its textures of 256 × 256, cut into cells of its widest character + 1 by `tmHeight + 1` (`0x64DF30`).
  It keeps each glyph's whole-pixel text extent (`GetTextExtentPoint32W`) plus 2 across (1 pixel margin each side; docs/re/interface.md, "The wrapped texts' lines (`cFontTTF2`)") and `tmHeight + 2` up (27 for font 3, line stepping `tmHeight` 25; docs/re/interface.md, "The info lines (`cUI_TextLines`)").
  Languages of `0x17E7D4C` from 8 take `DrawTextW`'s rectangle instead (**hypothesis**: the Asian ones).

## The lens and the fog of war

- The left button held off the bar shows over 0.2 s a view of 700 × 525 at the screen's middle of the minimap about the map's point under the pointer, the point at the screen's middle (docs/re/questbook.md, "The lens's ground"), with its fog, its quests' icons and titles laid out not to overlap, the creatures within the hero's sight by their side, the party, the places and the pin.
- The lens's view is (512 − 350a, 384 − 262.5a) 700a × 525a, its alpha a rising and falling at 5 a second as the left button holds it or not; the pointer is kept while it holds it, and the edges do not scroll while a button is held.
- The fog (`0x638F30`): each sector's explored bitmap (`+0x180`, 32 rows of 4 bytes, the bit `(dx >> 1) & 7` of the byte `(dy >> 1) · 4 + (dx >> 4)` for the cell (dx, dy) of the sector) fills `FOGOFWAR01.TGA` of 32 × 32, a set bit clear and a clear bit opaque black.
  It uses half black (4-bit alpha 8 of 15) where the call's flag and `0x81B540` on `0x182EE78` are off; the flag is the lens's eighth argument (`0x6CCBD0`'s `[ESP+0x3C]`), which the overview passes 0 and the world map's lens 1, so the map's lens is opaque whatever `EXPLOREMAP` says (**confirmed**).
  The 32 × 32 texture is drawn white and linearly smoothed over the sector's own 512 × 256 diamond — (0, 128), (256, 0), (512, 128) and (256, 256) of its picture's corner, which is the sector's area at the lens's scale, the picture's square being another tile of the same lattice.
- The stamps (`0x5997C0`) stamp about the local hero's cell each time it changes (`0xAD4404`, `0xAD4408`), setting the bits of each cell below 8192 on both axes (`0x638E00`).
  By day the stamp is a rasterised disc 29 cells across (616 cells, the mask at `0x8915CC`), at night (`0x41BAB0`, 22:21 to 03:19, `t < 200` or `t > 1340`; docs/re/daynight.md, "The phases") one 15 across (145 cells, `0x891328`), and in a dungeon (the renderer's `+0x9E0C`) an uneven patch of 67 cells of a 15 × 15 mask (`0x891409`).
  A third mask of 24 cells (`0x8914EA`) is not used there.
  Its callers (**confirmed** by code): the creatures' move (`0x59825F`, for the local hero or the horse it rides, as its cell changes), the scripts' teleport (`sdk_ENGINE_TP`, `0x54DE8E`), the engine's start (`0x60C6F8`), and the teleport's departure as it puts its caster at the arrival (`0x771B19`, docs/re/effects.md, "The teleport").
  An art of each class's executor that moves its hero calls it too (the Gladiator's `0x50080E`, the Seraphim's `0x504874`, the Dark Elf's `0x509FDE`, the Vampiress's `0x50F9E2` and `0x512EB4`, the Daemon's `0x519F9D`; which arts is not read).
  The move and the teleport pick the mask by the place and the time alike (the executors' choice **hypothesis**), so each stamps where the hero then stands, the disc that the change of its cell there stamps too.
  The masks' rows are not those of a disc's formula: the day's runs 9, 13, 15, 17, 19, 21, 21, 23, 23, 25, 25, 27, 27, 29, 29, 29, 27, 27, 25, 25, 23, 22, 22, 21, 19, 17, 14, 13, 9 cells down its rows, the last few shifted by one; the night's 1, 7, 9, 11, 11, 13, 13, 15, 13, 13, 11, 11, 9, 7, 1.
- The creatures (`0x6CEAB9` to `0x6CF10E`): every creature of the 25 sectors except the removed ones, the waters' crabs and fish (163 to 166) and the items, at `(iso − p) / 12 + (512, 384)` (less its floor's height over 8 on a floor).
  Each draws as a dot of 6 × 6 (`WORLDMAP_WAYPOINT.TGA`, its disc squeezed into the quad) or a merchant's cursor picture in a quad of 48 × 48 (three quarters of its size), its colour the first of:
  - the heroes' class (1 of `Creature.pak`'s `+0x04`) `0xFFFFE400`, the local hero among them;
  - a ridden horse (the class 4 with `+0x14` bit `0x80`) yellow (**hypothesis** for its shade) where its rider is a hero, red where the rider is hostile, else blue;
  - a child (229 to 231, 702 to 705) blue;
  - a follower of the local hero (`+0x251`) `0xFFBFB400`;
  - dead (`0x549080`: the health at 0, the AI's state 9 or the action 6) grey `0xFFA0A0A0`;
  - talkable (`0x54FBC0`: `+0x200` bit `0x100` or `0x200`, or a dialogue whose icon is below 50, its "!" or "?") white, cyan where its dynamic quest's entry `+0x94` is set (never in the release);
  - hostile to the local hero either way (`0x548FB0`) red;
  - a merchant (`+0x200`: `0x2000` the trader's, `0x4000` the combat master's, `0x1000` the smith's, `0x4000000` the horse trader's picture) yellow;
  - an animal (the class 6) magenta under the debug toggle and otherwise not drawn;
  - else blue.
- They show within the hero's sight on both axes: 650 world units, 300 where the hero's sector is a dungeon's, or 350 outside the day's window (`0x41BA60`).
  To that base are added 8 times the modifier 853 read through `0x570ED0` with attribute scaling (`0x568C40`; docs/re/items.md, "The bonus effects that the code reads") over the hero's 19 slots and their sockets, plus 50 · f where the set 29 counts 3 pieces or more and 100 · f where the set 52 counts 4 or the set 57 counts 6 (f 1, 1.34, 1.67, 2, 2.34 by the difficulty).
  Beyond sight they show on an explored cell unless red, or for a merchant in an initialised area (**seen** on the overview: hero `ffe400`, townsfolk blue, traders yellow, wolves red and grey once killed, talkable white, no farm animals, docs/re/evidence/maps.md, "Overview creature dots and single-player party list").
  The interior's test (**confirmed** by code, `0x6CE916` to `0x6CE94F`): the lens asks the world's sector table (`0x63D180` on `[0xAD5C40]`) of the local hero's sector (its word `+0x18`), whose answer is the dungeon test of that sector's record (`0x622E20`: an entry of the weather's four whose bit is set and whose word is 4, docs/02 §5.1; docs/re/daynight.md).
  This is the same test that the bloodlust's and the flyers' dungeons take; a dungeon gives 300 by day and by night alike, the night's 350 is asked only outside one, and no local hero leaves the 650.
- The quests' icons and titles (**confirmed** by code, `0x6CE2F0` to `0x6CE875`; not seen): the lens lists the log's entries whose compass's cell lies in one of its 25 sectors, sector by sector in the order of its sectors' list and each sector's in the log's order (`0x497620` with its flag 0, so whatever their states, docs/re/questbook.md, "The lens's ground").
  It lays out their icons alone by the labels' layout (`cLabelLayout_init(1024, 768)`, then `0x6620F0` for each, docs/re/interface.md, "The labels on Alt"): each wants a box of 16 × 16 whose top left is 8 left of and 8 above its compass's point on the lens (`0x6CE3FD`, `0x6CE404`).
  A box touching one laid before it is moved by the layout's search, and an icon with no free place within the 128 tries is not drawn, nor its title.
  Each laid icon is drawn at its own image's size from its laid box's top left (138 or 139, coloured by the entry's state, `0x4972E0(i, 0)`), and its title beside it, not laid out.
  The title draws in font 2, from 8 right of the laid box's right edge, its top at the box's top, over a grey panel `0x7F7F7F7F` from 2 left of the text to 2 right of it and from the box's top to 4 below the text's foot (`0x646580` at `0x6CE7F8`), in the colour of `0x4972E0(i, 1)`.
  So two quests close together have their icons kept apart by their 16 × 16 boxes, the later one moved up, down or sideways by the search's steps, and their titles follow their icons, free to overlap each other or a neighbour's icon.
- The party (`0x601EF0`'s list, a network game's): a yellow square of 6 × 6 each on an explored cell; in a game of one the list does not hold the hero (**seen**, docs/re/evidence/maps.md, "Overview creature dots and single-player party list").

## The pin

- The buttons under the pointer (**seen**, docs/re/evidence/maps.md, "World map pin and close buttons under the pointer"): each glows (the flag `0x8000000`, docs/re/interface.md, "The buttons") and shows its tooltip, `UI_TOOLTIP_MAP1` or `UI_TOOLTIP_MAP2`, centred 20 pixels above its top's middle as the bar's are.
  The pin's button shows its second image, 231, while the pin's mode holds, and the close button hides the map as it is pressed, so that its 233 is not seen.
- The pin's button starts the pin's mode with the cursor `MOUSE_PUSHPIN` (−16, −16); a left release off the bar places the pin, its world point kept as the script manager's marker 2 (`0x4A63B0`, `+0x7674`), the compass's outer pin (docs/re/interface.md, "The markers"); a right press within the pin's 64 × 64 takes it away; a right press elsewhere ends the mode.
- **hypothesis**: a defect, where no pin is placed the render and the right press project the marker 3's direction as a place.

## The overview map (`UI_WND_OVERVIEWMAP`, `cUI_OverviewMap`)

- `cUI_Manager_createGameWindows` makes it after the world map at (162, 120), 700 × 525 (vtable `0x8966CC`: constructor `0x6C6AA0`, input `0x6C7360`, render `0x6C6C50`, show `0x6C7330`), kept at the manager's `+0x98`.
  It uses the generic window frame (`0x727B30`, eight `UI_STATIC_BORDER`s of the images 21, 34 and 55, unless `Settings.cfg`'s `CUSTOMGUI` is set) and has no background of its own.
- Tab shows it while held (the window procedure posts its show at `WM_KEYDOWN` of `VK_TAB` and its hide at `WM_KEYUP`), and so does the middle button (`cEngine_receiveEvent`: its press unless the save and load window, the options or the world map shows, or the game's time stands; its release).
  While the save and load window, the options, the character's window, the menu over the game, the world map, the purchase or the horse's window shows, the manager hands the events to those alone and the overview never shows (**seen** with the world map, docs/re/evidence/maps.md, "Overview map gating, click pass-through and window order").
- It takes no click (**seen**: a click inside it walked the hero, docs/re/evidence/maps.md, "Overview map gating, click pass-through and window order"), pauses nothing and hides no window.
  The inventory's windows are drawn under it and the quest book over it (**seen**, docs/re/evidence/maps.md, "Overview map gating, click pass-through and window order").
- The render (`0x6C6C50`) draws the frame, then the lens with the window's view about the engine's world view's current point (`0x6113C0`, `0x6113D0`), the camera's, which follows the hero's place on the screen with a lag, the equipment window's offset and a stop at the grid's rim (docs/re/drawing.md, "The view's point").
  **Seen** by a probe: (35039, 138072) at the start of a new game with the hero at the middle of cell (3241, 2511) (docs/re/evidence/maps.md, "Overview view point and hero dot offset").
  The lens draws with fog on, quests' icons and titles, creatures, pin and compass edge arrows on, hidden sectors not blanked, fog not forced opaque, and alpha 255 − `MINIMAP_ALPHA` (127 in the installation's, so 128; the lens raises an alpha below 96 to 96).
  Then it draws the hero's cross, two white lines (501, 379)–(522, 389) and (522, 379)–(501, 389) (**measured**), the texts, the frame again over the lens, and the tooltip of scripts' boxes under the pointer (`SetRG`'s texts of kind 0, none in the release: every `SetRG` is `RES:1`).
- The point and the cross are the view's, not the hero's (**confirmed** by code; **seen**, docs/re/evidence/maps.md, "Overview view point and hero dot offset").
  The hero's dot lies off the cross, at the lens's twelfth of the plane, while the view catches up with a walking hero and by twice the equipment window's offset once that window has shown (5 pixels below the cross after its hide, the view 60 above the hero).
  At the grid's rim it lies off by as much as the view's stop leaves it: 43 pixels above the cross at the middle of sector 20,94, whose upper side has no neighbour, and about 47 aside at the middles of sectors 20,95 and 22,95 (561 of the plane over the lens's twelfth).
- There is no panel: the sectors' pictures are drawn at the call's alpha (**measured**: 0.51 of the picture over 0.49 of the world near the hero), an absent sector black at it, and the fog opaque black where unexplored, as `Settings.cfg`'s `EXPLOREMAP` (`0x81B540`, 1 in the installation's) asks (half black with it 0).
- The texts draw in font 3 (AntiquaSSK 16) in `0xFFFFFF80` from (170, 124), each the next 25 lower (**measured**), not clipped.
  They show in a network game a line of the session, then the difficulty's name (`UI_DIFFICULTY_BRONZE`, `_SILVER`, `_GOLD`, `_PLATINUM`, `_NIOB` by `0x182EE44`), `UI_TOOLTIP_HARDCORE` where hardcore mode (`0x182EE50`; docs/re/fight.md, "The senders of the event 9") is set, and the region's line.
- The compass's edge arrows (the end of `0x6CCBD0`): for the markers 0, 1 and 2, coloured `0xFFFFFF00`, `0xFF0000FF` and `0xFFFF0000` (`0x9E124C`), image 234, 235, 236 or 237 (`GUI_main_07`, top, bottom, left, right; 13 × 27 and 26 × 14 texels) is squeezed into a 12 × 12 square.
  The square centres where the ray along the marker's direction (`0x4A5980`, docs/re/interface.md, "The markers") leaves the view's rectangle shrunk by 8 on each side, (170, 128, 684 × 509) (`0x6CFADC`), its corners truncated to whole pixels.
  The ray starts at that rectangle's corner and its whole half sides, (512, 382), and the place along the edge is the direction's slope times the half side, 342 or 254.5 (`0x6CFB56` to `0x6CFDE7`).
  The square's edge is so 2 inside the view's, and the picture's visible texels 3 (**seen**: left edge (165, 513) to (175, 523), start bottom edge (366, 632) to (376, 642) with direction (−188, 341) probed at `0x6CFB56`, docs/re/evidence/maps.md, "Overview compass edge arrows at 0x6CFB56").
- The lens's places (`0x49A230`) draw the icons of the kinds 1 to 4 only where their text is 0 or −1, and the branch that would write a place's text requires the opposite: the lens writes no place's name (**confirmed**; the names on the frames are the quests' titles).
  The lens takes the places of its 25 sectors, 5 × 5 about the point (`0x49A230` asks the script manager's vector `+0x430` for the entries of a sector, its first `short`), and draws each whose cell the hero has explored (`0x638E60`: the sector's bitmap bit of the cell, as the fog reads it; a sector of no bitmap none) (**confirmed** by code).
  Each draws at its own image's size about the cell's middle, `(x + 0.5, y + 0.5)` cells, at the lens's scale (`0x6CF5AA`–`0x6CF74C`): kind 1 image 125 and kind 2 image 126 as they are, kind 3 image 139 and kind 4 image 138 in green (`0xFF00FF00`).
  `StartCode.bin` registers `SetMapIcon` `kind = 1` entries (`text_id = 0`) for all 20 portals (Ancaria `0..12` and Underworld `14..20`, docs/re/netscript.md, "Quick-travel portals (`Teleporter`, `EE_USEPORTAL`)").
  Through `0x6CCBD0`, the overview map (`0x6C6C50`, `param_13 = 1`) and world-map lens (`0x6CA84F`, `param_13 = 1`) draw image 125 at native 30 × 31 size on every explored portal cell, ignoring hero `+0x578`; the quest book's picture (`0x6B1FF0` at `0x6B26E6`) passes `param_13 = 0` and skips `0x49A230` (`0x6CEAB9`, **confirmed**).
  `SetMapIcon` (`0x4A81F0`) makes a place's name only of a text and four numbers, a cell of two numbers of 0 and above and a third; of three numbers, with a text or not, a place of the kind the third's low byte; four numbers and no text keep the reader's unset text, which names nothing and is no place.
  The pin, after the places (`0x6CF9AA`): where the marker 2 is set (`0x4A63E0`), `MOUSE_PUSHPIN.TGA` 64 × 64 about its world point at the lens's scale, white, explored or not.
  **Seen**: the cave's entrance image 126 at (3084, 2549) and the pin with its needle's point 16 pixels left of and above its point (docs/re/evidence/maps.md, "Cave entrance and pin in the lens").
- The region's line: `"%s: %s (%d/%d)"` (`0x9E0FBC`) of `UI_REGION_REGION`, the name of the region of the hero's sector's area (the first record of the regions' table, docs/02 §6.3, whose areas hold it; `0x4254A0`), its remaining count and its total (`"%s: %s"`, `0x9E0FDC`, where both are 0, which no region has); none for an area of no region (0, 26, 45, 46, 48, 49, 61).
  **Seen**: the southern core's line with 7500/7500 at the Seraphim's start (docs/re/evidence/maps.md, "Region kill counter at the Seraphim's start").
- The counts start at the totals as the stats manager is made (`0x425290`) and fall by one at each kill that it records (`0x424250`) in a single player game, of any creature type but 71, in the region of the killed creature's sector, never below 0.
  The first time one falls below 1,000 (and above 0), its record's `+0x34` is set and the engine gets `UI_REGION_FINALBATTLE` while any of records 1 to 9 has not, else `UI_REGION_ANCARIA` (event `0xB`), and an event `0x1A` with the count, index and total.
  A strike's death records the kill only where the killer is the local player's hero or a creature whose master (`+0x251`) is the local player (`0x5348B2`–`0x5348D1`, the record at `0x534A5C`), so that a creature's kill of a creature, but a player's follower's, counts no region down.
  The other death that records (`0x53633A`–`0x5364C7`, the event's `+0x14` the local player's id at `0x5363FE`) is no strike's; for an undead it also calls `0x549480(0, 1)` (`0x5363EE`; **hypothesis**: its most health set to 0, so that it does not rise).
  An undead of class 5 whose most health is not 0 records nothing at its first death, its record skipped with its experience (docs/re/fight.md, "The undead that rise again"), so that it counts in no region and in no statistics until its last death.
  The event `0xB` carries an `InfoPlayer`'s words (`0x10`, 3, the text), so the warning is an info line (docs/re/interface.md, "The info lines (`cUI_TextLines`)") (**confirmed** by code).
  The engine's case `0x1A` (`0x618090`) logs `EE_JUDGEMENT_DAY` and runs the scripts' function `RegionCounterZero<n>` of the region's number `n` with the local hero (`0x46BF40`); a network game sends `0x1A` only where the active class's `+1` is set (**hypothesis**: the host).
  Every tree has `RegionCounterZero1` to `9` (`Vectoren.bin`), each setting up the side quest 5080 + `n`, whose own `QIS_OnSetUp` triggers it: a group of bosses (the level tag 1000) at a place of the region, the compass on them and the book's lines, its prize as the group dies (**confirmed** on the scripts), so a region's last battle begins as its kills left fall below 1,000.
  **Seen** in part: running `RegionCounterZero1` (`0x46BF40` with no object) ran `QIS_OnSetUp5081`, `QIS_Trigger5081` and `QIS_OnEnter5081` in its frame (docs/re/evidence/maps.md, "RegionCounterZero1 run through the driver").
  No part of the save holds the counts: the statistics' part writes the player's object (`0x424E10`, from `0xAA5598` to `0xAAAD20`), and the counts lie after it from `0xAAAD58`, filled as the stats manager is made (`0x425290`) (**confirmed** by code; docs/re/saves.md, "The file").
  A new game later in the same run refills them by destroying the stats manager (`0x60D540`, `0x4252F0`) and recreating it (`0x425290`; docs/re/saves.md, "The hero's quest bits"); whether an in-game load (`0x61B6F0`) fills them again is not read.
