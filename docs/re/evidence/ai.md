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

## The dark elves' arts while they fight a follower

**Seen** 2026-12-08 for #4699 under the driver (docs/03 §3.8): a Seraphim of level 1 imported on bronze, `god on`, a wolf 588 spawned peaceful and immortal beside her and hired (`hire`), then a dark elf 319 of level 2 spawned hostile and immortal 5 cells off.
The strikes were traced (`trace strike`), and the dark elf's order probed after its art's store (`0x4D8101`: the art `+0x120`, the order's target `+0x100`, its own target `+0x104`, the order's point `+0x108` and `+0x10C`, its own place `+0x1C` and `+0x20`).
Its AI's state and target were polled about every 0.5 s (`creatures`), and frames taken while it was in the state 11.

- The wolf struck the dark elf within some 2 s, and the dark elf took the wolf for its target; the hero then walked off.
- At 3250,2511, the hero 8 cells off on open ground: a kick's order made it leave the wolf, it stood beside the hero 1.65 s later and the kick struck him; it then struck the hero hand to hand 6 more times, about once a second, before it struck the wolf again.
- With the hero 8 to 9 cells off inside the chapel by the start (its interior's floor), four orders (a kick, a venom, two `Attacke`s) moved it two cells at most, in the state 11 and its action 10, and none struck the hero.
- With the hero 2 to 3 cells off, the dark elf between him and the wolf: each of 15 kicks struck the hero 0.5 to 0.65 s after its order; 10 `Attacke`s of 13 struck him once 4.4 to 4.7 s after the order, the others not at all; after each it struck the hero hand to hand 0 to 4 more times (once 7, after a bomb) and then the wolf again, `creatures` naming the wolf its target throughout.
- Every bomb 1049 and venom 1052 flew to the wolf: the probe's point stood on the wolf's cell: with the dark elf at 3243,2503 and the wolf at 3245,2504, it lay 106 and 78 on from the dark elf, some 2 and 1.5 cells, the hero 2 cells the other way.
  The frames showed the ball arcing to the wolf and the green pool under it; the pool's strikes, once a second for some 22 s, fell on the wolf alone, the hero 5 cells off untouched.
- A second dark elf at 3297,2529, the hero walked 11 cells off and the wolf staying in the fight: five bombs in a row landed at the wolf.
  Then an `Attacke`'s order with the hero 7 cells off made it walk to him, beside him within 2.7 s, and it struck nothing; a kick ordered 6 s after struck him.
- In all, 91 orders: 32 `Attacke`s, 28 kicks, 18 bombs and 13 venoms, every one with the hero for the order's target, 83 with the wolf for its own; they came 8 to 10 s apart while it fought.
- A 701 of level 2 spawned hostile and immortal took the hero for its target (`0x4D79A6` probed as `0x4D8101`): 10 orders in 40 s, 3 to 7.5 s apart, each aimed at the hero, its point on his cell; each `Attacke` 1002 struck him five times within some 1.3 s of its first blow, each `Hardhit` 1001 once.

The claims it bears: docs/re/ai.md, "The other marks".
