#!/usr/bin/env python3
"""The creatures' clips checked by their structure, with no frame (#5750, docs/10 §8).

Purpose: every clip of every creature type's model played on the stand and read through its bones' poses, so that a
clip that does not play, a length that parts from its model's, a loop that does not close or an item that slides in
the hand that holds it shows without a person.
It starts opensacred-game hidden (`--hidden --mute`, its own `--settings` and `--log-file`, `--remote` on a free
port), lists the creature types (`stage list`), and for each type and each clip that its model's listing names
(`stage list TYPE`) shows it on the stand (`stage TYPE --clip CLIP`) and reads its poses at FRAMES equal times from
its start to its end (`stage poses --frames N`) once the stand has drawn it. Each clip is checked by four rules:

1. plays: the clip that the listing names plays on the stand;
2. length: its animation's length is the listing's, within LENGTH seconds;
3. loop: a clip of a looping slot (standing, the fight stance, walking, running: LOOPING) ends in the pose it began
   with: each bone no farther from its start than SLACK times its largest step between two poses in a row, nor than
   CLOSE of the model's size, the largest distance between two of its bones at the start, and turned no more than
   SLACK times its largest turn between two poses in a row, nor than TURN degrees, as most converted loops end about
   a step's motion from their start; the converter's outer halves of the sheared bones (`... scale/shear`) are left
   out, whose rotations part as their products with their bones' stay whole (docs/02 §4.5);
4. grip: an item held keeps one distance from the bone of what holds it (HOLDERS) over the clip, within GRIP of the
   model's size.

A type whose model and items held are an earlier type's is checked as that one (`same_as`). A failure prints its
type, its clip, its rule and how far it is off, with the line that checks the type again.

Usage:
  uv run python -I tools/game/clips.py --out <scratch>/clips                 # every creature type
  uv run python -I tools/game/clips.py --out <scratch>/clips --types 76,77
  uv run python -I tools/game/clips.py --out <scratch>/clips --no-run        # the poses an earlier call left

Each type's listing and poses go into --out as `<type>.json`, beside the game's log: they are data of the converted
assets and stay local (docs/08 §3). The game is the checkout's release build (`cargo build --release -p
opensacred-game`), or --game; its assets the main checkout's, or --assets.
"""

import argparse
import json
import math
import os
import socket
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
CHECKOUT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import remote  # noqa: E402

# The poses of a clip, from its start to its end.
FRAMES = 17
# The slots of the looping actions: standing 1 to 13, the fight stance 14 to 26, walking 27 to 39 and running 40 to
# 52, and the class 13's own 235 to 238 (docs/re/motions.md, "The slots of the actions").
LOOPING = frozenset(range(1, 53)) | frozenset(range(235, 239))
# The tolerances: of a length in seconds, the least of a loop's end as a share of the model's size and in degrees,
# and of an item's distance from its holder's bone as a share of the model's size.
LENGTH = 1e-3
CLOSE = 0.01
TURN = 2.0
SLACK = 2.0
GRIP = 0.01
# The name's end of the converter's outer half of a sheared bone.
SHEARED = ' scale/shear'
# The bone of what holds an item (`npcs::equipping::bones`): a hand's, the back's.
HOLDERS = {'left': 'Bip01 L Hand', 'right': 'Bip01 R Hand', 'back': 'Bip01 Spine2'}
# The seconds that the stand takes at most to draw a creature, and that the game takes to start.
TIMEOUT = 120
# The refusals of `stage poses` while the stand loads or has not drawn its creature.
NOT_YET = ('no stand stands', 'wait staged')


def free_port():
    """A port of 127.0.0.1 that nothing listens on now."""
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        return probe.getsockname()[1]


def again(creature):
    """The line that checks one type again."""
    return f'uv run python -I tools/game/clips.py --out <out> --types {creature}'


def distance(a, b):
    return math.dist(a, b)


def turn(a, b):
    """The angle in degrees between two rotations, quaternions of `x`, `y`, `z`, `w`."""
    dot = abs(sum(x * y for x, y in zip(a, b))) / (math.hypot(*a) * math.hypot(*b) or 1.0)
    return math.degrees(2 * math.acos(min(1.0, dot)))


