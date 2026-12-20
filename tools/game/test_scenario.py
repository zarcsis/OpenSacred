#!/usr/bin/env python3
"""Tests of tools/game/scenario.py (#5773), which need no game: the format read from TOML and JSON and its refusals,
the matrix's cases, the script compiled, and the checks of a run written here as its events.

Example
  uv run python -I -m unittest discover -s tools/game -p "test_*.py"

Dependencies: the standard library.
"""
import io, json, math, os, shutil, sys, tempfile, tomllib, unittest
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scenario  # noqa: E402

TOML = '''
[scenario]
name = "strikes"

[run]
game = "--class seraphim"
seed = 5474
events = ["fight"]

[matrix]
level = [1, 10]

[script]
steps = [
  "level {level}",
  { run = "spawn 76 --at +1,+0 --level {level} --hostile", as = "goblin" },
  "wait steps 625",
  { frame = "after" },
  { run = "god on", as = "end" },
]

[select.blows]
event = "fight strike"
where = { attacker = "$goblin.made.0" }
after = "goblin"
before = "end"

[[expect]]
name = "strikes"
of = "blows"
count = { min = 3 }

[[expect]]
name = "level"
json = "goblin.level"
equals = "{level}"
'''


def base(**changes):
    """A small scenario's data, with `changes` laid over its tables."""
    data = {
        'scenario': {'name': 'small'},
        'run': {'seed': 1},
        'script': {'steps': ['zoom 2', {'run': 'spawn 76', 'as': 'made'}, {'run': 'heal', 'as': 'healed'}]},
        'expect': [{'name': 'kills', 'event': 'fight death', 'count': 0}],
    }
    for table, value in changes.items():
        data[table] = value
    return data


def case_of(data):
    return scenario.cases(scenario.read(data, 'test'))[0]


class Run:
    """A run written as a run's directory holds it: a `command` record a line of the compiled script, in order,
    the labelled steps' outputs, and the events pushed between them at the times set."""

    def __init__(self, case, outputs=None, failed=()):
        self.dir = tempfile.mkdtemp(prefix='scenario-test-')
        self.case, self.compiled = case, scenario.compile_case(case, self.dir)
        self.outputs, self.failed = outputs or {}, set(failed)
        self.labels = {line: label for label, line in self.compiled['labels'].items()}
        self.events, self.time, self.next = [], 0.0, 0

    def at(self, time):
        self.time = time
        return self

    def push(self, kind, name, **fields):
        self.events.append({'seq': len(self.events) + 1, 'time': self.time, 'kind': kind, 'name': name, **fields})
        return self

    def to(self, label=None):
        """The records of the lines up to the label's, all where none is named."""
        end = self.compiled['labels'][label] + 1 if label else len(self.compiled['lines'])
        while self.next < end:
            line, label_here = self.compiled['lines'][self.next], self.labels.get(self.next)
            if label_here in self.failed:
                self.push('command', 'failed', line=line, error='refused')
            else:
                self.push('command', 'ran', line=line, output=self.outputs.get(label_here, []))
            self.next += 1
        return self

    def write(self, log=None):
        with open(os.path.join(self.dir, 'events.jsonl'), 'w', encoding='utf-8', newline='') as f:
            for event in self.events:
                f.write(json.dumps(event) + '\n')
        with open(os.path.join(self.dir, 'scenario.json'), 'w', encoding='utf-8', newline='') as f:
            json.dump(self.case, f)
        if log is not None:
            with open(os.path.join(self.dir, 'game.log'), 'w', encoding='utf-8', newline='') as f:
                f.write(log)
        return self.dir


class Dirs(unittest.TestCase):
    """Removes the runs' directories that a test wrote."""

    def setUp(self):
        self.runs = []

    def tearDown(self):
        for run in self.runs:
            shutil.rmtree(run.dir, ignore_errors=True)

    def run_of(self, case, outputs=None, failed=()):
        run = Run(case, outputs, failed)
        self.runs.append(run)
        return run

    def checks(self, run_dir, case, **options):
        return {item['name']: item for item in scenario.check(run_dir, case, **options)['checks']}


