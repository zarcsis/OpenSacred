# Original driver trace reference

Reference companion to `.agents/skills/original/SKILL.md` and `.agents/skills/original/references/commands.md`: the driver's `trace` commands, record format, instruction probes and presets (`tools/original/agent.js` for the presets and hooks, `tools/original/host.py` for the commands; docs/03 §3.8).
Invoke via `exec "trace PRESET|GROUP|ADDRESS …"`, `exec "untrace NAME|GROUP|all"`, `exec traces`, or JSON-RPC `call original/trace '{"target": …}'`.

## Records, arguments and ABI

Each hooked call emits a log record with target `trace`: the preset or trace name, its arguments or preset-specific fields, its return value (when read), then the performance-counter timestamp in milliseconds (`t … ms`), the flip frame count (`frame …`), the game clock (`HH:MM:SS`), and the thread id (`thread …`).
A trace logs at most 200 calls per second by default (`--limit N`, or a preset's own default such as `sound-event`'s `20`) and emits a dropped-call notice (`N calls not logged (over LIMIT a second)`) on the next second boundary whenever calls were skipped.

Argument kinds (`--args`, `--ret`):

| Kind | Meaning |
|---|---|
| `int`, `uint`, `hex` | 32-bit signed decimal, unsigned decimal, or `0x` hexadecimal |
| `i16`, `u16` | low 16 bits as signed or unsigned decimal |
| `float` | 32-bit IEEE float |
| `ptr` | pointer formatted by Frida |
| `object` | pointer to a game object formatted as `id type TYPE cell X,Y` plus `health CUR/MAX` for creatures (`none` for null, pointer fallback on read failure) |
| `id` | object id resolved through the object table and formatted like `object` (falls back to the numeric id) |
| `cstr` | NUL-terminated C string (`null` for null pointer) |
| `out-float` | pointer argument whose `f32` target is read on return and formatted as `->VALUE` (`null` for null pointer) |

- **Calling conventions (`--abi`):** defaults to `cdecl` for custom address traces; the first argument comes from `ECX` for `thiscall` and `fastcall`, the second from `EDX` for `fastcall`, and remaining arguments from the stack.
- **Return values (`--ret`):** read from `EAX`; a function that returns a float on the x87 stack gives no return value to read.
- **Object filtering (`--ids`):** filters logged calls by the object id at the first argument (`ECX` for `thiscall`/`fastcall`, `args[0]` for `cdecl`/`stdcall`); all calls are logged when omitted.
- **Module exports:** a target may also be `MODULE!EXPORT` (for example `GRANNY.DLL!_GrannySetAnimationParameter@24`), with module-name lookup case-insensitive.

## Instruction probes and safety rules

A probe logs an instruction's state on each reach instead of hooking a call's entry and return:

- `--stack KIND@PLACE,...` reads each listed place on reach: a register (`eax`, `ebx`, `ecx`, `edx`, `esi`, `edi`, `ebp`, `esp`) interpreted as `KIND` (any kind except `double`), an `ESP` byte offset (`KIND@OFFSET`), or memory at `REGISTER+OFFSET` (`KIND@REGISTER+OFFSET`), including `double` (probe-only).
- A plain `trace ADDRESS` with none of `--args`, `--ret`, `--ids` or `--stack` installs a reach probe logging `reached` on every hit.
- Probes never wait for a return and never touch the stack, so they are safe at instructions inside a function; passing `--args`, `--ret` or `--ids` installs a call trace (`onEnter`/`onLeave`), which is valid at a function entry alone (at an interior instruction it treats a local slot as the return address and crashes, as `trace 0x44add7` did with an access violation at 0).
- **5-byte inline hook rule:** a hook overwrites five bytes starting at its address, so an address is safe only where no code jump targets an instruction within the four bytes following it (probing `0x68A72D` overlaps jump target `0x68A731` from `0x68B7B5`; docs/re/evidence/traces.md, "Probe at 0x68A72D overlapping jump target 0x68A731").
- Examples:
  - `trace 0x4dd855 --stack object@esi,double@228,double@140,double@348,double@108` logs a shooter's clip start, end, loops, and Granny's clock as its arrow test reads them (docs/re/fight.md, "The archers").
  - `trace 0x57c65d --stack uint@ebp+0x8,u16@ebp+0x3c,u16@ebp+0x3e,u16@ebp+0x40` logs stats type and the three speeds after skill recomputation.

## Presets and groups

Groups: `fight` (`strike`, `chance`, `death`, `experience`), `drops` (`drop`, `item`), `ai` (`wake`, `look`, `idle`), `doors` (`door-search`, `door`, `trigger-set`, `trigger-reset`), `sound` (`sound-pick`, `sample-file`, `sample-3d-file`, `sample-start`, `sample-3d-start`, `stream`).
`regen` and `sound-event` belong to no group.