def size(pose):
    """The model's size at a pose: the largest distance between two of its bones, at least 1."""
    points = [bone['translation'] for bone in pose['bones']]
    lows = [min(point[axis] for point in points) for axis in range(3)] if points else [0, 0, 0]
    highs = [max(point[axis] for point in points) for axis in range(3)] if points else [0, 0, 0]
    return max(1.0, distance(lows, highs))


def looping(slots):
    """Whether a clip of these slots loops: one of them a looping action's (LOOPING)."""
    return any(slot in LOOPING for slot in slots)


def unclosed(poses, scale):
    """What of a looping clip's poses `poses` does not close, of a model of the size `scale`: the bone that ends
    farthest beyond SLACK times its largest step between two poses in a row and CLOSE of the size, and the one turned
    farthest beyond SLACK times its largest turn and TURN degrees."""
    tracks = {}
    for pose in poses:
        for bone in pose['bones']:
            tracks.setdefault(bone['name'], []).append((bone['translation'], bone['rotation']))
    moved = turned = None
    for name, track in tracks.items():
        if name.endswith(SHEARED) or len(track) != len(poses):
            continue
        pairs = list(zip(track, track[1:]))
        step = max(distance(a[0], b[0]) for a, b in pairs)
        wrap = distance(track[-1][0], track[0][0])
        over = wrap - max(SLACK * step, CLOSE * scale)
        if over > 0 and (moved is None or over > moved[0]):
            moved = (over, name, wrap, step)
        step = max(turn(a[1], b[1]) for a, b in pairs)
        wrap = turn(track[-1][1], track[0][1])
        over = wrap - max(SLACK * step, TURN)
        if over > 0 and (turned is None or over > turned[0]):
            turned = (over, name, wrap, step)
    found = []
    if moved:
        _, name, wrap, step = moved
        found.append(f'{name} ends {wrap:.2f} units from its start, {wrap / scale:.1%} of the model, its largest step '
                     f'{step:.2f}')
    if turned:
        _, name, wrap, step = turned
        found.append(f'{name} ends turned {wrap:.1f} degrees from its start, its largest step {step:.1f}')
    return found


def check(listed, poses):
    """The failures of a clip `listed` (an entry of `stage list TYPE`'s clips) by its poses `poses` (`stage poses`'s
    JSON, None where the clip plays nothing): a list of (rule, what is off)."""
    if poses is None or not poses.get('poses'):
        return [('plays', 'the stand shows nothing for it')]
    failures = []
    if abs(poses['length'] - listed['length']) > LENGTH:
        failures.append(('length', f"{poses['length']:.4f} s, its listing's {listed['length']:.4f} s"))
    first = poses['poses'][0]
    scale = size(first)
    if looping(listed['slots']) and len(poses['poses']) > 2:
        failures.extend(('loop', what) for what in unclosed(poses['poses'], scale))
    for index, held in enumerate(first['held']):
        holder = HOLDERS.get(held['on'])
        spans = []
        for pose in poses['poses']:
            bones = {bone['name']: bone for bone in pose['bones']}
            if holder not in bones or index >= len(pose['held']):
                break
            spans.append(distance(pose['held'][index]['translation'], bones[holder]['translation']))
        if spans and max(spans) - min(spans) > GRIP * scale:
            failures.append(('grip', f"{held['item']} on its {held['on']} ({held['bone']}) {min(spans):.2f} to "
                                     f"{max(spans):.2f} units from {holder}"))
    return failures


def exec_json(port, line):
    """A command's JSON output."""
    return remote.call(port, 'opensacred/exec', {'line': line, 'format': 'json'})['output']


def staged_poses(port, creature, clip, frames):
    """The poses of `clip` of `creature` shown on the stand, None where it shows nothing."""
    exec_json(port, f'stage {creature} --clip "{clip}"')
    start = time.monotonic()
    while True:
        try:
            return exec_json(port, f'stage poses --frames {frames}')
        except RuntimeError as error:
            if not any(refusal in str(error) for refusal in NOT_YET):
                return None
            if time.monotonic() - start > TIMEOUT:
                raise TimeoutError(f'the stand drew no creature {creature} playing {clip} in {TIMEOUT} s') from error
        time.sleep(0.02)


