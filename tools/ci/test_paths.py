#!/usr/bin/env python3
"""Unit tests for tools/ci/paths.py without running git.

Example
  uv run --no-project python -I -m unittest discover -s tools/ci -p "test_*.py"

Dependencies: standard library.
"""
import sys, unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import paths  # noqa: E402


class Classify(unittest.TestCase):
    def test_docs_and_agents_skip_rust_and_deny(self):
        self.assertEqual(
            paths.classify(['AGENTS.md', 'docs/03-toolchain.md', '.agents/skills/audit/SKILL.md']),
            {'rust': False, 'deny': False, 'tools': False},
        )

    def test_tools_skips_rust_and_enables_tools(self):
        self.assertEqual(
            paths.classify(['tools/game/sweep.py', 'tools/README.md']),
            {'rust': False, 'deny': False, 'tools': True},
        )

    def test_generated_game_reference_triggers_rust(self):
        self.assertEqual(
            paths.classify(['docs/12-game-reference.md']),
            {'rust': True, 'deny': False, 'tools': False},
        )

    def test_rust_source_triggers_rust_but_not_deny(self):
        self.assertEqual(
            paths.classify(['crates/opensacred-game/src/main.rs']),
            {'rust': True, 'deny': False, 'tools': False},
        )

    def test_manifests_and_deny_toml_trigger_rust_and_deny(self):
        for changed in ('Cargo.toml', 'Cargo.lock', 'crates/opensacred-game/Cargo.toml', 'deny.toml'):
            self.assertEqual(
                paths.classify([changed]),
                {'rust': True, 'deny': True, 'tools': False},
                changed,
            )

    def test_ci_workflow_triggers_rust_and_deny(self):
        self.assertEqual(
            paths.classify(['.github/workflows/ci.yml']),
            {'rust': True, 'deny': True, 'tools': False},
        )

    def test_empty_change_list_is_conservative(self):
        self.assertEqual(
            paths.classify([]),
            {'rust': True, 'deny': True, 'tools': True},
        )

    def test_unknown_root_file_triggers_rust(self):
        self.assertEqual(
            paths.classify(['build.rs']),
            {'rust': True, 'deny': False, 'tools': False},
        )


if __name__ == '__main__':
    unittest.main()
