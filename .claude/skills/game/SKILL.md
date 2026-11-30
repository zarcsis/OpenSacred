---
name: game
description: Run opensacred-game and drive it yourself - start it hidden with --remote and play it through tools/game/remote.py (its commands, its state, keys, text, clicks, screenshots, the log), or run a one-shot script with --exec. Use to see a change working in the game, to reproduce a bug, to take a screenshot of a scene, or to measure the frame rate.
---

# Running and driving the game

The game is `opensacred-game` (docs/10). It reads the converted assets of `assets/`; in a worktree, point it at the main checkout's with `--assets ../../../assets` (or link `assets` there with a junction).

## Choose the way

- **One shot, nothing to wait on** (a screenshot, a benchmark, a scripted tour): a script on the command line, no server.

  ```bash
  cargo run --release -p opensacred-game -- --assets <assets> --hidden --mute \
    --settings <scratch>/settings.toml --log-file <scratch>/game.log \
    --exec "new-game --class mage; wait ready; go +6,+2; wait arrived; screenshot <scratch>/shot.png; quit"
  ```

  `--script FILE` takes the same commands from a file, a line each, `#` for comments. The process ends with `quit`; read the log file for each command's output (`> line`, then its lines, `ERROR` for a failure). A path inside a command (`screenshot`, `record`, `exec`) reaches the game as written, so give it in Windows' form (`C:/…` or `C:\…`): Git Bash's `/c/…` there lands in `C:\c\…`.
- **Interactive** (look, decide, act again): start the game with `--remote` in the background, then call `tools/game/remote.py` as often as needed.

  ```bash
  cargo run --release -p opensacred-game -- --assets <assets> --remote --hidden --mute \
    --settings <scratch>/settings.toml --log-file <scratch>/game.log      # run_in_background
  uv run python -I tools/game/remote.py wait-state menu        # up, on its main menu
  uv run python -I tools/game/remote.py exec "new-game --class dwarf"
  uv run python -I tools/game/remote.py wait-ready             # loaded, the hero animating, the sectors in place, the models about it drawn
  ```

