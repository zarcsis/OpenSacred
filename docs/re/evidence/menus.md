# The evidence of docs/re/menus.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The difficulty's list: the modes and the levels offered

**Seen** 2026-12-08 for #4474 under the driver (docs/03 §3.8), its agent reading the choice of the hero (`cUI_Character`, the manager's field `+0x134`): its mode `+0x390`, its figure chosen `+0x1D6`, and its difficulty's combo box `+0x300`, the box's flags `+0x10`, its items of 40 bytes between `+0x78` and `+0x7C` and its level chosen `+0x84`.
In four starts of the original, the Ancaria campaign entered from the main menu by a click at 512,287 and a figure chosen by a click on it:

- Before a figure's click: the mode 0, the figure −1, the box hidden (its flags' bit 0 clear) and holding one level, bronze, chosen.
- After the click on the Dwarf's figure: the mode 1, the figure 3, the box shown with two levels, bronze and silver, bronze chosen.
- After the click on the Seraphim's figure, in another start: the mode 1, the figure 1, the box the same.
- Two new Seraphims, each from a fresh start, whose list the driver opened by the bar's right button and whose Silver it chose (the cursor on Silver's row until the box read it there, then a press) began their games on silver, the game's difficulty `0x182EE44` reading 1 (`state`); a new Seraphim left on bronze began on bronze.

The claims it bears: docs/re/fight.md, "What opens the levels".

## The difficulty's list: where its rows answer the cursor

**Seen** 2026-12-08 for #4474 under the driver (docs/03 §3.8): a new Seraphim chosen on the Ancaria campaign's choice, the list opened by a click at 594,624 on the bar's right button, then the cursor moved by the driver's `move` and the box's row under the cursor (`+0x144`) read 0.25 s after each move.

- Down the column 512: no row from 630 to 633, bronze (0) from 634 to 654, none at 655, silver (1) from 656 to 676, none from 677 to 698.
- Along the row 645: none to the column 447, bronze from 448 to 576, none from 577 to 581.
- Along the row 668, every 6 columns from 420: none to 444, silver from 450 to 576, none from 582 to 606.
- With the cursor at 512,668, Silver's word was pure yellow on a frame.

The claims it bears: docs/re/menus.md, "The choice of the hero".

## The difficulty's list: a press on Back takes the row found before it

**Seen** 2026-12-08 for #4474 under the driver (docs/03 §3.8), its agent reading the combo box as above:

- A new Dwarf chosen, the list opened by a click at 594,624, the cursor moved to 512,668, where the box read the row 1 and Silver's word was yellow; then a click on Back at 415,716, the driver's `click` posting the cursor's move there and the press at once.
  The list closed with silver chosen (`+0x84` 1), the bar showing Silver, and the choice stayed on the screen with Back lit under the cursor; a second click on Back, the list closed, went to the main menu.
- In another start, a new Seraphim chosen and the list open, the cursor moved to 100,100 and left there 0.5 s, the box reading no row (−1); a click there closed the list with bronze still chosen.

The claims it bears: docs/re/menus.md, "The choice of the hero".
