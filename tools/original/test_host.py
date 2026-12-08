#!/usr/bin/env python3
"""Tests of tools/original/host.py's record of the original's holder (#1398): one original on the machine, a host that
finds a live host's record refuses naming its holder, and a record whose host is gone is taken over; and of
`new-game`'s options (#4474): a difficulty above the levels that the choice offers a new hero is refused.

Example
  uv run python -I -m unittest discover -s tools/original -p "test_*.py"

Dependencies: frida, Pillow (pyproject.toml), as host.py imports them; Windows.
"""
import json, os, subprocess, sys, tempfile, time, unittest
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import host  # noqa: E402


def record(pid, holder='opensacred-test'):
    return {'holder': holder, 'session': None, 'branch': 'infra/1398-original-holder', 'worktree': 'C:/w',
            'pid': pid, 'since': time.time()}


class Holder(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.path = os.path.join(self.dir.name, 'OpenSacred', 'original-holder.json')

    def tearDown(self):
        self.dir.cleanup()

    def held(self):
        with open(self.path, encoding='utf-8') as f:
            return json.load(f)

    def test_a_free_original_is_taken(self):
        mine = record(os.getpid())
        host.claim(mine, self.path)
        self.assertEqual(self.held(), mine)

    def test_a_live_holder_is_named_in_the_refusal(self):
        other = subprocess.Popen([sys.executable, '-I', '-c', 'import time; time.sleep(60)'])
        try:
            host.claim(record(other.pid, 'opensacred-e7'), self.path)
            with self.assertRaises(SystemExit) as refused:
                host.claim(record(os.getpid()), self.path)
            self.assertIn('opensacred-e7', str(refused.exception))
            self.assertIn('infra/1398-original-holder', str(refused.exception))
            self.assertEqual(self.held()['pid'], other.pid)
        finally:
            other.kill()
            other.wait()

    def test_a_record_whose_host_is_gone_is_taken_over(self):
        gone = subprocess.Popen([sys.executable, '-I', '-c', 'pass'])
        gone.wait()
        host.claim(record(gone.pid), self.path)
        mine = record(os.getpid())
        host.claim(mine, self.path)
        self.assertEqual(self.held(), mine)

    def test_a_record_being_written_refuses_and_an_old_unreadable_one_is_taken_over(self):
        os.makedirs(os.path.dirname(self.path))
        Path(self.path).write_bytes(b'')
        with self.assertRaises(SystemExit) as refused:
            host.claim(record(os.getpid()), self.path)
        self.assertIn('right now', str(refused.exception))
        old = time.time() - 2 * host.HOLDER_WRITING
        os.utime(self.path, (old, old))
        mine = record(os.getpid())
        host.claim(mine, self.path)
        self.assertEqual(self.held(), mine)

    def test_a_host_removes_its_own_record_alone(self):
        mine = record(os.getpid())
        host.claim(mine, self.path)
        host.release(dict(mine, since=mine['since'] + 1), self.path)
        self.assertTrue(os.path.exists(self.path))
        host.release(mine, self.path)
        self.assertFalse(os.path.exists(self.path))

    def test_the_holder_reads_as_words(self):
        words = host.holding(record(1234))
        self.assertEqual(words, 'opensacred-test (branch infra/1398-original-holder, worktree C:/w, host pid 1234)')
        unnamed = dict(record(1234), holder=None, session='57b5a8bd')
        self.assertTrue(host.holding(unnamed).startswith('the Claude Code session 57b5a8bd ('))


class NewGame(unittest.TestCase):
    def test_bronze_by_default_and_silver_taken(self):
        options = host.parse_new_game('')
        self.assertEqual((options.hero, options.difficulty), ('seraphim', 'bronze'))
        options = host.parse_new_game('--class dwarf --difficulty silver --name Brok --skip-tutorial')
        self.assertEqual((options.hero, options.difficulty, options.name, options.skip_tutorial),
                         ('dwarf', 'silver', 'Brok', True))

    def test_a_level_a_new_hero_is_not_offered_is_refused(self):
        for level in ('gold', 'platinum', 'niobium'):
            with self.assertRaises(ValueError) as refused:
                host.parse_new_game(f'--difficulty {level}')
            self.assertIn(f'bronze and silver alone, not {level}', str(refused.exception))

    def test_an_unknown_level_or_option_is_refused(self):
        for line in ('--difficulty copper', '--class orc', '--fast'):
            with self.assertRaises(ValueError):
                host.parse_new_game(line)

    def test_the_levels_offered_read_as_words(self):
        self.assertEqual(host.offered(1), 'bronze')
        self.assertEqual(host.offered(2), 'bronze and silver')
        self.assertEqual(host.offered(5), 'bronze, silver, gold, platinum and niobium')


class FakeList:
    """The choice of the hero's difficulty's list as the agent reads it, answering the driver's input as the
    original's does (docs/re/menus.md, "The choice of the hero"): a press within 36 columns right of the bar opens it,
    the open list finds a row under the cursor over the bar's columns and 21 rows from the row 634, 22 apart, and a
    press while it is open chooses the row found and closes it."""

    def __init__(self, levels, chosen=0):
        self.combo = {'class': 'cUI_Combobox', 'rect': [448, 606, 128, 37], 'shown': True, 'open': False,
                      'levels': levels, 'chosen': chosen, 'hovered': -1}
        self.clicks = []

    def choice(self):
        return {'field': 0x134, 'mode': 1, 'figure': 1, 'combo': dict(self.combo)}

    def row(self, x, y):
        return next((i for i in range(self.combo['levels'])
                     if 448 <= x <= 576 and 634 + 22 * i <= y <= 654 + 22 * i), -1)

    def input(self, params):
        c = self.combo
        if 'move' in params:
            c['hovered'] = self.row(*params['move']) if c['open'] else -1
        if 'click' in params:
            x, y = params['click']
            self.clicks.append((x, y))
            if c['open']:
                if c['hovered'] != -1:
                    c['chosen'] = c['hovered']
                c['open'] = False
            elif 576 <= x <= 612 and 606 <= y <= 643:
                c['open'] = True


class ChooseDifficulty(unittest.TestCase):
    def host(self, agent):
        driver = host.Host(SimpleNamespace(game_dir='.'), journal=None)
        driver.agent = agent
        return driver

    def options(self, line):
        return host.parse_new_game(line)

    def test_silver_is_hovered_then_pressed(self):
        agent = FakeList(levels=2)
        said = self.host(agent).choose_difficulty(self.options('--difficulty silver'))
        self.assertEqual(agent.combo['chosen'], 1)
        self.assertFalse(agent.combo['open'])
        self.assertEqual(len(agent.clicks), 2)
        self.assertIn('chosen in the list of bronze and silver', said)

    def test_a_level_chosen_already_is_left(self):
        agent = FakeList(levels=2)
        said = self.host(agent).choose_difficulty(self.options(''))
        self.assertEqual((agent.combo['chosen'], agent.clicks), (0, []))
        self.assertIn('already', said)

    def test_a_level_the_list_does_not_offer_goes_back(self):
        agent = FakeList(levels=1)
        with self.assertRaises(RuntimeError) as refused:
            self.host(agent).choose_difficulty(self.options('--difficulty silver'))
        self.assertIn('offered bronze alone, not silver', str(refused.exception))
        self.assertEqual(agent.clicks, [host.CHOICE_BACK])


if __name__ == '__main__':
    unittest.main()
