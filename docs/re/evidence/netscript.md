# The evidence of docs/re/netscript.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## A talking creature's states through its dialogue

**Seen** 2026-12-09 for #4866 under the driver of #448, two runs.
- The setup: the Underworld campaign's start with the shipped Dwarf (`hero06.pax`) on bronze, Vilya (224) 3 cells from him; a click on her body.
- The probes: the AI's state 10 `0x529C60`, and the standing action's sub-states `0x65` (`0x544B7B`) and `0x66` (`0x544DC3`), with the AI's state and sub-state, the action and its sub-state, the slot in play and `+0x200`.
- In the click's tick the state 10 ran once for the hero and once for Vilya, in its sub-state 0, and her dialogue's function ran in the same frame; a reading of the driver's `creatures` right after found her in the state 10's sub-state 2 with the action 7 of the sub-state 1.
- From the next tick on, while the dialogue's window stood and the world's ticks went on, she was in the AI's state 0 with the action 0, its sub-state `0x65` and then `0x66`, playing her slot 177 at the rate 1.4 and starting it again every 1.6 s or so, her `+0x200` `0x90` at the first tick and `0x10` after; the state 10 did not run for her again.

The claims it bears: docs/re/netscript.md, "The talk's start".