class Reading(unittest.TestCase):
    def test_toml_and_json_read_alike(self):
        from_toml = scenario.read(tomllib.loads(TOML), 'x')
        from_json = scenario.read(json.loads(json.dumps(tomllib.loads(TOML))), 'x')
        self.assertEqual(from_toml, from_json)
        self.assertEqual(from_toml['run']['step'], 16)
        self.assertEqual(from_toml['steps'][1], {'run': 'spawn 76 --at +1,+0 --level {level} --hostile',
                                                 'as': 'goblin', 'fails': False})
        self.assertEqual(from_toml['steps'][3], {'frame': 'after'})

    def test_a_file_reads_by_its_extension(self):
        directory = tempfile.mkdtemp(prefix='scenario-test-')
        try:
            for name, text in (('a.toml', TOML), ('a.json', json.dumps(tomllib.loads(TOML)))):
                path = os.path.join(directory, name)
                with open(path, 'w', encoding='utf-8', newline='') as f:
                    f.write(text)
                self.assertEqual(scenario.load(path)['name'], 'strikes')
        finally:
            shutil.rmtree(directory)

    def test_each_refusal_names_where_and_why(self):
        steps = base()['script']['steps']
        refused = [
            (base(run={'seed': 1, 'speed': 2}), '[run]: unknown key speed'),
            (base(run={}), '[run]: no seed'),
            (base(scenario={'name': 'Small'}), 'not of [a-z0-9-]+'),
            (base(script={'steps': steps + ['heal $made.id']}), 'a reference in a step'),
            (base(script={'steps': steps + ['exec a.txt']}), "exec is the runner's"),
            (base(script={'steps': steps + ['quit']}), "quit is the runner's"),
            (base(script={'steps': steps + ['events on clip']}), "events is the runner's"),
            (base(script={'steps': steps + ['save "my hero"']}), 'a quoted word with a blank'),
            (base(script={'steps': steps + ['level {level}']}), '{level} names no value'),
            (base(script={'steps': steps + [{'run': 'heal', 'as': 'made'}]}), 'the label made twice'),
            (base(expect=[{'name': 'a', 'event': 'fight death', 'after': 'nowhere', 'count': 0}]),
             'nowhere names no step'),
            (base(expect=[{'name': 'a', 'event': 'fight death', 'count': 0}] * 2), 'the name a twice'),
            (base(expect=[{'name': 'a', 'event': 'fight death', 'count': 0, 'each': {}}]), 'not one check'),
            (base(expect=[{'name': 'a', 'event': 'fight death', 'each': {'type': {'nearly': 1}}}]),
             'unknown key nearly'),
            (base(expect=[{'name': 'a', 'json': 'made.name', 'equals': 'a goblin'}]), 'a string with a blank'),
            (base(expect=[{'name': 'a', 'json': 'gone.id', 'equals': 1}]), '$gone.id names no step'),
            (base(expect=[{'name': 'a', 'event': 'fight death', 'measure': 'gap'}]), 'nothing to compare with'),
            (base(expect=[{'name': 'a', 'event': 'fight death', 'measure': 'gap', 'min': 1, 'within': 2}]),
             'within: without near or against'),
            (base(expect=[{'name': 'a', 'rows': 'made.list', 'after': 'made', 'count': 1}]), 'for events alone'),
            (base(expect=[{'name': 'a', 'json': 'made.id', 'event': 'fight death', 'equals': 1}]),
             'json takes no selection'),
            (base(expect=[{'name': 'a', 'count': 1}]), 'no event or rows to check'),
        ]
        for data, message in refused:
            with self.subTest(message=message):
                with self.assertRaises(scenario.ScenarioError) as raised:
                    scenario.read(data, 'file.toml')
                self.assertIn(message, str(raised.exception))
                self.assertTrue(str(raised.exception).startswith('file.toml: '))

    def test_the_matrix_makes_a_case_of_each_combination_its_values_put_in(self):
        data = tomllib.loads(TOML)
        data['matrix']['class'] = ['mage', 'dwarf']
        found = scenario.cases(scenario.read(data, 'x'))
        self.assertEqual([case['case'] for case in found],
                         ['strikes-level=1-class=mage', 'strikes-level=1-class=dwarf',
                          'strikes-level=10-class=mage', 'strikes-level=10-class=dwarf'])
        self.assertEqual(found[2]['steps'][0]['run'], 'level 10')
        # A string that is one placeholder alone takes the value, a number staying a number.
        self.assertEqual(found[2]['expect'][1]['equals'], 10)
        self.assertEqual(scenario.cases(scenario.read(base(), 'x'))[0]['case'], 'small')


