# The evidence of docs/re/window.md

What runs of the original showed, as docs/re/evidence/README.md tells.

## The net portrait's name bytes

**Seen** 2026-12-15 for #5335 under the driver (docs/03 §3.8): two new games of the Seraphim on bronze in one run of the original, the second made from the main menu after the first; in each, nothing open, a probe at `0x6D9020`, a method of `cUI_NetPortrait`'s table alone (`0x896918`), read the eight words from its `ECX` plus `0x30` for a second.

- The first game: the object at `0x1D6721D0`, its 32 bytes from `+0x30` `42 55 54 54 4F 4E` (the text `BUTTON`), 24 zeros, then `3C 3E` at `+0x4E` and `+0x4F`; the driver's `ui` named the window of the manager's `+0xCC` `BUTTON`.
- The second game: the object at `0x1D8DB778`, its bytes from `+0x30` the text `UI_WND_NETACCOUNT` (17 bytes), 14 zeros, then `43` at `+0x4F`; `ui` named the window `UI_WND_NETACCOUNT`.
- Both were 0 × 0 at (0, 0) and listed shown.

The claims it bears: docs/re/window.md, "The interface's controls".
