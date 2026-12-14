# The evidence of docs/re/inventory.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## A whisky barrel dropped, taken again and used

**Seen** 2026-12-13 for #5119 under the driver (docs/03 §3.8), in a Gladiator's new game of the Ancaria campaign on bronze.

- The hero teleported to 4232,2076, beside the whisky supplier (the id 485, of the type 656, at 4235,2074); the driver's `script` ran the supplier's function `Whiskeylieferant`, which made a barrel on the ground beside him.
- A click on the barrel picked it up: the game's log told the item 1080, of the type 6081, taken by the hero; the inventory showed it in the backpack's first column at 15,585.
- A click on it there took it onto the cursor and a click on the ground at 560,200 dropped it: the log told the item 1080 dropped at 4235,2073.
- A click on the barrel on the ground (the driver's `point` at 559,419) picked it up again, the log telling the item 1080 taken.
- A right click on it in the backpack ran its `Use:` function with the item 1080, by the log, and the barrel left the grid.

The claims it bears: docs/re/inventory.md, "6. The cursor's item".
