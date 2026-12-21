# The evidence of docs/re/netscript.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## A talking creature's states through its dialogue

**Seen** 2026-12-09 for #4866 under the driver of #448, two runs.
- The setup: the Underworld campaign's start with the shipped Dwarf (`hero06.pax`) on bronze, Vilya (224) 3 cells from him; a click on her body.
- The probes: the AI's state 10 `0x529C60`, and the standing action's sub-states `0x65` (`0x544B7B`) and `0x66` (`0x544DC3`), with the AI's state and sub-state, the action and its sub-state, the slot in play and `+0x200`.
- In the click's tick the state 10 ran once for the hero and once for Vilya, in its sub-state 0, and her dialogue's function ran in the same frame; a reading of the driver's `creatures` right after found her in the state 10's sub-state 2 with the action 7 of the sub-state 1.
- From the next tick on, while the dialogue's window stood and the world's ticks went on, she was in the AI's state 0 with the action 0, its sub-state `0x65` and then `0x66`, playing her slot 177 at the rate 1.4 and starting it again every 1.6 s or so, her `+0x200` `0x90` at the first tick and `0x10` after; the state 10 did not run for her again.

The claims it bears: docs/re/netscript.md, "The talk's start".

## The Dwarf's captain given his dialogue before its entry

**Seen** 2026-12-16 for #5478 under the driver of #448, one run.
- The setup: a new game of the Dwarf in Ancaria on bronze, the tree's cache `bin/TYPE_NPC_ZWERG/DefPos.bin` in place as an earlier run of the original wrote it (`0x4D2`, 1,908 places, 1,020 dialogues' entries, 4,306 cells), its dialogue `dlg_HQDWARF_Romata03` at the place 956.
- The probes, set at the main menu: the loader's cache branch `0x46FE71` and its rebuild `0x46FC67`; the start's run `0x470ABA` with the table's bounds (`+0x755C`, `+0x7560` of the script manager in `ESI`); `SetNPCState`'s gift of a dialogue `0x461F0C` (the index in `ECX`, the creature in `EBP`, the table's bounds by `EBX`) and its taking away `0x461DFF`.
- The load took the cache (`0x46FE71` reached, `0x46FC67` not), and the table held 1,020 entries as the start began.
- The one gift of the start's flow gave creature 38 (the type 297 at 3349,2534) the index 956 while the table held 1,974 entries, the start's own copies 954 of them; nothing was taken away, and the game's log held no line of a dialogue not found.
- Right after the start, the hero 245 cells off at 3470,2779, the driver's `creatures 300` listed creature 38 with the dialogue 956, and quest 1's NPC (694, `res:17437`) with 954.
- With the hero brought to 3353,2536, creature 38 still held 956; a click on him ran `Dialog:dlg_HQDWARF_Romata03` for him and opened his dialogue's window on the branch of its first `IF`, the variable bit 03 not set.
- `QIS_OnEnter1` run again afterwards gave him 956 once more, the table then holding 2,039 entries.

The claims it bears: docs/re/netscript.md, "The tree's load and its tables" and "`SetNPCState`".

## The underworld's statues of `PowerupUW1`

**Seen** 2026-12-21 for #5824 under the driver of #448, one run.
- The setup: the Underworld campaign's start with the shipped Dwarf (`hero06.pax`, the level 29) on bronze, `god on`; the driver's `cell` beside each statue, the hostile creatures there killed by `kill`, a click on the statue's figure, inside its event's box, and the window's OK pressed by `ui press UI_WND_TOOLTIP` on its link.
- The probes: the functions' run `0x46BF40` (its name), the power-up's branch of `Partikel` at `0x4A952B` (its two numbers) and the effects' adder `0x582D50` (the effect, the whole value, the value and the seconds); the game's own log, which names each function it runs and each text's key it builds.
- The statue of `PowerupUW1` at 537,1073, the game's first statue: `PowerupUW1` ran, then `Dialog:Powerup_Statue`, whose key was built as `STATUE_POWERUP_0` alone; no window showed (none in the driver's `ui` nor in the frame), nothing reached the branch or the adder, and the hero's damage multipliers stayed 1.15, 1, 1 and 1.
- The statue of `PowerupUW5` at 396,971: `Dialog:Powerup_StatueUW` with the key `STATUE_POWERUP_05` and its window's link `statueUW_ok`; the OK ran it, the branch took 5 and 60, and the adder the effect 33 of the whole value 5, the value 0 and 60 s, the multipliers unchanged.
- A surface statue of `Powerup2` at 1418,2287: `Dialog:Powerup_Statue` with `STATUE_POWERUP_02` and the link `statue_ok`; the OK gave the effect 33 of the whole value 2 for 60 s, the magic's multiplier 1.5, which was 1 again some 60 s later.
- The statue of `PowerupUW1` at 537,1073 again: `Dialog:Powerup_Statue` with `STATUE_POWERUP_02`, its window the surface statue's of the magic's power-up with the link `statue_ok`; the OK gave the effect 33 of the whole value 2 for 60 s, the magic's multiplier 1.5.
- Then, `statue_powerupUW` at 1 from that statue, the driver's `script Dialog:Powerup_StatueUW` built the key `STATUE_POWERUP_01` and opened no window, a dialogue's function run without its `Popup`; `script statueUW_ok` gave the effect 33 of the whole value 1 for 60 s, the fire's multiplier 1.5.

The claims it bears: docs/re/netscript.md, "The other kinds, the waits and the cinema".
