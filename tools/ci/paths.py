#!/usr/bin/env python3
"""Pull-request change classification and fast repository UTF-8/LF checking for CI (#7589;
docs/03-toolchain.md, §5).

  classify BASE HEAD  Prints `rust=true|false`, `deny=true|false` and `tools=true|false` for the
                      files changed between `BASE` and `HEAD`. A PR that only edits documentation
                      (excluding `docs/12-game-reference.md`, validated by `opensacred-game`),
                      `.agents/`, `tools/`, root prose files or non-workflow `.github/` templates
                      sets `rust=false` so CI runs `opensacred-docs`, `gaps`, UTF-8/LF checks and
                      Python unit tests without compiling Bevy.
  utf8                Verifies that every Git-tracked non-binary file (`git ls-files --eol -z`)
                      is valid UTF-8 without a BOM and has LF line endings only (#834).

Example
  uv run --no-project python -I tools/ci/paths.py classify HEAD^1 HEAD
  uv run --no-project python -I tools/ci/paths.py utf8
  uv run --no-project python -I -m unittest discover -s tools/ci -p "test_*.py"

Dependencies: standard library, git.
"""
import argparse, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# Files and directories whose edits cannot affect Rust compilation or runtime tests, except for
# `RUST_DOC_EXCEPTIONS` (generated documentation asserted by Rust tests).
NON_RUST_FILES = {
    'AGENTS.md',
    'CLAUDE.md',
    'CONTRIBUTING.md',
    'PLAN.md',
    'README.md',
    'LICENSE-MIT',
    'LICENSE-APACHE',
    'THIRD-PARTY-NOTICES.md',
    '.editorconfig',
    '.gitattributes',
    '.gitignore',
    '.github/pull_request_template.md',
    '.github/release.yml',
}
NON_RUST_DIRS = (
    'docs/',
    '.agents/',
    'tools/',
    '.github/ISSUE_TEMPLATE/',
)
RUST_DOC_EXCEPTIONS = {
    'docs/12-game-reference.md',
}


def is_non_rust_path(path):
    """Whether a change to `path` alone needs no Rust workspace build."""
    if path in RUST_DOC_EXCEPTIONS:
        return False
    return path in NON_RUST_FILES or path.startswith(NON_RUST_DIRS)


def needs_deny_path(path):
    """Whether a change to `path` can affect `cargo deny check`."""
    return (
        path in {'Cargo.toml', 'Cargo.lock', 'deny.toml', '.github/workflows/ci.yml'}
        or path.endswith('/Cargo.toml')
    )


def classify(paths):
    """Returns `{'rust': bool, 'deny': bool, 'tools': bool}` for changed `paths`."""
    if not paths:
        return {'rust': True, 'deny': True, 'tools': True}
    rust = not all(is_non_rust_path(path) for path in paths)
    deny = any(needs_deny_path(path) for path in paths)
    tools = any(path.startswith('tools/') for path in paths)
    return {'rust': rust, 'deny': deny, 'tools': tools}


def changed_paths(base, head, cwd=ROOT):
    """Paths changed between `base` and `head` in Git, both sides of any rename."""
    result = subprocess.run(
        ['git', 'diff', '--name-only', '-z', '--no-renames', base, head],
        cwd=cwd, capture_output=True, text=True, encoding='utf-8', check=True,
    )
    return [path for path in result.stdout.split('\0') if path]


def check_utf8_lf(root=ROOT):
    """Checks every Git-tracked non-binary file under `root` for UTF-8 without BOM and LF only.

    Returns `(checked_count, bad_paths)`.
    """
    result = subprocess.run(
        ['git', '-C', str(root), 'ls-files', '--eol', '-z'],
        capture_output=True, text=True, encoding='utf-8', check=True,
    )
    checked = 0
    wrong = []
    for record in result.stdout.split('\0'):
        if not record:
            continue
        info, _, path = record.partition('\t')
        if info.startswith('i/-text'):
            continue
        file_path = root / path
        if not file_path.is_file():
            continue
        data = file_path.read_bytes()
        checked += 1
        if data.startswith(b'\xef\xbb\xbf') or b'\r' in data:
            wrong.append(path)
            continue
        try:
            data.decode('utf-8')
        except UnicodeDecodeError:
            wrong.append(path)
    return checked, wrong


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    sub = parser.add_subparsers(dest='command', required=True)
    c = sub.add_parser('classify', help='Classify changed files between two Git revisions')
    c.add_argument('base')
    c.add_argument('head')
    sub.add_parser('utf8', help='Verify all Git-tracked text files are UTF-8 without BOM and LF')
    args = parser.parse_args(argv)

    if args.command == 'classify':
        flags = classify(changed_paths(args.base, args.head))
        for key in ('rust', 'deny', 'tools'):
            print(f'{key}={"true" if flags[key] else "false"}')
        return 0

    checked, wrong = check_utf8_lf()
    if checked <= 300:
        print(f'utf8: expected >300 text files, checked only {checked}', file=sys.stderr)
        return 1
    if wrong:
        print('utf8: files with BOM, CR/CRLF or invalid UTF-8:', file=sys.stderr)
        for path in wrong:
            print(f'  {path}', file=sys.stderr)
        return 1
    print(f'utf8: checked {checked} text files, all UTF-8 without BOM with LF')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
