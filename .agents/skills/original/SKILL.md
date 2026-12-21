---
name: original
description: Run the developer's own original Sacred.exe (GOG 2.28) in the background under Frida and play it through tools/original/host.py and tools/game/remote.py --port 15703 - a new game of a class, saves and loads, keys and clicks, its screen and frames, screenshots, the game's own log and the host's. Use to see how the original behaves (the checks of #227), to compare it with opensacred-game, or to take a screenshot of the original.
---

# Running and driving the original

The original is the developer's own `Sacred.exe` in `OriginalGame/` (a link to the GOG installation), else in the GOG installation that the registry names, as in a worktree (#1556). `tools/original/host.py` starts it under Frida with `tools/original/agent.js` loaded, and serves the game's own remote-control methods on `127.0.0.1:15703` (docs/03 §3.8, #448). The maintainer allowed agent sessions to start it at any time (#448, decision 3): it runs in the background, never takes the focus, never blocks the maintainer's keys and never outlives its host.

## Start and stop

```bash
uv run python -I tools/original/host.py --holder <session> --log-file <scratch>/original.log   # run in the background; one original at a time
uv run python -I tools/game/remote.py --port 15703 wait-state menu           # up, on its main menu
uv run python -I tools/game/remote.py --port 15703 exec "new-game --class seraphim"
uv run python -I tools/game/remote.py --port 15703 wait-ready                # in the world, the first windows closed
uv run python -I tools/game/remote.py --port 15703 exec "save start-seraphim"   # later: exec "load start-seraphim"
uv run python -I tools/game/remote.py --port 15703 click 720 480             # the hero walks there
uv run python -I tools/game/remote.py --port 15703 screenshot <scratch>/menu.png
uv run python -I tools/game/remote.py --port 15703 logs --after 0
uv run python -I tools/game/remote.py --port 15703 exec quit                 # the game closes as its window is closed
```

The host checks `Sacred.exe` against the manifest and refuses to start while a `Sacred.exe` runs or another host holds the original. Before each start it writes `FULLSCREEN : 0`, `SHOWMOVIE : 0` and the three volumes 0 into `Settings.cfg` (keeping the volumes it replaces in `%LOCALAPPDATA%\OpenSacred\original-volumes.json`, which `--sound` writes back), and the window's keys of dgVoodoo2's `dgVoodoo.conf` back to their defaults, and nothing else. It exits with the game's exit code: 0 after `quit`; 4 when its heartbeat stopped for 5 s; 5 when the agent was unloaded; 3 when the game asked DirectDraw for full screen; 6 when `--monitor` names no monitor; a crash's NTSTATUS (as `0xC0000005`), which the journal names in hexadecimal too, passed on as the same 32 bits.
It refuses to start while this Windows session is disconnected, its console another user's: the original then finds no display device and crashes as it starts (#4311); run it once the session is connected again.

Stopping the host's background task ends the game within a second (a job object). A run that hangs is ended by stopping that task, never by killing `Sacred.exe` by hand while the host lives.

One original runs on the machine, whichever worktree starts it. `--holder` names the session or worktree holding the original: while the host runs it records the holder, the session, the branch and the worktree in `%LOCALAPPDATA%\OpenSacred\original-holder.json`, removed as the host ends, and a host started meanwhile refuses with them and how long they have held it (#1398); a record whose host is gone is taken over. When the host refuses, wait until the holder finishes (or coordinate with it where your tool supports peer messaging), never ending another session's original (docs/03 §3.5).

| Option | What it does |
|---|---|
| `--place offscreen` | the window to the right of every monitor (by default): it draws there, and the screenshots are whole |
| `--place behind` | the window at the primary monitor's corner, behind every other window |
| `--sound` | audible: the volumes that the host replaced written back, else the installation's 64 (#1383) |
| `--log-file FILE` | append the records to a file in the scratchpad as well |
| `--keep-captures` | keep the game's `Capture/shotNNNN.tga` and `.jpg` of each screenshot (removed by default once converted) |
| `--no-game-log` | leave out the game's own log (`logPrintf`) |
| `--mute` | the game's volumes 64, so that it plays its sounds (for the sound traces), while the agent mutes the process's audio session in Windows' mixer, unmuted as the game ends (#3944); never `--sound` while the maintainer may hear it |
| `--arg WORD` | a word of `Sacred.exe`'s command line, as `--arg tabblocker` (docs/re/window.md) |
| `--port N` | another port (15703 by default) |
| `--holder NAME` | who holds the original while the host runs, which a host started meanwhile names as it refuses (#1398) |
| `--game-dir DIR`, `--agent FILE` | another installation (`OriginalGame/`, else the registry's GOG one, by default), another agent (`tools/original/agent.js` by default) |
| `--interactive` (`--monitor N`) | the maintainer's play (#551, docs/03 §3.8): the original full screen through dgVoodoo2 on the primary monitor (or the n-th the log lists), scaled with its proportions kept, the maintainer's mouse and keyboard reaching it while it has the foreground; it takes the screen and the focus, so only when the maintainer starts it or asks for it, never for an agent's own check |

## Client commands

`tools/game/remote.py --port 15703` drives the original with the same calls as `opensacred-game` (`state`, `wait-state`, `wait-ready`, `key`, `type`, `click`, `move`, `wheel`, `screenshot`, `logs`, `wait-log`, `exec …`, `shell`), plus `tools/game/compare.py` and `tools/game/conformance.py`.
Read `.agents/skills/original/references/commands.md` for the full reference of client calls, `exec` commands (`new-game`, `export`, `save`/`load`, `ui`, `creatures`, `stats`, `cell`, `cell-info`, `go`/`point`, `god`, `heal`, `hire`, `effect`, `arts`, `combos`, `skills`, `weather`, `pause`, `hold`, `level`, `spawn`, `kill`, `drop`, `item`, `gold`, `wear`, `script`, `time`, `trace`) and interaction notes.

## Rules

- Frames, logs and traces of the original stay in the scratchpad: never in the repository (docs/08 §3). Write what they show in words, the results into the issue they answer and `docs/re/`. A frame of the original beside the game's, cropped to a problem that shows on the screen, or a recording of it, goes to its issue or pull request as an attachment (`gh … --attach`; AGENTS.md, "Issues and pull requests"); logs and traces never.
- The game may overwrite the files it writes itself (`Settings.cfg`, `save/`, `Capture/`, its logs); never touch a file of the manifest, and add nothing to `OriginalGame/` beyond dgVoodoo2's two DLLs and its `dgVoodoo.conf` (docs/03 §3.8).
- The agent hooks the running process alone and carries only addresses, offsets and the original's names (docs/re/window.md): no decompiler output, no code translated from it.
