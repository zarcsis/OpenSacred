# The evidence of docs/re/interface.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The art slots and the weapon sets

**Seen** 2026-10-30 for #1090 (#1529) in the running original, the Seraphim's start.
- The art slots took a green ring, the image 533, while the cursor held a spell.
- The right button on a slot selected it; in the edit mode, with the inventory shown, an art on the cursor went into the slot, which was selected, the cursor emptied.
- With the Seraphim at the level 2, the key 2 chose the empty second weapon set and her slot 13 emptied, her sword gone from her hand; the key 1 put it back.

The claims it bears: docs/re/interface.md, "Elements" and "Input (`0x6E1BC0`, `0x6DFD60`)".

## The bar in the original's frames of #1087

**Seen** 2026-10-27 for #1087 on the original's frames of the bar at a new game: no points' button showed, and in a frame in the rain the world showed through the hero's portrait about the head.

The claims it bears: docs/re/interface.md, "Elements" and "The portraits' column (`cUI_Mercenary`)".

## The compass's pins under side quest 154

**Seen** 2026-11-23 for #3104 and #3525 under the driver of #448: the Seraphim's start, side quest 154 entered by the driver's `script trigger154`, its ambush of five at 3281,2526 laid, then its `tot154` run, whose `GroupIsDead` found them alive; frames 50 ms apart; the resolver's distance and radius probed at `0x4A5F5A`.
- The hero at 3330,2500, the pin pointed left at the group: the pin 137 with its red dot on the outer ellipse for about 0.3 s and then the pin 136 with its blue dot on the inner ellipse for as long, in turn, the side quest's own inner pin standing still below at the bride that the quest's compass names.
- That inner pin at the bride (3425, 2591), its radius 1,200, was drawn alike with the hero 2,147, 1,127, 1,020, 859 and 679 world units from her, where the resolver's alpha was 255, 182, 75, 0 and 0.
- The blinking pin went on under the driver's pause, the world's time standing, and was gone about 65 s of real time after the test, the world still standing.

The claims it bears: docs/re/interface.md, "The compass (`0x6E3F70`)" and "The markers (`sdk_MARKER_RESOLVE`, `0x4A5980`)".

## The compass's needle at the Seraphim's start

**Seen** 2026-11-21 for #3244 in the running original at the Seraphim's start: the compass's needle stood about 29° left of straight down, at the novice.

The claims it bears: docs/re/interface.md, "The markers (`sdk_MARKER_RESOLVE`, `0x4A5980`)".

## The way out of the dungeon of 51,9

**Seen** 2026-11-22 for #3418 under the driver of #448: the Seraphim's first quest, its target the novice at (3238, 2518), the hero put into the dungeon's sector 51,9 at (3295, 610), `0x4A4E20` traced with its return; the first call returned (3463, 71), a cell of the sector 54,1, and the next 679, one a frame, the novice's own cell.

The claims it bears: docs/re/interface.md, "The markers (`sdk_MARKER_RESOLVE`, `0x4A5980`)".

## The way into the dungeon of quest 1111

**Seen** 2026-11-23 for #3480 under the driver of #448: the Seraphim of a new game put into the region 111 at (1700, 2020), whose `Region111Init` set the quest 1111 up; the driver's `script SelfTriggerQuest1111` entered it and `script lose2_1111` set its compass to the cell (4313, 76) of the dungeon's sector 67,1; `0x4A5420` traced with its return and `0x4A61A1` probed.
- From that frame on, `0x4A5420` returned (1783, 1883) at each call, one a frame, 856 in some 14 s, and each was written into the entry's cell.
- The world map showed the quest's side icon there by the forest's cliff west of the hero; the book's picture showed the cliff and a cave's mouth in it; the inner pin pointed right and a little up from the hero, toward that cell and not the dungeon's.

The claims it bears: docs/re/interface.md, "The markers (`sdk_MARKER_RESOLVE`, `0x4A5980`)".

