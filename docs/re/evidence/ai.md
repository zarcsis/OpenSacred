# The evidence of docs/re/ai.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## A boss minimummy's blinks

**Seen** 2026-12-08 for #4670 under the driver of #448 (`load all-arts-gladiator`, `god on`, `time 12:00`; the blink's branch `0x4D8FAD` probed with its mode, the teleport `0x54D9D0` traced with its answer, the melee's writes of the sub-states 2 and 1 `0x4E139C` and `0x4E13C4` probed with the creature's AI's state `+0xFC`, the preset `strike` traced, and the creature's states read every 0.2 to 0.3 s):
- at 4133,2657, open grass, a minimummy 342 of level 10 spawned a boss and hostile 2 cells east blinked at its first decision and again some 18 s later; the teleport moved it each time, the melee's write found it in the AI's state 0, it stood idle (0.0, 0.1) and took the Gladiator up again within a second, ran about her (4.6, the moving action) and threw a volley of four daggers from 7 cells (11.1, the action 8), striking no blow hand to hand in 22 s;
- spawned so on the floor of the building at 4122,2648 beside her, it blinked twice in 25 s, the second blink taking it out of the building onto the ground, where it stood idle (0.0) for the 19 s left of the run, she on the building's floor; it struck no blow;
- about that building, the Gladiator put beside it 14 times by the driver's `cell`, it blinked 11 times: the teleport refused 3 points, by the building's walls, and each time the melee's write found it in the AI's state 4, and it struck her hand to hand from 2 cells (the action 3) 3, 2 and 1 times before its next decision blinked it;
- the 8 teleports that moved it each left it in the AI's state 0, where it stood or walked 0.3 to 4 s before it took her up again (4.0, 4.6), and blinked anew where she then stood within its reach.

The claims it bears: docs/re/ai.md, "The dispatch and the common ground" and "The other marks".