Always pass `--hidden`, for a one-shot script too, `--mute`, and a `--settings` and `--log-file` in the scratchpad: the default is borderless full screen over the maintainer's desktop, every sound heard, with the maintainer's settings (F11's mode), keys (`controls.toml`, beside the settings), console history and log. `--hidden` keeps the window off the screen, the taskbar and Alt-Tab, while the game draws on and its screenshots are whole, also while the computer is locked (#556); it cannot be shown again, as the game hangs when it is. With `--remote` the window opens without taking the focus.

## What the client does

| Call | What it does |
|---|---|
| `exec "LINE"` | a command of the game; `exec help` lists them, `exec "help go"` explains one; `wait` is for scripts: from the client, use `wait-ready` or `wait-state` |
| `state` (`--json`) | the overlay's values: the state (menu, loading, game, paused), frames, the hero's cell, sector, gait, target, the clock, the zoom, the sectors, the NPCs, objects and entities, the nearest creature's health and level, the hero's level, health and experience, the drops nearest the hero, the compass's targets (each quest, its cell, the creature's name), the version, GPU and window, the run's seed and the game's, whether the scene is ready (`--json` has them all; `exec state` prints the game's own lines) |
| `wait-state menu\|loading\|game\|paused`, `wait-ready` | poll until then, through the game's start too (`--timeout`, 120 s) |
| `key NAME` (`--hold N`) | press and release a key by its place, held N frames (Alt over a screenshot of the items' labels): `Escape`, `Enter`, `F1`…`F6` (the arts' keys), `F7`, `H`, `F11`, `F12`, `Q`, `Backquote` (the console), `ArrowUp`, …, or keys held together: `Control+V` (the console pastes the system's clipboard; it is the maintainer's: keep what it held and put it back) |
| `type "TEXT"` | type text, as into the console |
| `click X Y` (`--button`, `--hold`) | click a pixel of the window: a menu's item, or the ground for the hero to walk there |
| `move X Y`, `wheel N` | the cursor, the wheel (the zoom) |
| `screenshot FILE` | the next frame, waiting until the PNG is written; look at it with Read |
| `logs --after N` | the log's records from number N on |
| `wait-log PATTERN` (`--after N`, `--timeout S`) | wait for a record whose `target: message` matches the regular expression, and print it |
| `call METHOD [JSON]` | any method of the protocol, Bevy's too, with JSON parameters |
| `tools/game/compare.py X,Y …` | with the original running beside it under its driver (the skill `original`), both heroes onto each cell and their creatures compared: the pairs of a type whose level, most health, hostility or rank differ, and the creatures of one game alone (docs/03 §3.7, #574); `compare.py stats --types T,… --levels L,…` makes each type at each level in both and compares their fight values (#587); `tools/game/conformance.py` runs the suites `experience`, `hero`, `stats`, `drops`, `places`, `regeneration`, `strikes`, `arts` and `movement` with PASS or FAIL each (#600) |
| `shell` | the maintainer's, by hand in a terminal (#550): a line a command of the game, `:CALL` one of these (`:state`, `:screenshot FILE`, `:logs` from the last shown, `:follow on`, `:help`), `:quit`; lines piped in run as a script, each echoed as `> line` |

`--port N` before the call talks to a game on another port. Without it the client calls this session's game: under a Claude Code session, `--remote` without a port listens on a port of the session's own, which the game records under the session and its working directory and the client finds there (#1397); outside a session, and for a game given its port, 15702.

The commands most used: `new-game [--class …] [--sector X,Y] [--time HH:MM] [--leave-open]` (the first window and the first tip closed by OK and No more Tips unless `--leave-open`, #1343), `menu`, `quit`, `sector X,Y` (lands near the centre where the hero can walk on), `cell X,Y [FLOOR]` or `cell +DX,+DY [FLOOR]` (the cell itself, whatever it is: a pocket, a building's mass, a floor), `cell-info [X,Y]` (a cell's ground, floors, pocket and occupants), `nearest [X,Y]` (where `sector` would land), `go X,Y` or `go +DX,+DY`, `gait walk|run`, `zoom Z`, `time HH:MM`, `setrain|setfog|setsnow N` (the weather of the intensity N, 0 stopping it; the overlay's `weather` line shows its levels), `setquake N` (the screen shaken by N/3 pixels, falling by 10 a second), `pause on|off` (a still frame without the pause's menu), `creatures [RADIUS]` and `stats [ID]` (as the original's driver prints them, for side-by-side checks), `stashes [RADIUS]` (the hidden stashes about the hero), `spawn TYPE [--at X,Y] [--count N] [--level L] [--rank boss] [--hostile|--peaceful] [--immortal]` (creatures of a type on the cell and the rings about it, whatever the cells are but the hero's, hostile by default as their class is to the heroes, as the original's driver makes them; `creatures` prints the types), `kill [RADIUS]` (the hostile creatures about the hero fall as if it killed them), `item ITEM [--at X,Y] [--level L] [--key K] [--amount N] [--plain]` (an item of an `items.pak` slot thrown by the hero, `state` lists it; `--plain` as its record holds it, made by no item maker), `level L`, `experience N|+N`, `heal [ID] [--to N]` (a creature's health, the hero's by default, to its most or to N), `hire ID` (the creature hired as the hero's follower, as a script's `0x4B` hires it, #1771), `effect EFFECT VALUE [--whole N] [--seconds S] [--art A] [--level L] [--id ID]` (an effect on a creature's fight values, the hero's by default, for S seconds, 60, as the original's driver gives one; `stats` lists them), `god [on|off]` (no damage), `fly [on|off]` (straight through walls and over water), `drop [TIMES]` (the nearest hostile creature drops as if killed), `take` (the hero goes to take the item lying nearest it, as a click on it does), `ride [ID]` (the hero goes to mount the horse ID or the nearest, as a click on it does, and gets off where it rides, #2299), `collect` (the hero collects the items about it, as the bar's Collect button sends it), `talk [ID]` and `answer [N]` (the hero speaks to the creature of a dialogue nearest it, and a button of its window is chosen, or the window told), `script FUNCTION` (a function of the hero's tree runs as the scripts run one, then the timers are listed), `quest set-up|trigger|exit|lose QUEST` (a quest's transition as its records run it), `attack [ID]` (the hero attacks the hostile creature ID, or the nearest, as a left click on it does: in melee, or shooting with a bow or a crossbow), `arts`, `arts learn ART [LEVELS]`, `arts ready`, `arts use ART`, `arts select ART`, `arts make [ART]` (the hero's combat arts, as the original's driver lists them; `use` starts their regeneration as a use would; `make` makes the selected art on the nearest hostile creature, as a right click does), `combos set COMBO ART:LEVEL...`, `combos select COMBO`, `combos make` (the hero's combos: one made, put on the right button, and run on the nearest hostile creature as a right click runs it, #1531), `skills`, `skills learn SKILL [BASE]` (the hero's skills, as the original's driver lists them; one given at a base whatever the points, #1925), `keys on|off` (the keys' help), `overlay on|off`, `log on|off`, `console on|off`, `window windowed W H`, `state`, `record DIR|FILE.mkv N` (into PNGs, or into one Matroska file through FFmpeg, its frames lossless, their times in a text track and the game's sound in FLAC: `ffmpeg -i rec.mkv -fps_mode passthrough frame-%04d.png` takes them out, `ffmpeg -i rec.mkv -map 0:s -f srt -` prints their times, `ffmpeg -i rec.mkv -map 0:a -f f32le sound.raw` the sound's samples, #1226, #1230; a recording of a problem goes to its issue or pull request as an MP4 under 10 MB, cut and cropped to it, its width and height even: `ffmpeg -ss S -t T -i rec.mkv -map 0:v -map 0:a? -vf crop=W:H:X:Y -c:v libx264 -crf 23 -pix_fmt yuv420p -c:a aac problem.mp4`), `benchmark SECONDS`. Prefer a command to a click where one exists: `go` names a cell, a click a pixel.

## Keys of the game

The left button walks the hero, or attacks a foe under the cursor, Ctrl with it strikes at once, the right button on a foe makes the selected combat art, Shift held walks rather than runs (`--hold` it, or `gait walk`), I opens the inventory, L the quest book and M the world map (Esc closes them), Tab held the overview map, Space drinks a healing potion of the belt (Shift the yellow one), Q, W, E and R the purple, blue, green and yellow ones, B gives a healing one to a follower, 1 to 5 choose a weapon set and 6 to 0 an art slot, F1 to F6 put the arts bound to them into the selected slot (over an art of the spells page they bind it), the wheel zooms; Esc pauses under the menu over a game (Options, Save Game, Export, Quit, Continue) or goes back in the menus; H the keys' help in a game (a frame of it lists them all), F7 the overlay, F12 the log, F11 borderless or windowed; the key under Esc the console.

## Rules

- Screenshots, recordings and logs show the converted assets: keep them in the scratchpad, look at them, never commit them, and describe what they show in words. The way out is a frame of a problem, cropped to it, or a recording of it, as short as it needs, attached to its issue or pull request with `gh … --attach` (before and after for a pull request; CLAUDE.md, "Issues and pull requests"; docs/08 §3); never a log, nor a whole screen of the assets for its own sake.
- End the game you started (`exec quit`), or it keeps its port and its record. Two games of one session started in one directory share the record, the later's: start the second from another directory, or give it a port (`--remote 15704`, `--port 15704`); 15703 is the original's driver's. A game ended by force leaves its record, and the client then reports that no game listens on the port it names.
- A click posted to the window from outside (`PostMessage`, `SendKeys`) does not walk the hero: the system reports the cursor leaving a window it is not over. Use the client.