## The quest 9's cell of no quest's number

**Seen** 2026-11-23 for #3480 under the driver of #448: the driver's `script SelfTriggerQuest9` on the Seraphim's new game, the quest 9's `OnEnter` setting the cell (3201, 2473) with no quest's number; the world map showed the quest's main icon at that cell, its title under the pointer, and the book its picture of the river bank there.

The claims it bears: docs/re/interface.md, "The markers (`sdk_MARKER_RESOLVE`, `0x4A5980`)".

## The bar's buttons pressed

**Seen** 2026-11-21 (#3268) in the running original: the inventory's button stood pressed as `I` opened the inventory and lit again at Esc, and the book's as `L` opened the book.

The claims it bears: docs/re/interface.md, "The buttons (`cUI_Button2`, `0x72B700` draw, `0x72B560` input)".

## The low health's glow and the alarm

**Seen** 2026-10-29 for #1463 in the running original: the hero's portrait's red part glowing under a quarter of its health, and the alarm's ring about the portrait as the hero's health fell below the warning level.
**Seen** 2026-11-23 for #3525 under the driver of #448: a hired follower at 20 of its 83, the mean brightness of its ring's lower half rising and falling between 53 and 84 over about 1.5 s, a follower of whole health below it steady at 59.

The claims it bears: docs/re/interface.md, "The portraits' column (`cUI_Mercenary`)".

## The mount's bar's description

**Seen** 2026-11-08 for #2301 in the running original: the pointer on the mount's bar showed the horse's description at the bar's corner, and on the horse's button the button's own text.

The claims it bears: docs/re/interface.md, "The portraits' column (`cUI_Mercenary`)" and "The bar's and the column's tooltips".

## The followers' entries of the Vampiress

**Seen** 2026-11-23 for #3102 and #3525 under the driver of #448: the Vampiress of the save `res-vamp-start`, the driver's `spawn` and `hire`, which hires as `SetNPCState`'s `0x4B` with the byte 1.
- Three creatures hired in the order of their ids stood in that order under her entry; later two more hired in the reverse of their ids' order stood after the one left, in the order of hiring, not of their ids.
- A fight that killed the first and the third of three hired and the summoned wolf left the one entry that both readings of a leaver's place give.
- Her wolf of 1027 called, a creature of the type 588 with her as its master and the flags `0x101`, followed her, and her entry stood alone in the column.

The claims it bears: docs/re/interface.md, "The portraits' column (`cUI_Mercenary`)".

## The tooltips at the Seraphim's start

**Seen** 2026-11-01 for #1681, #1691, #1696 and #1699 on the original's frames at the Seraphim's start.
- The inventory's button's text stood centred over its button whichever corner of it the pointer stood on, its name pale yellow and its key white.
- The list of her bonuses under the column's bonuses' button stood at the screen's top left, bordered, its two lines in blue.
- A dagger of two empty silver sockets showed two grey squares at the bottom left of its tooltip.
- On the spells page an art's short description of more than 46 characters stood in two lines.

The claims it bears: docs/re/interface.md, "The tooltip (`cUI_Tooltip`)" and "The bar's and the column's tooltips".

## A weapon set's tooltip

**Seen** 2026-10-30 for #1516 in a frame of the original: a weapon set's item's tooltip over the bar, its lines about 21 pixels apart, where the grid's tooltip's stand 20.

The claims it bears: docs/re/interface.md, "The bar's and the column's tooltips".

## The upgrade's line in the smith's window

**Seen** 2026-11-03 for #1821 and #1909 in the running original: the upgrade 8000's line in the smith's window showed one gap after its per cent, where its format puts two spaces.

The claims it bears: docs/re/interface.md, "The bar's and the column's tooltips".

## The disc and the compass without tooltips

**Seen** 2026-11-22 for #3110 and #3418 in the running original at the Seraphim's start: none of the four showed under the pointer; the pointer held 2 s on the disc at (513, 712) and on the compass at (470, 700) showed no text, where the map's button beside them showed its tooltip.

The claims it bears: docs/re/interface.md, "The bar's and the column's tooltips".

## The help in a new game

**Seen** 2026-11-30 for #4003 under the driver of #448: the Seraphim's new game at level 1, at her start, at the merchant of 50,40, at the smith and at the combat master of 50,44; the event 7 traced.
- H with the inventory open and with the world map open turned the help on; H with the options open left it as it was.
- Esc over the merchant's window with the help shown took the help away and left the window open, and a second Esc closed it; the help went as the inventory closed by I and as the combat master's window turned from its COMBO page to its exchange page (the event 7's handler returning to `0x6C6159` and `0x6D2682`); it stayed as the quest book, the world map and the options opened and closed, through a click on the ground, and as the exchange page turned back to the COMBO page.
- With the help shown the clock ran from 08:19 to 08:22 and the hero walked to a click on the ground.
- The merchant's, the smith's and the master's windows opened the inventory beside them, and the help took their own tables.
- Every box was a black panel without a border at about 0.38 of the brightness under it, measured at its text-free edges, its corner at its table's place, as wide as its table's width and as high as its text's lines of 20 pixels and 4; the text white from 4 pixels in, wrapped and justified but for a paragraph's last line, its marked words pale yellow.
- A box that would cross the screen's edge stood moved within it: the world's box at x 10 drawn from 16, the merchant's box of the gold at x 750 and 300 wide drawn from 692 to 991, the bar's slots' boxes at y 730 from about 692.
- The boxes of the seven tables showed at the start, over the quest book and over the overview map held on Tab (the world's), on the inventory's backpack's, combat arts' and combos' pages, at the smith, on the combat master's two pages, at the merchant and over the world map.
- The help's flags read `0x4C`, without the bits `0x400` and `0x800`, all through the play.

The claims it bears: docs/re/interface.md, "The help screen (`cUI_Manager_showHelp`, `0x75B4F0`)".

## The labels of a rider and a horse

**Seen** 2026-11-21 for #2927 in the running original, Alt held: riding, the Seraphim's one label stood on her horse's back, and a horse standing by her, listed as a mount but of the bit 26, showed none.

The claims it bears: docs/re/interface.md, "The labels on Alt (`cWorldView_drawOverheadLabels`, `0x627180`)".

## The labels at the smith of 50,44

**Seen** 2026-11-03 for #1425 in the running original, at the smith of 50,44 on bronze, Alt held, a silver wolf (512) spawned by the console.
- The wolf's label stood about 96 left of its feet and 70 above them.
- The Seraphim wearing four pieces of set 3 (4066, 4062, 4060, 4061), a hostile silver wolf of level 4 told 57, 10 and 13, the damages 5, 0, 0, 0 and the resistances 5, 1, 0, 0, the panel four lines high from the name's place and in the colour of a label under the cursor.
- With the cursor on the wolf's body rather than its label, the mouse picked it for one frame alone, the driver's move, so that the values showed with the label under the cursor.

The claims it bears: docs/re/interface.md, "The labels on Alt (`cWorldView_drawOverheadLabels`, `0x627180`)".

## The labels at the Seraphim's start

**Seen** 2026-11-02 in the running original at the Seraphim's start, Alt held: her label's panel 38 left of her feet and 150 above them, the novice's 37 and 127, the chest's 35 left and 57 above its point.

The claims it bears: docs/re/interface.md, "The labels on Alt (`cWorldView_drawOverheadLabels`, `0x627180`)".

## A cow and a horse in the starting chapel

**Seen** 2026-11-22 for #3418 under the driver of #448: a cow 524 and a horse 551 made peaceful beside the Seraphim in the starting chapel, the stores at `0x4F092A` and `0x4F0A5C` probed; the cow, its flags `0x10`, wrote 22 every 0.3 to 0.35 s for 20 s, standing where it was with the hero and the horse a few cells off, and under Alt bore the walk's boot over its back; the horse, its flags 0, bore none.

The claims it bears: docs/re/interface.md, "The labels on Alt (`cWorldView_drawOverheadLabels`, `0x627180`)".

## The Underworld's gate under Alt

**Seen** 2026-11-22 for #3443 in the running original: the Underworld campaign started from the main menu with a hero of the installation's, its menu offering no new one; `enable_pong_sports` run to make its gate 1180 of `NON_UNIQUE` at 2027,358 and the hero beside it, Alt held; among the barrels' and the hero's labels, a flat dark grey panel 6 pixels wide and 20 high, no text in it, its top left 53 pixels left of and 193 above the pixel of the gate's cell (the driver's `point`), which the frame without Alt lacked.

The claims it bears: docs/re/interface.md, "The labels on Alt (`cWorldView_drawOverheadLabels`, `0x627180`)".

## The info line of the Seraphim's act

**Seen** 2026-11-10 for #2499 in the original under its driver, the Seraphim's `QIS_OnEnter9` run: the act's title came in a crimson band, then a white one edged with crimson, then the orange text alone.

The claims it bears: docs/re/interface.md, "The info lines (`cUI_TextLines`)".

## The fonts that the running original makes

**Seen** 2026-11-26 for #3837 in the running original's log: it made the `cFontTTF2`s AntiquaSSK 13, Carolingia 12, AntiquaSSK 16, Carolingia 20, 16 and 18, and AntiquaSSK 8, each `AA1 FF1`.

The claims it bears: docs/re/interface.md, "The fonts' pen and the kerning (`cFontTTF2`)".

## The pen's lookups in the quest book and a dialogue

**Seen** 2026-11-26 for #3837 under the driver of #448: probes at the pen's lookup (`0x6508A6`, `0x6508EC`), the Seraphim's quest 154 set up and its log's lines written (`setupquest154`, `trigger154`, `talkedbride154`, `schmied154`).
- On the quest book's second page of the quest, 5,000 lookups over three fonts in a second each found the vector empty (its begin and end 0) and took −1, among them the pairs `0x270068` and `0x730027` of a word with an apostrophe after an h in the line of `R01NQ04_LOG_QOFFEN1`.
- That word showed each glyph apart, none over another.
- The dialogues' window, the statue of 50,39's that the scripts' `F_Stein_0010` opens by a `Popup`, drew through the same pen, its 779 lookups in a second −1 too.

The claims it bears: docs/re/interface.md, "The fonts' pen and the kerning (`cFontTTF2`)".

## The wrapped lines of the quest book and a dialogue

**Seen** 2026-11-26 for #3859 under the driver of #448: probes of the layout's test at `0x64EC80` reading the line, the width, the word, the space, the `tmHeight` and the flags; the Seraphim's quest 154 set up and its log written (`setupquest154`, `trigger154`, `talkedbride154`, `schmied154`), the quest book open on its row, and the dialogue of the first novice at her start.
- Each of 92 words of the quest book's page and 47 of the dialogue measured the face's `hdmx` widths at the font's size and 2 a glyph, less 1 a pair.
- The spaces were 5 for the font 1 (`tmHeight` 20), 6 for the font 3 (25) and 7 for the font 6 (28).
- The right page's text took the font 1, the width 300 and the flags `0x2500`; its first paragraph's first line held 8 words, 283 wide, the ninth (16) bringing it to 304, so that it broke there.
- The book's list took the width 284 (the flags `0x100` and `0x300`, the fonts 1 and 5) and its title 316 (the font 6, `0x101` and `0x301`).
- The dialogue's window took the font 3, the width 624 and the flags `0x500` for its name and its text; its first line's words came to 551 and the next word (67) to 624, the width itself, and it broke before that word; the statue's window of 50,39 took the same font, width and flags.

The claims it bears: docs/re/interface.md, "The fonts' pen and the kerning (`cFontTTF2`)" and "The wrapped texts' lines (`cFontTTF2`)".