| Preset | Group | Function | What it logs |
|---|---|---|---|
| `strike` | `fight` | `0x56B130`, strike resolution (docs/re/fight.md) | attacker (id at event `+8`), defender (creature at `this +4`), health before and after, damage or `no damage` (`spared by the god mode` under `god`) |
| `chance` | `fight` | `0x43EEE0`, hit chance and damage through a resistance (`cdecl`, docs/re/fight.md) | `x`, `y`, `c`, `p`, and the output share `w` (`out-float`) |
| `death` | `fight` | `0x53E7C0`, dead creature's state (on the world's tick while dead; docs/re/ai.md, docs/re/fight.md) | creature and its `level`, once per creature id |
| `experience` | `fight` | `0x57D860`, kill experience (`thiscall`; docs/re/fight.md, "The hero's levels") | `this` (`cCreatureStats*`), victim level (`u16`), killer level (`u16`), killer (`cCreature*`, formatted as signed `int` under #6984), and experience returned |
| `drop` | `drops` | `0x559BF0`, one drop call (docs/re/items.md) | creature (`ECX`), stack arguments `type` (0 any), `bonus`, `value` and `killer` id, plus objects made by `sdk_CREATE` (`0x5FBA40`) during the call (types, and gold amount at `+0x120` for types 5132–5135) |
| `item` | `drops` | `0x5D5080`, item maker (`cdecl`; docs/re/items.md) | first four arguments: `level`, `quality_key`, `type`, and unused integer `0..3` (`type` and 4th arg formatted as `int`/`hex` under #6985); also called for creatures' own items as sectors load |
| `regen` | | `0x562730`, creature regeneration (on the world's tick of every living creature, skipped while dying in AI state 9; docs/re/fight.md, "Health") | creature health when it changes, hero (`--ids [1]`) by default (reads `ECX` as `cCreature*` instead of `cCreatureStats*` under #6983) |
| `wake` | `ai` | `sdk_WAKE` (`0x59F580`, `fastcall`, docs/re/ai.md) | creature (`object`) |
| `look` | `ai` | `0x547070`, hero look-about (`thiscall`, every 0.3 s, docs/re/ai.md) | hero (`object`), argument (`hex`), return (`hex`) |
| `idle` | `ai` | `0x54EA30`, idle action roll (`thiscall`, on hero looks and idle ends, docs/re/ai.md) | creature (`object`) |
| `door-search` | `doors` | `0x4D4800`, creature's search for a door in its way (`fastcall`; docs/re/fight.md, "Doors in the way") | creature (`object`) and integer return (whether a door was found) |
| `door` | `doors` | `0x44BCD0`, object events filtered to doors (types 5650–5766, hero clicks included; docs/re/fight.md, "Doors in the way") | door, event type (`+4`), sender id (`+8`), trigger index (`+0x34`) into the world's table (`0x634150`), and trigger words `+0x04` (mark bit `0x2000`) and `+0x0A` (state) before and after |
| `trigger-set`, `trigger-reset` | `doors` | `0x415F00` and `0x416280`, trigger state set/reset (`thiscall`: bits, propagate flag), which turn a door however it is triggered | trigger id (`+0`), served object id (`+6`), bits, state word (`+0x0A`) before and after |
| `sound-pick` | `sound` | `0x4261D0`, variant pick of a profile's group (`thiscall`, docs/re/sound.md) | `this` (`ptr`), profile index, group index, sound id returned |
| `sound-event` | | `0x67A7A0`, sound manager's events (`thiscall`; docs/re/sound.md, "The play functions and their callers") | `this` (`ptr`) and first four integer arguments; default limit `20`/s (called ~1,500/s during play) |
| `sample-file`, `sample-3d-file` | `sound` | `mss32.dll`'s `_AIL_set_named_sample_file@20` and `_AIL_set_3D_sample_file@8` (`stdcall`) | `sample-file`: `sample` (`ptr`), `name` (`cstr`), `data` (`ptr`), `size` (`uint`) (omits 5th `block` arg); `sample-3d-file`: `sample` (`ptr`), `data` (`ptr`) |
| `sample-start`, `sample-3d-start` | `sound` | `mss32.dll`'s `_AIL_start_sample@4` and `_AIL_start_3D_sample@4` (`stdcall`) | `sample` (`ptr`) |
| `stream` | `sound` | `mss32.dll`'s `_AIL_open_stream@12` (`stdcall`, docs/re/sound.md) | driver (`ptr`), filename (`cstr`), `stream_mem` (`int`), stream handle returned (`ptr`) |

The world-tick and idle presets (`death`, `regen`, `idle`) run a hook callback on every invocation (`0x53E7C0` and `0x562730` on the ~0.1–0.117 s world tick in `0x5375C0`, `0x54EA30` on ~0.3 s hero looks and idle ends): `death` and `regen` filter calls before logging, while `idle` logs every call within its rate limit (filtered to `--ids` when given).