class Compiling(unittest.TestCase):
    def test_the_script_runs_the_steps_between_the_runners_lines(self):
        case = scenario.cases(scenario.read(tomllib.loads(TOML), 'x'))[1]
        run_dir = os.path.join('C:\\', 'runs', 'strikes-level=10')
        compiled = scenario.compile_case(case, run_dir)
        self.assertEqual(compiled['lines'], [
            'events on command fight', 'wait ready', 'state', 'level 10',
            'spawn 76 --at +1,+0 --level 10 --hostile', 'wait steps 625',
            f'screenshot {os.path.join(run_dir, "frames", "after.ppm")}', 'god on', 'state', scenario.END_WAIT])
        self.assertEqual(compiled['labels'], {'_start': 2, 'goblin': 4, 'end': 7, '_end': 8})
        self.assertEqual(compiled['steps'], [None, None, None, 0, 1, 2, 3, 4, None, None])
        args = compiled['args']
        for option, value in (('--seed', '5474'), ('--fixed-step', '16'), ('--width', '1920'), ('--height', '1080'),
                              ('--class', 'seraphim'), ('--script', os.path.join(run_dir, 'script.txt'))):
            self.assertEqual(args[args.index(option) + 1], value)
        self.assertIn('--hidden', args)
        self.assertIn('--mute', args)

    def test_a_scenario_of_the_menu_waits_for_no_game_and_quotes_a_path_with_a_blank(self):
        case = case_of(base(script={'steps': [{'frame': 'menu'}]}))
        compiled = scenario.compile_case(case, 'C:\\my runs\\small')
        self.assertEqual(compiled['lines'][:2], ['events on command', 'state'])
        self.assertEqual(compiled['lines'][2], f'screenshot "{os.path.join("C:\\my runs\\small", "frames", "menu.ppm")}"')


class ReadingARun(Dirs):
    def test_the_records_name_the_steps_and_a_label_reads_its_output(self):
        case = case_of(base(expect=[{'name': 'made', 'json': 'made.made.0', 'equals': '7v1'}]))
        run = self.run_of(case, outputs={'made': {'made': ['7v1']}})
        checks = self.checks(run.to().write(), case)
        self.assertEqual(checks['made']['status'], 'PASS')
        self.assertEqual(checks['made']['measured'], '7v1')
        self.assertEqual(len(checks), 1)

    def test_a_line_that_differs_or_a_run_that_ends_early_fails(self):
        case = case_of(base(expect=[]))
        run = self.run_of(case)
        run.to('made')
        run.events[-1]['line'] = 'spawn 77'
        checks = self.checks(run.write(), case)
        self.assertEqual(checks['line 4: spawn 76']['status'], 'FAIL')
        self.assertIn('spawn 77', checks['line 4: spawn 76']['detail'])
        run = self.run_of(case)
        checks = self.checks(run.to('made').write(), case)
        self.assertEqual(checks['line 5: heal']['detail'], 'the run ended before it')

    def test_a_lost_event_or_a_hold_given_up_marks_the_run_not_deterministic(self):
        case = case_of(base(expect=[]))
        run = self.run_of(case)
        self.assertTrue(scenario.check(run.to().write(log='INFO all well\n'), case)['deterministic'])
        run = self.run_of(case)
        run.to()
        run.events[3]['seq'] += 1
        for event in run.events[4:]:
            event['seq'] += 1
        self.assertFalse(scenario.check(run.write(), case)['deterministic'])
        run = self.run_of(case)
        log = 'WARN opensacred_game::fixed_step: fixed step: held 10 s by sectors; the steps run on\n'
        self.assertFalse(scenario.check(run.to().write(log=log), case)['deterministic'])


