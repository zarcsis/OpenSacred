"""Tests for tools/game/conformance.py (`skills_of`, `mirror_skills`, `hero_suite`)."""
import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('conformance', os.path.join(HERE, 'conformance.py'))
conformance = importlib.util.module_from_spec(spec)
spec.loader.exec_module(conformance)


class FakeEndpoint:
    def __init__(self, skills_lines, stats_by_level):
        self.skills_lines = list(skills_lines)
        self.stats_by_level = dict(stats_by_level)
        self.level = 1
        self.commands = []

    def exec(self, line):
        self.commands.append(line)
        if line == 'skills':
            return list(self.skills_lines)
        if line.startswith('skills learn '):
            _, _, skill, base = line.split()
            self.skills_lines.insert(0, f'slot {len(self.skills_lines)}: skill {skill} base {base}')
            return list(self.skills_lines)
        if line.startswith('level '):
            self.level = int(line.split()[1])
            return [f'level {self.level}']
        return []

    def stats(self):
        return self.stats_by_level[self.level]


class FakeReport:
    def __init__(self):
        self.checks = []

    def check(self, suite, passed, message):
        self.checks.append((suite, passed, message))


class HeroSkillsTests(unittest.TestCase):
    def test_skills_of_parses_slots_with_and_without_item_bonuses(self):
        lines = [
            'slot 0: skill 14 base 1',
            'slot 1: skill 2 base 3+2',
            'skill points 0, skills to learn 0',
        ]
        self.assertEqual(conformance.skills_of(lines), [(14, 1), (2, 3)])

    def test_mirror_skills_teaches_missing_and_mismatched_skills(self):
        game = FakeEndpoint(
            ['slot 0: skill 14 base 1', 'skill points 0, skills to learn 1'],
            {},
        )
        original = FakeEndpoint(
            ['slot 0: skill 14 base 1', 'slot 1: skill 2 base 1', 'skill points 0, skills to learn 0'],
            {},
        )
        conformance.mirror_skills(game, original)
        self.assertEqual(game.commands, ['skills', 'skills learn 2 1'])

    def test_hero_suite_mirrors_skills_before_level_checks(self):
        same = {'health': [100, 100], 'A': 10.0, 'D': 10.0}
        game = FakeEndpoint(
            ['skill points 0, skills to learn 2'],
            {1: same, 10: same, 30: same},
        )
        original = FakeEndpoint(
            ['slot 0: skill 14 base 1', 'slot 1: skill 2 base 1', 'skill points 0, skills to learn 0'],
            {1: same, 10: same, 30: same},
        )
        report = FakeReport()
        conformance.hero_suite(game, original, report)
        self.assertEqual(game.commands[:3], ['skills', 'skills learn 14 1', 'skills learn 2 1'])
        self.assertEqual(len(report.checks), 3)
        self.assertTrue(all(passed for _, passed, _ in report.checks))


if __name__ == '__main__':
    unittest.main()
