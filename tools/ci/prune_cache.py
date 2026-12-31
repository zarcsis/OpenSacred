#!/usr/bin/env python3
"""Prunes stale Cargo V2 `build-dir` hash directories before `Swatinem/rust-cache` saves a cache
on `main` (#7589; docs/03-toolchain.md, §5).

Cargo 1.101 stores compiled artifacts in `target/<profile>/build/<package>/<hash>/`. `Swatinem/rust-cache`
removes unknown top-level `<package>` directories, but leaves superseded `<hash>` subdirectories behind
after dependency updates, causing CI caches to grow past GitHub's 10 GB quota.

This script runs each Cargo command given via `--cmd` with `--message-format=json` (all crates already
built, so Cargo replies from fingerprints), collects every `(package, hash)` directory referenced by
`compiler-artifact` and `build-script-executed` messages under `<target-dir>/<profile>/build`, and
removes all other 16-hex-digit `<hash>` subdirectories. If any command fails or yields no active hashes,
nothing is deleted.

Example
  uv run --no-project python -I tools/ci/prune_cache.py --profile debug \\
      --cmd "cargo test --workspace --no-run"
  uv run --no-project python -I -m unittest discover -s tools/ci -p "test_*.py"

Dependencies: standard library, cargo.
"""
import argparse, json, os, re, shlex, shutil, subprocess, sys
from pathlib import Path

HASH_RE = re.compile(r'^[0-9a-f]{16}$')


def active_hashes_from_json(lines, build_dir):
    """Extracts `(package, hash)` pairs referenced under `build_dir` from Cargo JSON messages."""
    root = Path(build_dir).resolve()
    active = set()
    for raw in lines:
        raw = raw.strip()
        if not raw.startswith('{'):
            continue
        try:
            message = json.loads(raw)
        except json.JSONDecodeError:
            continue
        reason = message.get('reason')
        candidates = []
        if reason == 'compiler-artifact':
            candidates.extend(message.get('filenames') or ())
            executable = message.get('executable')
            if executable:
                candidates.append(executable)
        elif reason == 'build-script-executed':
            out_dir = message.get('out_dir')
            if out_dir:
                candidates.append(out_dir)
        for item in candidates:
            try:
                rel = Path(item).resolve().relative_to(root)
            except ValueError:
                continue
            if len(rel.parts) >= 2 and HASH_RE.fullmatch(rel.parts[1]):
                active.add((rel.parts[0], rel.parts[1]))
    return active


def dir_size(path):
    """Total size in bytes of files beneath `path`."""
    total = 0
    for root, _, files in os.walk(path):
        for name in files:
            try:
                total += os.stat(os.path.join(root, name)).st_size
            except OSError:
                pass
    return total


def prune_build_dir(build_dir, active, dry_run=False):
    """Removes `<pkg>/<hash>` directories under `build_dir` not in `active`.

    Returns `(kept, removed, freed_bytes)`. Does nothing if `build_dir` does not exist or `active`
    is empty.
    """
    root = Path(build_dir)
    if not root.is_dir() or not active:
        return 0, 0, 0
    kept = 0
    removed = 0
    freed = 0
    for pkg_entry in sorted(root.iterdir()):
        if not pkg_entry.is_dir():
            continue
        pkg = pkg_entry.name
        remaining = 0
        for hash_entry in sorted(pkg_entry.iterdir()):
            if not hash_entry.is_dir() or not HASH_RE.fullmatch(hash_entry.name):
                remaining += 1
                continue
            if (pkg, hash_entry.name) in active:
                kept += 1
                remaining += 1
            else:
                freed += dir_size(hash_entry)
                removed += 1
                if not dry_run:
                    shutil.rmtree(hash_entry, ignore_errors=True)
        if remaining == 0 and not dry_run:
            try:
                pkg_entry.rmdir()
            except OSError:
                pass
    return kept, removed, freed


def run_cargo_json(command, cwd=None):
    """Runs `command` with `--message-format=json`, returning `(returncode, stdout_lines, stderr)`."""
    tokens = shlex.split(command)
    if not tokens:
        return 1, [], 'empty command'
    if not any(t.startswith('--message-format') for t in tokens):
        tokens.append('--message-format=json')
    result = subprocess.run(
        tokens, cwd=cwd, capture_output=True, text=True, encoding='utf-8', errors='replace'
    )
    return result.returncode, result.stdout.splitlines(), result.stderr


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--target-dir', type=Path, default=Path(os.environ.get('CARGO_TARGET_DIR', 'target')),
                        help='Cargo target directory (defaults to $CARGO_TARGET_DIR or target)')
    parser.add_argument('--profile', required=True, help='Cargo profile subdirectory (e.g. debug, dist)')
    parser.add_argument('--cmd', action='append', required=True,
                        help='Cargo command to inspect with --message-format=json (may be repeated)')
    parser.add_argument('--dry-run', action='store_true', help='Report stale hashes without deleting them')
    args = parser.parse_args(argv)

    build_dir = args.target_dir / args.profile / 'build'
    if not build_dir.is_dir():
        print(f'prune_cache: {build_dir} does not exist; nothing to prune')
        return 0

    active = set()
    for command in args.cmd:
        code, lines, stderr = run_cargo_json(command)
        if code != 0:
            print(f'::warning::prune_cache: `{command}` failed (exit {code}); skipping prune', file=sys.stderr)
            if stderr.strip():
                print(stderr.strip()[-1000:], file=sys.stderr)
            return 0
        active |= active_hashes_from_json(lines, build_dir)

    if not active:
        print('::warning::prune_cache: no active build-dir hashes found; skipping prune', file=sys.stderr)
        return 0

    kept, removed, freed = prune_build_dir(build_dir, active, dry_run=args.dry_run)
    action = 'would remove' if args.dry_run else 'removed'
    print(f'prune_cache: kept {kept} active hashes, {action} {removed} stale hashes '
          f'({freed / 1_000_000:.1f} MB) in {build_dir}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
