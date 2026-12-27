# Day and night: the clock, the phases and the light

Behaviour of GOG `Sacred.exe` 2.28.
Status: **confirmed** on the code unless marked otherwise.
Implemented in `opensacred-data` (`world`), `opensacred-formats` (`world`), `opensacred-game` (`atmosphere`, `daynight`, `light.wesl`, `night.wesl`, `statics`, `tooltip`) and `opensacred-rules` (`fight/items`) (generated from the code's citations of this note).

## The clock

The game's clock is an object of its own whose pointer is kept at `0xAA4540` (docs/re/objects.md), destroyed by `0x417610` and created anew by `0x417560` for each engine.
Its time of day is three words, hours, minutes and seconds (`+0x20`, `+0x22`, `+0x24`), with the fraction of a second in a float (`+0x28`).
Its calendar date is the year (`+0x18`, default 1370), the month (`+0x1C`, default 2) and the day (`+0x1E`, default 14) (docs/re/netscript.md, "`SetTimer`'s minutes and the calendar"; docs/re/saves.md, "The file").
A new clock reads **08:00**.

The renderer's update of a frame (`0x41A4F0`) advances it by the frame's time (the clock's second virtual function, `0x4176C0`): the time times 24.0 (`+0x0C`) times a speed of the day or of the night (`+0x10` from 07:00 to 19:59, `+0x14` otherwise, both 1.0) is added in seconds (`0x416F00`), carried into minutes, hours and days, and a day carries into the date (`0x416DA0`).
**Hypothesis**: the frame's time is in seconds, so a day of the game lasts an hour; the driver's reading agrees (docs/re/objects.md, "The clock": 08:31:06 a minute and a half into a new game).
In a save, `cEngine::load` (`0x61B6F0`) reads the calendar and time of day from part `0x8B` (docs/re/saves.md, "The file").

- The clock's virtual table is `0x8908E8`: its destructor `0x417A40`, the advance `0x4176C0` and an empty slot; the renderer's update calls the advance through it (`0x41A675`), the minutes' carry `0x416F00` has no caller but the advance, and the advance scales its time by a rate, so a rate of 0 holds the clock.
- Each engine makes the clock anew: the engine's destructor (`0x60D540`, at `0x60D63F`) destroys it through `0x417610`, and the engine's constructor makes it again (`0x417560` at `0x60B06B`) with both rates 1.0 before it sets the date and the time (`0x417A00`); so a load and a new game start their clock at the rates 1.0.
  **Seen**: docs/re/evidence/daynight.md, "Clock rates reset on in-game load".
- The rates have two setters, `0x417640` for the day's (`+0x10`) and `0x417680` for the night's (`+0x14`), each of which makes a rate below 0.2 or above 5.0 1.0.
  The stats' recomputation (`0x5796A0`) of the local player's hero calls both setters with 1.0 (`0x579C58` to `0x579C6D`, the 1.0 loaded into `EBX` at `0x579935`).
  Then, in its switch over the items' effects 801 to 869 (`0x57A5AC`, the byte table `0x57D5F4`), the effect 850 (`0x57AB65`) takes a tenth of its value (the float `0x890D9C`) off the night's rate and the effect 851 (`0x57ABC4`) a tenth off the day's, each through its setter.
  So in play the rates lie from 0.2 to 5.0, both 1.0 without the effects 850 and 851, and every recomputation of the hero's stats sets them anew; only a write past the setters, as the driver's, makes one 0.
  **Seen**: docs/re/evidence/daynight.md, "Clock rates reset at stat recomputation and held at 0".
- The scripts' timers count the clock's minutes and nothing else: `0x416F00` runs them only when its seconds carry into a minute (docs/re/netscript.md, "`SetTimer`'s minutes and the calendar"), so a clock that stands runs no timer.

## The phases

The renderer holds four times in minutes of the day, which its set-up writes (`0x417F00`): 200 (03:20), 320 (05:20), 1220 (20:20) and 1340 (22:20).
With `t` the minutes of the clock (hours × 60 + minutes):

| Phase | `t` | The night's level `N` | The sound manager's phase |
|---|---|---|---|
| Day | 320 < `t` < 1220 | 0 | 0 (event subtype 1) |
| Dusk | 1220 ≤ `t` ≤ 1340 | (`t` − 1220) · 2.125 | 1 (subtype 2) |
| Night | `t` < 200 or `t` > 1340 | 255 | 2 (subtype 3) |
| Dawn | 200 ≤ `t` ≤ 320 | (320 − `t`) · 2.125 | 3 (subtype 4) |

`0x41C2D0` sets the level `N` (`+0x12E54` of the renderer, 0–255) and the renderer's flag `0x20` (set but in the day); `0x41BA60`, `0x41BAB0`, `0x41BB00` and `0x41BB50` test for the day, the night, the dawn and the dusk.
When the phase changes, the renderer posts the engine's event of type 3 with the phase's subtype; the sound manager keeps it at `+0xA34` (docs/re/sound.md: the night's ambient loops at 1 and 2, no music at 2).
At the change into the dusk and into the dawn the renderer sends every creature of Vampiress types 6 and 7 (`0x4286E0`) message `0x115` with `+0x1C` = 1, which recomputes her stats via `0x5796A0(0, 1)` without making a ring (docs/re/arts.md, "The Vampiress's").
A script can set the level itself (the renderer's command 8, `0x419A70`).

## The light

The colour that a point of the world takes (`0x41B510`, which the world's passes call with a point of the screen, `0x62DD00` among them) supplies the vertex colours of sprites, miniatures and liquids and the directional light `g` of models, multiplied into the art via `MODULATE` (docs/re/drawing.md, "The models' light"; docs/re/liquids.md, "The surfaces").
That colour comes from the lights around the point and from `N`:

- **The light's level** at the point starts at 32; every light source of the world (a table of `{x, y, radius}` that a grid by position finds) whose radius reaches the point adds its radius less its distance, at most 223 each, and the sum stops at 255.
  The distance is taken on the screen, both axes alike: `√(dx² + dy²)` of the integer differences, by the fast inverse square root (`0x5F3759DF` and one step of Newton's) and its reciprocal, truncated.
  In a dungeon `0x41D860` takes the distance the same way, and the level picks the grey ramp, with no `255 − N` added.
  The table is filled anew every frame as the draw lists are drawn (`0x418FB0` swaps it in), holding up to 1,024 sources of radius above 10 at their screen positions (`0x41B170`, or `0x41B200` from world coordinates).
  Static objects of the draw lists whose type carries flag `0x20000` (`items.pak +0x00`) register their type's radius (`items.pak +0x32`: the invisible `SimpleLightTiny`, `Small`, `Medium` and `Big` statics of radii 220, 300, 450 and 600, and light miniatures, docs/02 §6.1).
  Light miniatures (`0x20000`) register their light at `(trunc(static.x + cell_w / 2), trunc(static.y + cell_h / 2))` (`s / 2` for still miniatures; `0x630C6D`–`0x630CA5`, docs/re/drawing.md, "The miniatures").
  FX objects register lights through `0x5A9C50` → `0x41B200` using their particle system's radius at `+0x9C` rather than `items.pak +0x32` (docs/re/effects.md, "Lights").
  A creature (type flag `0x2`) registers the radius given by `0x54A7B0`, which is 0 except for players' heroes, local-player followers and owned creatures.
  Followers are creatures with `+0x1F4` flags `0x104` (a hire sets `0x100`, `0x54D0A2`) whose master (`+0x251`) is the local player, lit as heroes of their own items and type (`0x54A7DE`); owned creatures (`+0x200` bit 8, owner id 1 to 16 at `+0x1EC`) take their owner's radius.
  For a hero, the base radius in a dungeon (the renderer's `+0x9E0C`, below) is 200 at any hour, or 300 with a torch (`TORCH_SMALL_ON` or `TORCH_LARGE_ON`, types `0x1600` and `0x1601`, among the 19 objects from `+0x1A4`).
  Elsewhere it is 700 by day whatever the hero holds, and from dusk to dawn (phase flag `0x20`) `1000 − N·700/255` in integers, doubled for classes 5 and 7 (the Wood Elf and the Vampiress in her night form, `+0x10`, docs/02 §6.1), and then half as much again with a torch (`0x54A9B9`, the half rounded down).
  The items' effect of the light, 865 (`0x361`, the text 1133, through `0x570ED0` with no opponent), then grows the radius by its value in per cent (`0x54A9C3`): `r + r·v·0.01` truncated, the radius as it was at a value of 0; a creature without it that is owned takes its owner's value.
  At the render thread's 53 bits, the float 0.01 makes a whole per cent fall just short: 1,000 at 15 % is 1,149.
  The owned creatures are the mounts: a creature of the horses' class (`0x4266F0`) with a rider at `+0x1EC` sets its own `+0x200` bit 8 and its rider's bit 4 as the rider mounts it (`0x5559E0`), so a ridden horse lights as its rider.
  A ridden horse at its rider's place adds no visible second circle of light over the rider on foot, with mean brightness across rings 40 to 300 pixels matching within 3 of 255 (**seen**: docs/re/evidence/daynight.md, "Ridden horse light beside the rider on foot").
- **By night** (flag `0x20`) the colour is a ramp of that level, built at the set-up from the setting `NIGHT_DARKNESS` (`Settings.cfg`, 50; `0x81D7A0` reads it as a fraction, 0.5, a value above 1 taken as 0): red and green `64 + 64·d + level/4`, blue `64 + 64·d + level/3`, with `d` the fraction.
  With 50 the dark far from any light is (104, 104, 107) and the brightest (160, 160, 181), a grey turning blue near a light.
- **Between**, each channel of that ramp has `255 − N` added, up to 255: so the day (`N` 0) is white, the night (`N` 255) the ramp, and the dusk and the dawn pass between them in two hours.
- **In a dungeon** (the renderer's `+0x9E0C`), at any hour, the colour is a second ramp, grey, `(blue ramp) · 0.75 + 64`.
  The flag is set (`0x625290`) when `0x63D180` finds the hero's sector a dungeon by `0x622E20`, whose answer is cached in bit `0x8000` of the sector object's `+0x30`.
  The sector's record at `+0x17C` of its object (whose `+0xEF` and `+0xD7` give the region's music and area, docs/re/sound.md) has a bit mask at `+4` and four 28-byte entries from `+5`, and the sector is a dungeon when an entry whose bit is set starts with word 4.
  That record is copied from `sectors.keyx +0x1E9`, putting the mask at `+0x1ED` and the entries from `+0x1EE` (docs/02-data-formats.md §5.1; docs/re/weather.md, "How the weather is chosen"): 2,428 sectors, including 541 of the 562 sectors with dungeon music.

**The glows.**
By night (the renderer's flag `0x20`) or in a dungeon, the passes that draw miniatures (`0x62FF60` for the draw lists, `0x62E410` for liquid cells, docs/re/drawing.md) draw a glow right after every miniature of type flag `0x20000` (the lamps `MiniObjTex20`, `21` and `22`, with 2,440, 60 and 135 placed).
The glow uses `PARTICLE_GLOW01` (16 × 16, white, alpha up to 153) over a quad whose corners move out by the miniature's size, three times its size across and down about it.
It draws in the miniature's states, alpha-blended (`SRCALPHA`, `INVSRCALPHA`), without the depth test and filtered linearly (`0x643470`: state `0x800` is the linear filter; `8` and `0x10` make either blend factor `ONE`).
Its vertices' colour is (255, 236, 149) with an alpha of `N`/2 (`N << 23 | 0xFFEC95`), and in a dungeon (255, 218, 43) at 64.
A sprite drawn after a lamp lies over its glow, opaque texels hiding it and faded texels letting it through by their transparency (**seen**: docs/re/evidence/daynight.md, "Lamp glows behind sprites and faded crowns").
The two passes draw a miniature and its glow with the same code, and take a sprite or a miniature of that flag as a light (`0x41B170`, above).
A hero's radius of 700 (`0x54A7B0`, its light's, "The light's level" above) becomes 1000 − `N`·700/255 while the flag `0x20` is set.
