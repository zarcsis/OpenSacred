# The evidence of docs/re/movement.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The Dwarf's cave mouth

**Seen** 2026-12-12 for #5060 under the driver of #448, in one run of the program: the Dwarf's new game on bronze, the god mode, the zoom 2, the hostile creatures within 10 cells killed by the driver's `kill`, the hero put by the driver's `cell`.
The cave mouth is the trigger `tpreinHQ_HE_3_3_1`'s, its box the one cell 3436,2733 of the ground; `bin/treppe.bin` sends 3436,2731, 3436,2732 and 3436,2733 of the ground to 3436,2731.

The cells by `cell-info`:

| Cells | Ground byte | Flags | `0x636C10`, `0x4EBCA0` for the hero |
|---|---|---|---|
| 3436,2731, 3436,2732 | `0xB1`, a mass | 0 | neither |
| 3436,2733, 3436,2734 | `0xB0` | 0 | both |
| 3435 to 3437,2730, 3435,2731, 3437,2731, 3435,2732, 3435,2733 | `0xB1`, a mass | 0 | neither |
| 3437,2732, 3437,2733, 3435,2734, 3437,2734 | `0xC1`, a mass | 0 | neither |
| 3436,2735, 3437,2735, 3436,2736 | `0x40` | 0 | both |
| 3447,2736 | `0xD2`, a wall | 0 | neither |
| 3446,2736 | `0x31`, a mass | 0 | neither |
| 3447,2737 | `0x40` | 0 | both |

No cell of these has the flag bit 2, so no trigger of the scripts' tree bears on them.

Traced: the cell that the order's search finds before the table (`0x6170DB`: x, y, floor), the event that `0x617030` sends on (`0x617250`: the type `+4`, the point `+0x18`, `+0x1C`, the floor `+0x24`), `0x4F7710` (the walker, the place of four words and the last argument, and its answer), `0x4F8AF0` (its answer), the branch with no way (`0x4FB44A`), each cell of its line (`0x4FB64B`) and its search's way found to the last cell that passed (`0x4FB6A7`).

- The cursor over the pixel of 3436,2733 showed the hand; over those of 3436,2732 and 3436,2731 and over the cave's dark mouth, the arrow.
- Each click on the hand found 3436,2733 of the ground and sent the order to the point 184421,146587, the centre of 3436,2731.
- From 3448,2737, four clicks: each time `0x4F8AF0` answered 0, the line with no way tested 3447,2736 alone, the search to the hero's own cell answered 0, and `0x4F7710` answered 0; the hero stood at 3448,2737.
- From 3433,2745, one click: the same, the line's one cell 3433,2744; the hero stood.
- From 3438,2742: `0x4F7710` answered 1 at the order with no search; at 3437,2739 its search again answered 0, the line with no way ended at 3436,2733 against the target 3436,2731, the search to it answered 1 and `0x4F7710` −1; its next searches, toward 184421,146695 (the centre of 3436,2733), answered 1; on 3436,2733 `OMO-1tpreinHQ_HE_3_3_1` ran and the teleport put the hero at 5863,3886, 1.7 s after the click.
- From 3436,2738: `0x4F7710` answered 1 at the order with no search; at 3436,2735 the same as from 3438,2742, and the teleport 0.8 s after the click.
- From 3448,2737, a click on 3436,2734, which the table lacks: the order's point 184424,146750, in 3436,2734, `0x4F8AF0` answered 1 and `0x4F7710` −1, its next searches toward the cell's centre; the hero ran by 3444,2737, 3440,2738, 3438,2736 and 3436,2735 to 3436,2734 in about 2 s and stood there.

The claims it bears: docs/re/movement.md, "The cursor's point".
