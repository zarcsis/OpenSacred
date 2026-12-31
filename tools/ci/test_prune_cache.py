#!/usr/bin/env python3
"""Unit tests for tools/ci/prune_cache.py without running cargo.

Example
  uv run --no-project python -I -m unittest discover -s tools/ci -p "test_*.py"

Dependencies: standard library.
"""
import json, sys, tempfile, unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import prune_cache  # noqa: E402


class ActiveHashesFromJson(unittest.TestCase):
    def test_extracts_artifacts_executables_and_build_scripts(self):
        with tempfile.TemporaryDirectory() as tmp:
            build = Path(tmp) / 'target' / 'debug' / 'build'
            build.mkdir(parents=True)
            lines = [
                'non-json cargo status line',
                json.dumps({
                    'reason': 'compiler-artifact',
                    'filenames': [
                        str(build / 'bevy_pbr' / '0123456789abcdef' / 'out' / 'libbevy_pbr.rlib'),
                        str(build / 'bevy_pbr' / '0123456789abcdef' / 'out' / 'libbevy_pbr.rmeta'),
                    ],
                    'executable': str(build / 'crc32fast' / 'fedcba9876543210' / 'out' / 'build_script_build'),
                }),
                json.dumps({
                    'reason': 'build-script-executed',
                    'out_dir': str(build / 'crc32fast' / 'aaaaaaaaaaaaaaaa' / 'out'),
                }),
                json.dumps({
                    'reason': 'compiler-artifact',
                    'filenames': [str(Path(tmp) / 'elsewhere' / 'foo' / '1111111111111111' / 'out' / 'a')],
                }),
                json.dumps({'reason': 'build-finished', 'success': True}),
            ]
            active = prune_cache.active_hashes_from_json(lines, build)
            self.assertEqual(active, {
                ('bevy_pbr', '0123456789abcdef'),
                ('crc32fast', 'fedcba9876543210'),
                ('crc32fast', 'aaaaaaaaaaaaaaaa'),
            })


class PruneBuildDir(unittest.TestCase):
    def test_removes_only_stale_hex_hashes_and_empty_packages(self):
        with tempfile.TemporaryDirectory() as tmp:
            build = Path(tmp) / 'build'
            keep = build / 'bevy_pbr' / '0123456789abcdef' / 'out'
            stale = build / 'bevy_pbr' / '1111111111111111' / 'out'
            dead_pkg = build / 'old-crate' / '2222222222222222' / 'out'
            non_hash = build / 'bevy_pbr' / 'not-a-hash'
            for directory in (keep, stale, dead_pkg, non_hash):
                directory.mkdir(parents=True)
            (keep / 'lib.rlib').write_bytes(b'k' * 100)
            (stale / 'lib.rlib').write_bytes(b's' * 250)
            (dead_pkg / 'lib.rlib').write_bytes(b'd' * 150)
            (non_hash / 'note.txt').write_bytes(b'x' * 10)

            active = {('bevy_pbr', '0123456789abcdef')}
            kept, removed, freed = prune_cache.prune_build_dir(build, active, dry_run=True)
            self.assertEqual((kept, removed, freed), (1, 2, 400))
            self.assertTrue(stale.exists())
            self.assertTrue(dead_pkg.exists())

            kept, removed, freed = prune_cache.prune_build_dir(build, active, dry_run=False)
            self.assertEqual((kept, removed, freed), (1, 2, 400))
            self.assertTrue(keep.exists())
            self.assertTrue(non_hash.exists())
            self.assertFalse(stale.parent.exists())
            self.assertFalse((build / 'old-crate').exists())

    def test_empty_active_set_deletes_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            build = Path(tmp) / 'build'
            entry = build / 'foo' / '0123456789abcdef'
            entry.mkdir(parents=True)
            self.assertEqual(prune_cache.prune_build_dir(build, set()), (0, 0, 0))
            self.assertTrue(entry.exists())


if __name__ == '__main__':
    unittest.main()