def deaths(*expects):
    return base(expect=list(expects))


class Checks(Dirs):
    def run_with_deaths(self, case, outputs=None):
        """Deaths of the types 76 at 1 s and 2 s before the step `made`, 77 at 3 s, 76 at 4 s and 78 at 6 s after it,
        and 79 at 7 s after `healed`."""
        run = self.run_of(case, outputs)
        run.to('_start').at(1).push('fight', 'death', type=76).at(2).push('fight', 'death', type=76)
        run.to('made').at(3).push('fight', 'death', type=77, hostile=True).at(4).push('fight', 'death', type=76)
        run.at(6).push('fight', 'death', type=78, hostile=False)
        run.to('healed').at(7).push('fight', 'death', type=79)
        return run.to().write()

    def test_count_exact_bounded_and_none_until(self):
        case = case_of(deaths(
            {'name': 'all', 'event': 'fight death', 'count': 6},
            {'name': 'after', 'event': 'fight death', 'after': 'made', 'count': {'min': 3, 'max': 4}},
            {'name': 'between', 'event': 'fight death', 'after': 'made', 'before': 'healed', 'count': 3},
            {'name': 'type 76', 'event': 'fight death', 'where': {'type': 76}, 'count': 3},
            {'name': 'none of 79 until 78', 'event': 'fight death', 'where': {'type': 79},
             'until': {'event': 'fight death', 'where': {'type': 78}}, 'count': 0},
            {'name': 'too few', 'event': 'fight death', 'count': {'min': 7}},
        ))
        checks = self.checks(self.run_with_deaths(case), case)
        self.assertEqual({name: item['status'] for name, item in checks.items()},
                         {'all': 'PASS', 'after': 'PASS', 'between': 'PASS', 'type 76': 'PASS',
                          'none of 79 until 78': 'PASS', 'too few': 'FAIL'})

    def test_a_window_whose_end_never_comes_fails(self):
        case = case_of(deaths({'name': 'until', 'event': 'fight death',
                               'until': {'event': 'fight death', 'where': {'type': 99}}, 'count': 0}))
        checks = self.checks(self.run_with_deaths(case), case)
        self.assertEqual(checks['until']['status'], 'FAIL')
        self.assertIn('never met', checks['until']['detail'])

    def test_first_and_its_time_and_each(self):
        case = case_of(deaths(
            {'name': 'first', 'event': 'fight death', 'after': 'made', 'first': {'type': 77}, 'first_by': 0.5},
            {'name': 'first late', 'event': 'fight death', 'after': 'made', 'first': {'type': 77},
             'first_by': 0.25},
            {'name': 'first other', 'event': 'fight death', 'after': 'made', 'first': {'type': 76}},
            {'name': 'each', 'event': 'fight death', 'where': {'type': {'min': 77}}, 'each': {'type': {'max': 79}}},
            {'name': 'each fails', 'event': 'fight death', 'each': {'type': 76}},
            {'name': 'each of none', 'event': 'fight death', 'where': {'type': 1}, 'each': {'type': 1}},
        ))
        run = self.run_of(case)
        run.to('_start').at(2.5).push('fight', 'death', type=76)
        run.to('made')
        made_time = run.events[-1]['time']
        run.at(made_time + 0.4).push('fight', 'death', type=77).at(5).push('fight', 'death', type=79)
        checks = self.checks(run.to().write(), case)
        self.assertEqual({name: item['status'] for name, item in checks.items()},
                         {'first': 'PASS', 'first late': 'FAIL', 'first other': 'FAIL', 'each': 'PASS',
                          'each fails': 'FAIL', 'each of none': 'FAIL'})

    def test_order_meets_each_in_turn(self):
        steps = [{'event': 'fight death', 'where': {'type': 77}}, {'event': 'fight death', 'where': {'type': 78}}]
        case = case_of(deaths({'name': 'in order', 'order': steps},
                              {'name': 'reversed', 'order': steps[::-1]},
                              {'name': 'before made', 'before': 'made', 'order': steps}))
        checks = self.checks(self.run_with_deaths(case), case)
        self.assertEqual(checks['in order']['status'], 'PASS')
        self.assertEqual(checks['reversed']['status'], 'FAIL')
        self.assertEqual(checks['before made']['status'], 'FAIL')

    def test_paths_matchers_and_references(self):
        outputs = {'made': {'made': ['7v1'], 'creatures': [{'id': '7v1', 'level': 10, 'hostile': True},
                                                           {'id': '8v1', 'level': 3, 'hostile': False}]}}
        case = case_of(deaths(
            {'name': 'by reference', 'rows': 'made.creatures', 'where': {'id': '$made.made.0'}, 'count': 1},
            {'name': 'last', 'json': 'made.creatures.-1.id', 'equals': '8v1'},
            {'name': 'missing key', 'rows': 'made.creatures', 'where': {'rank': 'common'}, 'count': 0},
            {'name': 'missing value', 'json': 'made.creatures.5.id', 'equals': 'x'},
            {'name': 'near', 'rows': 'made.creatures', 'where': {'level': {'near': 9, 'within': 1}}, 'count': 1},
            {'name': 'one of', 'rows': 'made.creatures', 'where': {'level': {'one_of': [3, 4]}}, 'count': 1},
            {'name': 'a boolean is no number', 'rows': 'made.creatures', 'where': {'hostile': 1}, 'count': 0},
            {'name': 'numbers by value', 'json': 'made.creatures.0.level', 'equals': 10.0},
            {'name': 'length', 'json': 'made.creatures', 'length': {'min': 2, 'max': 2}},
            {'name': 'one_of a value', 'json': 'made.creatures.1.level', 'one_of': [1, 2]},
        ))
        checks = self.checks(self.run_with_deaths(case, outputs), case)
        self.assertEqual({name: item['status'] for name, item in checks.items()},
                         {'by reference': 'PASS', 'last': 'PASS', 'missing key': 'PASS', 'missing value': 'FAIL',
                          'near': 'PASS', 'one of': 'PASS', 'a boolean is no number': 'PASS',
                          'numbers by value': 'PASS', 'length': 'PASS', 'one_of a value': 'FAIL'})

    def test_the_widest_tolerance_holds(self):
        self.assertEqual(scenario.tolerance(None, 10, 4), 0.0)
        self.assertEqual(scenario.tolerance(0.5, 10, 4), 0.5)
        self.assertEqual(scenario.tolerance({'abs': 1, 'percent': 20}, 10, 4), 2.0)
        self.assertEqual(scenario.tolerance({'abs': 1, 'sigmas': 4}, 10, 4), 8.0)
        self.assertEqual(scenario.tolerance({'abs': 3, 'sigmas': 1}, 10, 4), 3.0)

    def test_the_measures_and_their_least(self):
        case = case_of(deaths(
            {'name': 'count', 'event': 'fight death', 'measure': 'count', 'equals': 6},
            {'name': 'gap', 'event': 'fight death', 'after': 'made', 'measure': 'gap', 'near': 1.333, 'within': 0.01},
            {'name': 'mean', 'event': 'fight death', 'measure': {'mean': 'type'}, 'min': 76.9, 'max': 77.1},
            {'name': 'share', 'event': 'fight death', 'measure': {'share': {'type': 76}}, 'near': 0.5},
            {'name': 'least', 'event': 'fight death', 'where': {'type': 79}, 'measure': 'gap', 'min': 0},
            {'name': 'mean least', 'event': 'fight death', 'measure': {'mean': 'type'}, 'least': 7, 'min': 0},
            {'name': 'mean of no number', 'event': 'fight death', 'measure': {'mean': 'hostile'}, 'min': 0},
        ))
        checks = self.checks(self.run_with_deaths(case), case)
        self.assertEqual({name: item['status'] for name, item in checks.items()},
                         {'count': 'PASS', 'gap': 'PASS', 'mean': 'PASS', 'share': 'PASS', 'least': 'NONE',
                          'mean least': 'NONE', 'mean of no number': 'FAIL'})
        # After `made`: 3, 4, 6 and 7 s, three gaps over 4 s.
        self.assertAlmostEqual(checks['gap']['measured'], 4 / 3)
        self.assertAlmostEqual(checks['mean']['measured'], (76 * 3 + 77 + 78 + 79) / 6)


