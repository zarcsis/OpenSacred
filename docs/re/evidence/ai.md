# The evidence of docs/re/ai.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The spider's leap

**Seen** 2026-12-08 for #4669 under the driver of #448 (`load all-arts-wood-elf`, `god on`, `time 12:00`, `cell 4133,2657`, a ground standing at 0, her hired follower 693 held by the driver's `hold`; the decision `0x4D76C8`, the sub-state 14's entry `0x4E3F78` and its strike `0x4E3FB4` probed with the spider's `+0x84` and `+0xF0`, the throw `0x44DED0` and the preset `strike` traced):
- a spider 71 of level 5 spawned hostile 3 cells east took the leap at four decisions 0.24 to 0.33 s apart, each throw of the velocity `(10·dx, 10·dy, 150)` along the line to her (−751 and −838 for its first, from 3 cells off, −317 and −344 for its last) and of the spins (−13, −6, 14), (1, 13, 10), (−3, −6, 2) and (−14, 1, 13);
- the sub-state 14's first update after each throw found its model 29.4 to 30.8 over the ground (at 0), its second 39.3 to 40.9, and it struck at the first that found it above 30: a blow at her, which the god mode spared, and one at itself in the same update, each time;
- of its five blows at itself three missed and two hit for 19 and 12, the second killing it; between them, at a third of its health, it fled (the AI's state 4.3), came back, struck her once from its band (4.2) and leapt again;
- the Wood Elf's 1006 (`arts make 1006`) at an immortal goblin warrior 76 of level 5 spawned 5 cells east made two spiders of level 1 and the health 25 at it; they leapt and struck it ten times, every blow missing, and themselves ten times, six hits of 4 to 12, which killed both within 6 s of their first blows.

The claims it bears: docs/re/ai.md, "The other marks".

## A boss minimummy's blinks

**Seen** 2026-12-08 for #4670 under the driver of #448 (`load all-arts-gladiator`, `god on`, `time 12:00`; the blink's branch `0x4D8FAD` probed with its mode, the teleport `0x54D9D0` traced with its answer, the melee's writes of the sub-states 2 and 1 `0x4E139C` and `0x4E13C4` probed with the creature's AI's state `+0xFC`, the preset `strike` traced, and the creature's states read every 0.2 to 0.3 s):
- at 4133,2657, open grass, a minimummy 342 of level 10 spawned a boss and hostile 2 cells east blinked at its first decision and again some 18 s later; the teleport moved it each time, the melee's write found it in the AI's state 0, it stood idle (0.0, 0.1) and took the Gladiator up again within a second, ran about her (4.6, the moving action) and threw a volley of four daggers from 7 cells (11.1, the action 8), striking no blow hand to hand in 22 s;
- spawned so on the floor of the building at 4122,2648 beside her, it blinked twice in 25 s, the second blink taking it out of the building onto the ground, where it stood idle (0.0) for the 19 s left of the run, she on the building's floor; it struck no blow;
- about that building, the Gladiator put beside it 14 times by the driver's `cell`, it blinked 11 times: the teleport refused 3 points, by the building's walls, and each time the melee's write found it in the AI's state 4, and it struck her hand to hand from 2 cells (the action 3) 3, 2 and 1 times before its next decision blinked it;
- the 8 teleports that moved it each left it in the AI's state 0, where it stood or walked 0.3 to 4 s before it took her up again (4.0, 4.6), and blinked anew where she then stood within its reach.

The claims it bears: docs/re/ai.md, "The dispatch and the common ground" and "The other marks".