def run(game, assets, out, types, frames):
    """Starts the game, writes each type's listing and poses into `out`, and quits."""
    os.makedirs(out, exist_ok=True)
    port = free_port()
    command = [game, '--hidden', '--mute', '--remote', str(port), '--assets', assets, '--settings',
               os.path.join(out, 'settings.toml'), '--log-file', os.path.join(out, 'game.log')]
    process = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        remote.wait(port, TIMEOUT, lambda state: state.get('state') == 'menu', 'the main menu')
        listed = exec_json(port, 'stage list')['creatures']
        wanted = [entry['creature'] for entry in listed if types is None or entry['creature'] in types]
        models = {entry['creature']: entry['model'] for entry in listed}
        seen = {}
        for count, creature in enumerate(wanted, 1):
            listing = exec_json(port, f'stage list {creature}')
            record = {'listing': listing, 'clips': {}}
            for listed_clip in listing['clips']:
                name = listed_clip['name']
                poses = staged_poses(port, creature, name, frames)
                record['clips'][name] = poses
                if len(record['clips']) == 1 and poses and poses['poses']:
                    key = (models[creature], tuple(held['item'] for held in poses['poses'][0]['held']))
                    if key in seen:
                        record = {'listing': listing, 'same_as': seen[key]}
                        break
                    seen[key] = creature
            with open(os.path.join(out, f'{creature}.json'), 'w', encoding='utf-8', newline='') as file:
                json.dump(record, file)
            print(f'{count}/{len(wanted)} creature {creature}: '
                  + (f"as {record['same_as']}" if 'same_as' in record else f"{len(record['clips'])} clips"),
                  flush=True)
    finally:
        try:
            remote.call(port, 'opensacred/exec', {'line': 'quit'})
        except (ConnectionError, RuntimeError):
            pass
        try:
            process.wait(30)
        except subprocess.TimeoutExpired:
            process.kill()


def read(out, types):
    """The types' records that `run` left under `out`, by their types."""
    records = {}
    for name in sorted(os.listdir(out)):
        stem, extension = os.path.splitext(name)
        if extension != '.json' or not stem.isdigit() or (types is not None and int(stem) not in types):
            continue
        with open(os.path.join(out, name), encoding='utf-8') as file:
            records[int(stem)] = json.load(file)
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--out', required=True, help="the directory of the types' poses and the game's log")
    parser.add_argument('--types', help='the creature types to check, by commas; every type by default')
    parser.add_argument('--frames', type=int, default=FRAMES, help=f'the poses of a clip ({FRAMES} by default)')
    exe = 'opensacred-game.exe' if os.name == 'nt' else 'opensacred-game'
    parser.add_argument('--game', default=os.path.join(CHECKOUT, 'target', 'release', exe),
                        help="the game's build: the checkout's release build by default")
    parser.add_argument('--assets', default=os.path.join(CHECKOUT, 'assets') if os.path.isdir(
        os.path.join(CHECKOUT, 'assets')) else os.path.join(CHECKOUT, '..', '..', '..', 'assets'),
                        help="the converted assets: the checkout's, or the main checkout's from a worktree")
    parser.add_argument('--no-run', action='store_true',
                        help="check the poses that an earlier call left under --out, the game not started")
    args = parser.parse_args()
    types = {int(n) for n in args.types.split(',') if n} if args.types else None
    if not args.no_run:
        run(args.game, os.path.abspath(args.assets), args.out, types, args.frames)
    records = read(args.out, types)
    failures, clips, shared = [], 0, 0
    for creature, record in records.items():
        if 'same_as' in record:
            shared += 1
            continue
        for listed in record['listing']['clips']:
            clips += 1
            for rule, what in check(listed, record['clips'].get(listed['name'])):
                failures.append(f"FAIL {creature} {listed['name']} {rule}: {what}\n  again: {again(creature)}")
                print(failures[-1], flush=True)
    print(f'\n{len(records)} types, {shared} of them as an earlier one, {clips} clips: {len(failures)} failures')
    return 1 if failures else 0


if __name__ == '__main__':
    sys.exit(main())