def strikes(run, strikes_list, attacker='7v1'):
    """The strikes `(time, damage or None for a miss)` of `attacker`, between the steps `goblin` and `end`."""
    run.to('goblin')
    for time, damage in strikes_list:
        run.at(time).push('fight', 'strike', attacker=attacker, missed=damage is None, damage=damage or 0)
    return run.to().write()


class Against(Dirs):
    def strikes_case(self):
        data = tomllib.loads(TOML)
        del data['matrix']
        data['script']['steps'][0] = 'level 10'
        data['script']['steps'][1]['run'] = 'spawn 76 --at +1,+0 --level 10 --hostile'
        data['expect'] = [
            {'name': 'strikes', 'of': 'blows', 'count': {'min': 3}},
            {'name': 'gap', 'of': 'blows', 'measure': 'gap', 'against': 'original', 'within': {'percent': 5}},
            {'name': 'landed', 'of': 'blows', 'measure': {'share': {'missed': False}}, 'against': 'original',
             'within': {'sigmas': 4}},
            {'name': 'damage', 'of': 'blows', 'where': {'missed': False}, 'measure': {'mean': 'damage'}, 'least': 2,
             'against': 'original', 'within': {'sigmas': 4, 'abs': 1}},
        ]
        return case_of(data)

    def test_against_a_run_not_given_is_none_or_with_require_a_failure(self):
        case = self.strikes_case()
        ours = strikes(self.run_of(case, {'goblin': {'made': ['7v1']}}), [(1, 5), (2, 6), (3, None)])
        checks = self.checks(ours, case)
        self.assertEqual(checks['gap']['status'], 'NONE')
        self.assertEqual(checks['strikes']['status'], 'PASS')
        checks = self.checks(ours, case, require=['original'])
        self.assertEqual(checks['gap']['status'], 'FAIL')

    def test_the_strikes_checks_give_the_verdicts_of_conformance(self):
        """conformance.py's arithmetic, worked here by hand on two runs' strikes."""
        case = self.strikes_case()
        ours_list = [(1.0, 10), (2.5, None), (4.0, 12), (5.5, 11), (7.0, None), (8.5, 14)]
        theirs_list = [(0.5, 10), (2.1, 13), (3.7, None), (5.3, 12), (6.9, None), (8.5, None), (10.1, 9)]
        ours = strikes(self.run_of(case, {'goblin': {'made': ['7v1']}}), ours_list)
        theirs = strikes(self.run_of(case, {'goblin': {'made': ['41']}}), theirs_list, attacker='41')
        checks = self.checks(ours, case, against={'original': theirs})

        found = [ours_list, theirs_list]
        gaps = [(s[-1][0] - s[0][0]) / (len(s) - 1) for s in found]
        gap_passes = abs(gaps[0] - gaps[1]) <= 0.05 * gaps[1]
        landed = [[d for _, d in s if d is not None] for s in found]
        p, q = (len(h) / len(s) for h, s in zip(landed, found))
        sigma = math.sqrt(max(p * (1 - p) / len(found[0]) + q * (1 - q) / len(found[1]), 1e-9))
        landed_passes = abs(p - q) <= 4 * sigma
        means = [sum(h) / len(h) for h in landed]
        spread = [sum((d - m) ** 2 for d in h) / (len(h) - 1) / len(h) for h, m in zip(landed, means)]
        damage_passes = abs(means[0] - means[1]) <= max(1, 4 * math.sqrt(sum(spread)))

        # The numbers chosen give each verdict: a gap of 1.5 s against 1.6 s fails, the others pass.
        self.assertEqual((gap_passes, landed_passes, damage_passes), (False, True, True))
        self.assertEqual(checks['gap']['status'], 'PASS' if gap_passes else 'FAIL')
        self.assertAlmostEqual(checks['gap']['measured'], gaps[0])
        self.assertAlmostEqual(checks['gap']['expected'], gaps[1])
        self.assertEqual(checks['landed']['status'], 'PASS' if landed_passes else 'FAIL')
        self.assertAlmostEqual(checks['landed']['tolerance'], 4 * sigma)
        self.assertEqual(checks['damage']['status'], 'PASS' if damage_passes else 'FAIL')
        self.assertAlmostEqual(checks['damage']['tolerance'], max(1, 4 * math.sqrt(sum(spread))))
        self.assertEqual(checks['strikes']['status'], 'PASS')


class Failures(Dirs):
    def test_a_failed_command_fails_unless_its_step_says_so(self):
        steps = ['zoom 2', {'run': 'spawn 99999', 'as': 'bad', 'fails': True}, {'run': 'heal', 'as': 'healed'}]
        case = case_of(base(script={'steps': steps}, expect=[]))
        checks = self.checks(self.run_of(case, failed={'bad'}).to().write(), case)
        self.assertEqual(checks, {})
        checks = self.checks(self.run_of(case, failed={'healed'}).to().write(), case)
        self.assertEqual(set(checks), {'line 4: spawn 99999', 'line 5: heal'})
        self.assertEqual(checks['line 4: spawn 99999']['detail'], 'it ran, where it should fail')
        self.assertEqual(checks['line 5: heal']['detail'], 'refused')

    def test_the_findings_are_written_reported_and_give_the_exit_code(self):
        case = case_of(base(expect=[{'name': 'kills', 'event': 'fight death', 'count': 1}]))
        run_dir = self.run_of(case).to().write()
        findings = scenario.check(run_dir, case, again='scenario.py run small.toml')
        with open(os.path.join(run_dir, 'findings.json'), encoding='utf-8') as f:
            self.assertEqual(json.load(f), findings)
        self.assertEqual(set(findings), {'scenario', 'case', 'passed', 'deterministic', 'again', 'checks'})
        self.assertEqual(set(findings['checks'][0]),
                         {'name', 'status', 'measured', 'expected', 'tolerance', 'rows', 'detail'})
        self.assertFalse(findings['passed'])
        lines = scenario.report(findings)
        self.assertEqual(lines[0], 'FAIL kills: 0 / 1 (0 rows)')
        self.assertEqual(lines[1:], ['1 checks, 1 failed', 'again: scenario.py run small.toml'])
        argv = sys.argv
        try:
            sys.argv = ['scenario.py', 'check', run_dir]
            with redirect_stdout(io.StringIO()) as out:
                self.assertEqual(scenario.main(), 1)
            self.assertIn('FAIL kills', out.getvalue())
        finally:
            sys.argv = argv


if __name__ == '__main__':
    unittest.main()
