#!/usr/bin/env python3
"""Scenarios of opensacred-game: their format, and the checking of a run against their expectations (#5474, #5773,
docs/10 §8).

Purpose: a check of the game written as data, run again to the frame. A scenario is a TOML file (or the same schema
in JSON, for generators) of tables alone:

- `[scenario]`: `name` ([a-z0-9-]+, the run directory's) and `about`;
- `[run]`: `game` (the command line's options of a game, none for the menu), `seed`, `step` (`--fixed-step`, ms,
  16), `size` ([1920, 1080]), `events` (the channel's kinds taken beside `command`) and `timeout` (s, 300);
- `[matrix]`: lists of values, a case for each combination, `{name}` replaced by its value in every string;
- `[script]`: `steps`, each a line of the game's script, `{ run = LINE, as = LABEL, fails = true }`, or
  `{ frame = NAME }`;
- `[select.NAME]`: a selection that expectations name by `of`;
- `[[expect]]`: an expectation: a `name`, a selection and one check.

A selection is `event = "KIND NAME"` (the channel's events) or `rows = "LABEL.PATH"` (an array in a labelled step's
JSON), narrowed by `where = { PATH = MATCHER, … }`, and for events by the window `after`/`before` (labels; the run's
start and end by default) and `until = { event, where }`. A check is one of `count` (N, or `{ min, max }`), `first`
(the fields of the first row, `first_by` its seconds after the window's start), `each`, `order` (a list of
`{ event, where }` met in turn), `measure` (`"count"`, `"gap"`, `{ mean = PATH }`, `{ share = { … } }`, at least
`least` rows a side) and `json = "LABEL.PATH"`; a measure or a value compares by `equals`, `near` with `within`,
`min`, `max`, `one_of`, `length`, or `against = "NAME"` with `within`, the same measured on another run. A matcher is
a literal, `"$LABEL.PATH"` or `{ near, within, min, max, one_of }`; a tolerance is a number or the widest of `abs`,
`percent` (of the value expected) and `sigmas` (of the two sides' spread). A path's segments part at dots, digits
indexing arrays. A command that fails is a failure unless its step says `fails = true`.

A scenario names the content by its numbers: no step's quoted word and no string expected holds a blank, and none
reads an error's text.

The steps run as one script inside the game (`compile`): `events on command …` first, `wait ready` where `[run]`
names a game, `state` (the label `_start`), the steps, `state` (`_end`), then a wait that the runner ends. The n-th
`command` event of the run is its n-th line, which a label names. `check` reads a run's directory (`scenario.json`,
the case; `events.jsonl`, the channel's events; `script.txt` and `game.log` where they are) and writes
`findings.json`.

Usage:
  uv run python -I tools/game/scenario.py check RUN [--against original=DIR] [--require original]
  uv run python -I tools/game/scenario.py lint <scratch>/small.toml

Expected output: `check` prints a line per check, `PASS strikes: 3 rows` or `FAIL landed: 0.62 / 0.81 within 0.12`
(`NONE` where it cannot be told, such as `against` a run not given), then `N checks, M failed`; the exit code is 1
when one failed. `lint` prints each case's name and its script's lines.
Dependencies: the standard library.
"""
import argparse, itertools, json, math, os, re, sys, tomllib

KINDS = ('fight', 'quest', 'clip', 'streaming')
# The script's commands that are the runner's own.
RUNNERS = ('exec', 'quit', 'events')
START, END = '_start', '_end'
# The script's last line, which keeps the game until the runner has read the channel and ends it.
END_WAIT = 'wait seconds 3600'
RUN_DEFAULTS = {'game': '', 'step': 16, 'size': [1920, 1080], 'events': [], 'timeout': 300}
SELECTION = {'event', 'rows', 'where', 'after', 'before', 'until'}
CHECKS = ('count', 'first', 'each', 'order', 'measure', 'json')
COMPARATORS = {'equals', 'near', 'within', 'min', 'max', 'one_of', 'length', 'against'}
MATCHER = {'near', 'within', 'min', 'max', 'one_of'}
TOLERANCE = {'abs', 'percent', 'sigmas'}
NAME = re.compile(r'[a-z0-9-]+')
LABEL = re.compile(r'[a-z][a-z0-9_-]*')
KEY = re.compile(r'[a-z_][a-z0-9_]*')
PLACEHOLDER = re.compile(r'\{([a-z_][a-z0-9_]*)\}')
QUOTED = re.compile(r'"([^"]*)"|\'([^\']*)\'')
MISSING = object()


class ScenarioError(Exception):
    """A scenario that does not read: the file, the table and the key, and why."""


def fail(where, what):
    raise ScenarioError(f'{where}: {what}')


def keys_of(table, allowed, where):
    if not isinstance(table, dict):
        fail(where, 'not a table')
    unknown = sorted(set(table) - set(allowed))
    if unknown:
        fail(where, f'unknown key {", ".join(unknown)}')


def load(path):
    """The scenario of the file `path`, TOML or (`.json`) JSON, checked and with its defaults."""
    with open(path, 'rb') as f:
        raw = f.read()
    try:
        data = json.loads(raw) if path.endswith('.json') else tomllib.loads(raw.decode('utf-8'))
    except (ValueError, tomllib.TOMLDecodeError) as e:
        fail(path, f'does not parse: {e}')
    return read(data, path)


def read(data, where):
    """The scenario of the data `data`, read from `where`: checked, its steps' forms made one, its defaults filled."""
    keys_of(data, {'scenario', 'run', 'matrix', 'script', 'select', 'expect'}, where)
    head = data.get('scenario')
    if head is None:
        fail(where, 'no [scenario]')
    keys_of(head, {'name', 'about'}, f'{where}: [scenario]')
    if not isinstance(head.get('name'), str) or not NAME.fullmatch(head['name']):
        fail(f'{where}: [scenario] name', 'not of [a-z0-9-]+')
    keys_of(data.get('run', {}), set(RUN_DEFAULTS) | {'seed'}, f'{where}: [run]')
    run = dict(RUN_DEFAULTS, **data.get('run', {}))
    run_checks = (('game', str), ('step', int), ('seed', int), ('timeout', (int, float)))
    for key, kind in run_checks:
        if key not in run:
            fail(f'{where}: [run]', f'no {key}')
        if not isinstance(run[key], kind) or isinstance(run[key], bool):
            fail(f'{where}: [run] {key}', 'of the wrong type')
    if not (isinstance(run['size'], list) and len(run['size']) == 2 and all(
            isinstance(n, int) and n > 0 for n in run['size'])):
        fail(f'{where}: [run] size', 'not [width, height]')
    if not isinstance(run['events'], list) or any(kind not in KINDS for kind in run['events']):
        fail(f'{where}: [run] events', f'not a list of {", ".join(KINDS)}')
    matrix = data.get('matrix', {})
    if not isinstance(matrix, dict):
        fail(f'{where}: [matrix]', 'not a table')
    for key, values in matrix.items():
        if not KEY.fullmatch(key):
            fail(f'{where}: [matrix] {key}', 'not of [a-z_][a-z0-9_]*')
        if not isinstance(values, list) or not values or any(isinstance(v, (list, dict)) for v in values):
            fail(f'{where}: [matrix] {key}', 'not a list of values')
    script = data.get('script', {})
    keys_of(script, {'steps'}, f'{where}: [script]')
    steps = [step_of(step, f'{where}: [script] steps {n + 1}', matrix) for n, step in
             enumerate(script.get('steps', []))]
    labels = [step['as'] for step in steps if step.get('as')]
    duplicate = sorted({label for label in labels if labels.count(label) > 1})
    if duplicate:
        fail(f'{where}: [script] steps', f'the label {", ".join(duplicate)} twice')
    labels = set(labels) | {START, END}
    frames = [step['frame'] for step in steps if 'frame' in step]
    if len(set(frames)) < len(frames):
        fail(f'{where}: [script] steps', 'a frame named twice')
    select = data.get('select', {})
    if not isinstance(select, dict):
        fail(f'{where}: [select]', 'not a table')
    for name, selection in select.items():
        selection_of(selection, f'{where}: [select.{name}]', labels)
    expects = data.get('expect', [])
    if not isinstance(expects, list):
        fail(f'{where}: [[expect]]', 'not an array of tables')
    names = []
    for n, expect in enumerate(expects):
        expect_of(expect, f'{where}: [[expect]] {n + 1}', labels, select)
        names.append(expect['name'])
    duplicate = sorted({name for name in names if names.count(name) > 1})
    if duplicate:
        fail(f'{where}: [[expect]]', f'the name {", ".join(duplicate)} twice')
    return {'name': head['name'], 'about': head.get('about', ''), 'file': where, 'run': run, 'matrix': matrix,
            'steps': steps, 'select': select, 'expect': expects}


def step_of(step, where, matrix):
    """A step in one form: `{run, as, fails}` or `{frame}`."""
    if isinstance(step, str):
        step = {'run': step}
    if not isinstance(step, dict):
        fail(where, 'neither a line nor a table')
    if 'frame' in step:
        keys_of(step, {'frame'}, where)
        if not isinstance(step['frame'], str) or not LABEL.fullmatch(step['frame']):
            fail(f'{where} frame', 'not of [a-z][a-z0-9_-]*')
        return {'frame': step['frame']}
    keys_of(step, {'run', 'as', 'fails'}, where)
    line = step.get('run')
    if not isinstance(line, str) or not line.strip():
        fail(f'{where} run', 'no line')
    words = line.split()
    if words[0] in RUNNERS:
        fail(f'{where} run', f'{words[0]} is the runner\'s')
    if '$' in line:
        fail(f'{where} run', 'a reference in a step: the script is fixed before the game starts')
    for match in QUOTED.finditer(line):
        if re.search(r'\s', match[1] or match[2] or ''):
            fail(f'{where} run', 'a quoted word with a blank: a scenario names the content by its numbers')
    for name in PLACEHOLDER.findall(line):
        if name not in matrix:
            fail(f'{where} run', f'{{{name}}} names no value of [matrix]')
    label = step.get('as')
    if label is not None and (not isinstance(label, str) or not LABEL.fullmatch(label)):
        fail(f'{where} as', 'not of [a-z][a-z0-9_-]*')
    if not isinstance(step.get('fails', False), bool):
        fail(f'{where} fails', 'not true or false')
    return {'run': line.strip(), 'as': label, 'fails': step.get('fails', False)}


def reference_of(value, where, labels):
    """Fails unless the reference `value` (`$LABEL.PATH`) names a label of the steps."""
    label = value[1:].split('.', 1)[0]
    if label not in labels:
        fail(where, f'{value} names no step')


def matcher_of(matcher, where, labels):
    if isinstance(matcher, dict):
        keys_of(matcher, MATCHER, where)
        if 'within' in matcher and 'near' not in matcher:
            fail(where, 'within without near')
        if 'within' in matcher:
            tolerance_of(matcher['within'], f'{where} within')
        for key in ('near', 'min', 'max'):
            if key in matcher:
                number_of(matcher[key], f'{where} {key}', labels)
        if 'one_of' in matcher:
            if not isinstance(matcher['one_of'], list):
                fail(f'{where} one_of', 'not a list')
            for value in matcher['one_of']:
                literal_of(value, f'{where} one_of', labels)
        return
    literal_of(matcher, where, labels)


def literal_of(value, where, labels):
    if isinstance(value, str):
        if value.startswith('$') and not value.startswith('$$'):
            reference_of(value, where, labels)
        elif re.search(r'\s', value):
            fail(where, 'a string with a blank: a scenario expects numbers and names, never a text')
    elif isinstance(value, list):
        for item in value:
            literal_of(item, where, labels)
    elif isinstance(value, dict):
        fail(where, 'a table where a value is expected')


def number_of(value, where, labels):
    if isinstance(value, str) and value.startswith('$') and not value.startswith('$$'):
        reference_of(value, where, labels)
    elif not isinstance(value, (int, float)) or isinstance(value, bool):
        fail(where, 'not a number')


def tolerance_of(within, where):
    if isinstance(within, (int, float)) and not isinstance(within, bool):
        if within < 0:
            fail(where, 'below 0')
        return
    keys_of(within, TOLERANCE, where)
    for key, value in within.items():
        if not isinstance(value, (int, float)) or isinstance(value, bool) or value < 0:
            fail(f'{where} {key}', 'not a number of 0 or more')


def where_of(where_table, where, labels):
    if not isinstance(where_table, dict):
        fail(where, 'not a table')
    for path, matcher in where_table.items():
        matcher_of(matcher, f'{where} {path}', labels)


def selection_of(selection, where, labels, own=False):
    """Checks a selection; `own` for an expectation's, whose keys beside it are its check's."""
    if not own:
        keys_of(selection, SELECTION, where)
    if 'event' in selection and 'rows' in selection:
        fail(where, 'both event and rows')
    if 'event' in selection:
        event = selection['event']
        if not isinstance(event, str) or len(event.split()) != 2:
            fail(f'{where} event', 'not "KIND NAME"')
    if 'rows' in selection:
        if not isinstance(selection['rows'], str):
            fail(f'{where} rows', 'not "LABEL.PATH"')
        reference_of('$' + selection['rows'], f'{where} rows', labels)
        for key in ('after', 'before', 'until'):
            if key in selection:
                fail(f'{where} {key}', "for events alone, not a step's rows")
    for key in ('after', 'before'):
        if key in selection and selection[key] not in labels:
            fail(f'{where} {key}', f'{selection[key]} names no step')
    if 'where' in selection:
        where_of(selection['where'], f'{where} where', labels)
    if 'until' in selection:
        until = selection['until']
        keys_of(until, {'event', 'where'}, f'{where} until')
        if not isinstance(until.get('event'), str) or len(until['event'].split()) != 2:
            fail(f'{where} until event', 'not "KIND NAME"')
        where_of(until.get('where', {}), f'{where} until where', labels)


def expect_of(expect, where, labels, select):
    keys_of(expect, {'name', 'of', 'first_by', 'least'} | SELECTION | set(CHECKS) | COMPARATORS, where)
    if not isinstance(expect.get('name'), str) or not expect['name'].strip():
        fail(f'{where} name', 'none')
    where = f'{where} ({expect["name"]})'
    checks = [key for key in CHECKS if key in expect]
    if len(checks) != 1:
        fail(where, f'not one check of {", ".join(CHECKS)}')
    check = checks[0]
    if 'of' in expect:
        if expect['of'] not in select:
            fail(f'{where} of', f'no [select.{expect["of"]}]')
        others = sorted(SELECTION & set(expect) - {'where'})
        if others:
            fail(where, f'{", ".join(others)} beside of: only where narrows a named selection')
        selection = dict(select[expect['of']])
    else:
        selection = {key: expect[key] for key in SELECTION if key in expect}
    selection_of({key: expect[key] for key in SELECTION if key in expect}, where, labels, own=True)
    chosen = 'event' in selection or 'rows' in selection
    if check == 'json':
        if chosen or 'where' in expect:
            fail(where, 'json takes no selection')
        if not isinstance(expect['json'], str):
            fail(f'{where} json', 'not "LABEL.PATH"')
        reference_of('$' + expect['json'], f'{where} json', labels)
    elif check == 'order':
        if chosen:
            fail(where, 'order selects its own events: give only its window')
        if not isinstance(expect['order'], list) or not expect['order']:
            fail(f'{where} order', 'not a list')
        for n, step in enumerate(expect['order']):
            keys_of(step, {'event', 'where'}, f'{where} order {n + 1}')
            if not isinstance(step.get('event'), str) or len(step['event'].split()) != 2:
                fail(f'{where} order {n + 1} event', 'not "KIND NAME"')
            where_of(step.get('where', {}), f'{where} order {n + 1} where', labels)
    elif not chosen:
        fail(where, 'no event or rows to check')
    if check == 'count':
        count = expect['count']
        if isinstance(count, dict):
            keys_of(count, {'min', 'max'}, f'{where} count')
        elif not isinstance(count, int) or isinstance(count, bool):
            fail(f'{where} count', 'not N or { min, max }')
    if check in ('first', 'each'):
        where_of(expect[check], f'{where} {check}', labels)
    if 'first_by' in expect and check != 'first':
        fail(f'{where} first_by', 'for first alone')
    if 'least' in expect and check != 'measure':
        fail(f'{where} least', 'for measure alone')
    if check == 'measure':
        measure = expect['measure']
        if measure in ('count', 'gap'):
            pass
        elif isinstance(measure, dict) and len(measure) == 1 and isinstance(measure.get('mean'), str):
            pass
        elif isinstance(measure, dict) and len(measure) == 1 and 'share' in measure:
            where_of(measure['share'], f'{where} measure share', labels)
        else:
            fail(f'{where} measure', 'not "count", "gap", { mean = PATH } or { share = { … } }')
    compared = COMPARATORS & set(expect)
    if check in ('measure', 'json'):
        if not compared - {'within'}:
            fail(where, f'nothing to compare with: {", ".join(sorted(COMPARATORS - {"within"}))}')
        if 'within' in expect:
            if not {'near', 'against'} & set(expect):
                fail(f'{where} within', 'without near or against')
            tolerance_of(expect['within'], f'{where} within')
        if check == 'measure' and {'one_of', 'length'} & compared:
            fail(where, 'one_of and length are for json alone')
        for key in ('near', 'min', 'max'):
            if key in expect:
                number_of(expect[key], f'{where} {key}', labels)
        if 'equals' in expect:
            literal_of(expect['equals'], f'{where} equals', labels)
        if 'one_of' in expect:
            matcher_of({'one_of': expect['one_of']}, where, labels)
        if 'length' in expect and not (isinstance(expect['length'], int) or isinstance(expect['length'], dict)):
            fail(f'{where} length', 'not N or { min, max }')
        if 'against' in expect and not isinstance(expect['against'], str):
            fail(f'{where} against', 'not a run\'s name')
    elif compared:
        fail(where, f'{", ".join(sorted(compared))} for measure and json alone')


def substitute(value, values):
    """`value` with `{name}` replaced by the case's value of each name: a string that is one placeholder alone
    takes the value itself, a number staying a number."""
    if isinstance(value, str):
        whole = PLACEHOLDER.fullmatch(value)
        if whole and whole[1] in values:
            return values[whole[1]]
        return PLACEHOLDER.sub(lambda m: text_of(values[m[1]]) if m[1] in values else m[0], value)
    if isinstance(value, list):
        return [substitute(item, values) for item in value]
    if isinstance(value, dict):
        return {key: substitute(item, values) for key, item in value.items()}
    return value


def text_of(value):
    return json.dumps(value) if isinstance(value, bool) else str(value)


def cases(scenario):
    """The cases of `scenario`, a case for each combination of its matrix's values in their order, named
    `NAME-KEY=VALUE-…`, or the scenario's own name without a matrix."""
    keys = list(scenario['matrix'])
    found = []
    for combination in itertools.product(*(scenario['matrix'][key] for key in keys)):
        values = dict(zip(keys, combination))
        name = '-'.join([scenario['name']] + [f'{key}={text_of(value)}' for key, value in values.items()])
        found.append({'scenario': scenario['name'], 'case': name, 'values': values, 'file': scenario['file'],
                      'run': scenario['run'], 'steps': substitute(scenario['steps'], values),
                      'select': substitute(scenario['select'], values),
                      'expect': substitute(scenario['expect'], values)})
    return found


def script_word(path):
    """`path` quoted where it holds a blank, as the game's script takes a word."""
    return f'"{path}"' if re.search(r'\s', path) else path


def frame_path(run_dir, name):
    return os.path.join(run_dir, 'frames', f'{name}.ppm')


def compile_case(case, run_dir):
    """The script of `case` for a run in `run_dir`: its lines, the line of each label, each line's step (none for the
    runner's own) and the game's command line, its program and assets left to the runner."""
    run = case['run']
    lines, labels, steps = [], {}, []

    def add(line, step=None, label=None):
        if label:
            labels[label] = len(lines)
        lines.append(line)
        steps.append(step)

    add(' '.join(['events on command'] + run['events']))
    if run['game']:
        add('wait ready')
    add('state', label=START)
    for n, step in enumerate(case['steps']):
        if 'frame' in step:
            add(f'screenshot {script_word(frame_path(run_dir, step["frame"]))}', n)
        else:
            add(step['run'], n, step['as'])
    add('state', label=END)
    add(END_WAIT)
    width, height = run['size']
    args = ['--hidden', '--mute', '--width', str(width), '--height', str(height), '--fixed-step', str(run['step']),
            '--seed', str(run['seed']), *run['game'].split(),
            '--settings', os.path.join(run_dir, 'game', 'settings.toml'),
            '--log-file', os.path.join(run_dir, 'game.log'), '--script', os.path.join(run_dir, 'script.txt')]
    return {'lines': lines, 'labels': labels, 'steps': steps, 'args': args}


def read_events(path):
    """The events of a run's `events.jsonl`, a JSON object a line, by their numbers."""
    with open(path, encoding='utf-8', newline='') as f:
        events = [json.loads(line) for line in f if line.strip()]
    return sorted(events, key=lambda event: event['seq'])


class Side:
    """A run read for checking: its events, its `command` records by the script's lines, and its labels."""

    def __init__(self, run_dir, compiled):
        self.dir = run_dir
        self.events = read_events(os.path.join(run_dir, 'events.jsonl'))
        self.records = [event for event in self.events if event['kind'] == 'command']
        self.compiled = compiled

    def record(self, label):
        line = self.compiled['labels'].get(label)
        return self.records[line] if line is not None and line < len(self.records) else None

    def output(self, label):
        record = self.record(label)
        return record['output'] if record and record['name'] == 'ran' else MISSING

    def resolve(self, value):
        """A value, `$LABEL.PATH` read from the labelled step's output, `$$…` a literal `$…`."""
        if isinstance(value, str) and value.startswith('$$'):
            return value[1:]
        if isinstance(value, str) and value.startswith('$'):
            label, _, path = value[1:].partition('.')
            return get(self.output(label), path)
        return value


def get(value, path):
    """The value at `path` within `value`: keys at dots, digits indexing an array (`-1` its last); MISSING where none
    is."""
    if not path:
        return value
    for segment in path.split('.'):
        if isinstance(value, list) and re.fullmatch(r'-?\d+', segment):
            index = int(segment)
            if not -len(value) <= index < len(value):
                return MISSING
            value = value[index]
        elif isinstance(value, dict) and segment in value:
            value = value[segment]
        else:
            return MISSING
    return value


def is_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def equal(a, b):
    """JSON's equality: numbers by value, booleans only as booleans."""
    if isinstance(a, bool) or isinstance(b, bool):
        return isinstance(a, bool) and isinstance(b, bool) and a == b
    if is_number(a) and is_number(b):
        return a == b
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(equal(x, y) for x, y in zip(a, b))
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(equal(a[key], b[key]) for key in a)
    return type(a) is type(b) and a == b


def tolerance(within, expected, variance):
    """The tolerance `within` about `expected`: a number absolute, or the widest of `abs`, `percent` of the value
    expected and `sigmas` of the spread `sqrt(variance)`."""
    if within is None:
        return 0.0
    if is_number(within):
        return float(within)
    return max(within.get('abs', 0.0), within.get('percent', 0.0) / 100 * abs(expected),
               within.get('sigmas', 0.0) * math.sqrt(max(variance, 1e-9)))


def matches(value, matcher, side):
    if value is MISSING:
        return False
    if isinstance(matcher, dict):
        if 'near' in matcher:
            near = side.resolve(matcher['near'])
            if not (is_number(value) and is_number(near)
                    and abs(value - near) <= tolerance(matcher.get('within'), near, 0.0)):
                return False
        for key, holds in (('min', lambda v, bound: v >= bound), ('max', lambda v, bound: v <= bound)):
            if key in matcher:
                bound = side.resolve(matcher[key])
                if not (is_number(value) and is_number(bound) and holds(value, bound)):
                    return False
        if 'one_of' in matcher and not any(equal(value, side.resolve(item)) for item in matcher['one_of']):
            return False
        return True
    return equal(value, side.resolve(matcher))


def fields_match(row, where_table, side):
    return all(matches(get(row, path), matcher, side) for path, matcher in where_table.items())


class Missing(Exception):
    """What a check needs and the run has not: a step's record, a window's end."""


def window(selection, side):
    """The events of the selection's window, by their numbers, and its start's time: the step's after which it opens,
    else the run's first line's."""
    events, start = side.events, side.records[0]['time'] if side.records else 0.0
    if 'after' in selection:
        record = side.record(selection['after'])
        if record is None:
            raise Missing(f'no record of the step {selection["after"]}')
        events = [event for event in events if event['seq'] > record['seq']]
        start = record['time']
    if 'before' in selection:
        record = side.record(selection['before'])
        if record is None:
            raise Missing(f'no record of the step {selection["before"]}')
        events = [event for event in events if event['seq'] < record['seq']]
    if 'until' in selection:
        until = selection['until']
        kind, name = until['event'].split()
        end = next((event for event in events if event['kind'] == kind and event['name'] == name
                    and fields_match(event, until.get('where', {}), side)), None)
        if end is None:
            raise Missing(f'until {until["event"]} never met')
        events = [event for event in events if event['seq'] < end['seq']]
    return events, start


def rows_of(selection, side):
    """The rows selected, and the window's start's time."""
    where_table = selection.get('where', {})
    if 'rows' in selection:
        rows = side.resolve('$' + selection['rows'])
        if not isinstance(rows, list):
            raise Missing(f'{selection["rows"]}: no array')
        return [row for row in rows if fields_match(row, where_table, side)], 0.0
    events, start = window(selection, side)
    kind, name = selection['event'].split()
    return [event for event in events if event['kind'] == kind and event['name'] == name
            and fields_match(event, where_table, side)], start


def measured(measure, rows, least, side):
    """The value measured over `rows` and its variance, or None under `least` rows (the measure's own least at
    least: 2 for a gap, 1 for a mean or a share)."""
    if measure == 'count':
        return (len(rows), 0.0) if len(rows) >= least else None
    if measure == 'gap':
        if len(rows) < max(2, least):
            return None
        return (rows[-1]['time'] - rows[0]['time']) / (len(rows) - 1), 0.0
    if len(rows) < max(1, least):
        return None
    if 'mean' in measure:
        values = [get(row, measure['mean']) for row in rows]
        if not all(is_number(value) for value in values):
            raise Missing(f'a row without a number at {measure["mean"]}')
        mean = sum(values) / len(values)
        spread = sum((v - mean) ** 2 for v in values) / (len(values) - 1) if len(values) > 1 else 0.0
        return mean, spread / len(values)
    share = sum(1 for row in rows if fields_match(row, measure['share'], side)) / len(rows)
    return share, share * (1 - share) / len(rows)


def finding(expect, status, measured_value=None, expected=None, within=None, rows=None, detail=''):
    return {'name': expect['name'] if isinstance(expect, dict) else expect, 'status': status,
            'measured': measured_value, 'expected': expected, 'tolerance': within, 'rows': rows, 'detail': detail}


def selection_for(expect, case):
    if 'of' in expect:
        selection = dict(case['select'][expect['of']])
        selection['where'] = {**selection.get('where', {}), **expect.get('where', {})}
        return selection
    return {key: expect[key] for key in SELECTION if key in expect}


def value_of(expect, case, side):
    """The value an expectation compares, with its variance and its rows' count; None where it cannot be told."""
    if 'json' in expect:
        value = side.resolve('$' + expect['json'])
        if value is MISSING:
            raise Missing(f'nothing at {expect["json"]}')
        return value, 0.0, None
    rows, _ = rows_of(selection_for(expect, case), side)
    result = measured(expect['measure'], rows, expect.get('least', 0), side)
    return (None, None, len(rows)) if result is None else (*result, len(rows))


def compare(expect, case, side, against, require):
    """The finding of a measure or a value against its comparators."""
    value, variance, count = value_of(expect, case, side)
    if value is None:
        return finding(expect, 'NONE', rows=count, detail='too few rows to measure')
    failures, expected, within = [], None, None
    if 'equals' in expect:
        expected = side.resolve(expect['equals'])
        if not equal(value, expected):
            failures.append(f'not {json.dumps(expected)}')
    if 'near' in expect:
        expected = side.resolve(expect['near'])
        within = tolerance(expect.get('within'), expected, variance) if is_number(expected) else None
        if not (is_number(value) and within is not None and abs(value - expected) <= within):
            failures.append(f'not within {within} of {expected}')
    for key, holds in (('min', lambda v, bound: v >= bound), ('max', lambda v, bound: v <= bound)):
        if key in expect:
            bound = side.resolve(expect[key])
            if not (is_number(value) and is_number(bound) and holds(value, bound)):
                failures.append(f'{key} {bound}')
    if 'one_of' in expect and not any(equal(value, side.resolve(item)) for item in expect['one_of']):
        failures.append(f'not one of {json.dumps(expect["one_of"])}')
    if 'length' in expect:
        length = len(value) if isinstance(value, (list, str, dict)) else None
        bounds = expect['length']
        if length is None or (length != bounds if isinstance(bounds, int) else not (
                bounds.get('min', length) <= length <= bounds.get('max', length))):
            failures.append(f'length {length}, not {json.dumps(bounds)}')
    if 'against' in expect:
        other = against.get(expect['against'])
        if other is None:
            status = 'FAIL' if expect['against'] in require else 'NONE'
            return finding(expect, status, value, rows=count, detail=f'no run {expect["against"]}')
        theirs, their_variance, their_count = value_of(expect, case, other)
        if theirs is None:
            return finding(expect, 'NONE', value, rows=count,
                           detail=f'too few rows to measure in {expect["against"]}')
        expected = theirs
        within = tolerance(expect.get('within'), theirs, variance + their_variance)
        if not (is_number(value) and is_number(theirs) and abs(value - theirs) <= within):
            failures.append(f'not within {within:.4g} of {expect["against"]}\'s {theirs:.4g}')
        count = [count, their_count]
    return finding(expect, 'FAIL' if failures else 'PASS', value, expected, within, count, '; '.join(failures))


def evaluate(expect, case, side, against, require):
    """The finding of one expectation on the run `side`, `against` the runs by their names."""
    try:
        if 'measure' in expect or 'json' in expect:
            return compare(expect, case, side, against, require)
        selection = selection_for(expect, case)
        if 'order' in expect:
            events, _ = window(selection, side)
            met, wanted = [], list(expect['order'])
            for event in events:
                step = wanted[len(met)]
                kind, name = step['event'].split()
                if event['kind'] == kind and event['name'] == name and fields_match(event, step.get('where', {}),
                                                                                       side):
                    met.append(event['seq'])
                    if len(met) == len(wanted):
                        return finding(expect, 'PASS', met, rows=len(met))
            return finding(expect, 'FAIL', met, rows=len(met), detail=f'{wanted[len(met)]["event"]} not met')
        rows, start = rows_of(selection, side)
        if 'count' in expect:
            spec = expect['count']
            holds = len(rows) == spec if isinstance(spec, int) else (
                    spec.get('min', len(rows)) <= len(rows) <= spec.get('max', len(rows)))
            return finding(expect, 'PASS' if holds else 'FAIL', len(rows), spec, rows=len(rows))
        if not rows:
            return finding(expect, 'FAIL', rows=0, detail='no row')
        if 'first' in expect:
            row = rows[0]
            if not fields_match(row, expect['first'], side):
                return finding(expect, 'FAIL', row.get('seq'), rows=len(rows), detail='the first row differs')
            if 'first_by' in expect and row['time'] - start > expect['first_by']:
                return finding(expect, 'FAIL', row['time'] - start, expect['first_by'], rows=len(rows),
                               detail='too late')
            return finding(expect, 'PASS', row.get('seq'), rows=len(rows))
        differing = next((row for row in rows if not fields_match(row, expect['each'], side)), None)
        if differing is not None:
            return finding(expect, 'FAIL', differing.get('seq'), rows=len(rows), detail='a row differs')
        return finding(expect, 'PASS', rows=len(rows))
    except Missing as e:
        return finding(expect, 'FAIL', detail=str(e))


def commands_findings(case, side, lines):
    """A finding for each line whose record is missing, differs, or fails where its step does not say so, or runs
    where it does."""
    found = []
    for n, line in enumerate(lines):
        what = f'line {n + 1}: {line}'
        if n >= len(side.records):
            found.append(finding(what, 'FAIL', detail='the run ended before it'))
            break
        record = side.records[n]
        if record['line'] != line:
            found.append(finding(what, 'FAIL', detail=f'the run ran {record["line"]}'))
            break
        step = side.compiled['steps'][n]
        fails = step is not None and case['steps'][step].get('fails', False)
        if record['name'] == 'failed' and not fails:
            found.append(finding(what, 'FAIL', detail=record.get('error', '')))
        elif record['name'] == 'ran' and fails:
            found.append(finding(what, 'FAIL', detail='it ran, where it should fail'))
    return found


def deterministic(side):
    """Whether the run repeats: no event lost between those read, and no hold of the fixed step given up."""
    seqs = [event['seq'] for event in side.events]
    if any(b != a + 1 for a, b in zip(seqs, seqs[1:])):
        return False
    log = os.path.join(side.dir, 'game.log')
    if os.path.exists(log):
        with open(log, encoding='utf-8', errors='replace', newline='') as f:
            if 'fixed step: held' in f.read():
                return False
    return True


def script_lines(run_dir, compiled):
    """The lines that ran: the run's `script.txt` where it has one, else those compiled."""
    path = os.path.join(run_dir, 'script.txt')
    if not os.path.exists(path):
        return compiled['lines']
    with open(path, encoding='utf-8', newline='') as f:
        return [line.strip() for line in f if line.strip()]


def check(run_dir, case, against=None, require=(), again=''):
    """The findings of the run in `run_dir` of `case`, compared `against` the runs' directories by name, written to
    its `findings.json`; a run named in `require` and not given fails what compares with it."""
    compiled = compile_case(case, run_dir)
    side = Side(run_dir, compiled)
    others = {name: Side(path, compile_case(case, path)) for name, path in (against or {}).items()}
    checks = commands_findings(case, side, script_lines(run_dir, compiled))
    checks += [evaluate(expect, case, side, others, set(require)) for expect in case['expect']]
    findings = {'scenario': case['scenario'], 'case': case['case'], 'passed': all(
        check['status'] != 'FAIL' for check in checks), 'deterministic': deterministic(side), 'again': again,
                'checks': checks}
    with open(os.path.join(run_dir, 'findings.json'), 'w', encoding='utf-8', newline='') as f:
        json.dump(findings, f, indent=1)
        f.write('\n')
    return findings


def shown(value):
    if isinstance(value, float):
        return f'{value:.4g}'
    return json.dumps(value)


def report(findings):
    """The findings' lines: a check each, then the count."""
    lines = []
    for item in findings['checks']:
        text = f'{item["status"]} {item["name"]}'
        if item['measured'] is not None:
            text += f': {shown(item["measured"])}'
            if item['expected'] is not None:
                text += f' / {shown(item["expected"])}'
        if item['rows'] is not None:
            text += f' ({shown(item["rows"])} rows)'
        if item['detail']:
            text += f' - {item["detail"]}'
        lines.append(text)
    failed = sum(1 for item in findings['checks'] if item['status'] == 'FAIL')
    lines.append(f'{len(findings["checks"])} checks, {failed} failed'
                 + ('' if findings['deterministic'] else ', the run not deterministic'))
    if not findings['passed'] and findings['again']:
        lines.append(f'again: {findings["again"]}')
    return lines


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    sub = parser.add_subparsers(dest='call', required=True)
    p = sub.add_parser('check', help="check again a run's directory, its scenario.json and events.jsonl")
    p.add_argument('run')
    p.add_argument('--against', action='append', default=[], metavar='NAME=DIR',
                   help='a run to compare with, by the name that the expectations\' against give')
    p.add_argument('--require', action='append', default=[], metavar='NAME',
                   help='fail, not NONE, what compares with a run of that name not given')
    p = sub.add_parser('lint', help="read scenarios and print their cases' scripts")
    p.add_argument('files', nargs='+')
    args = parser.parse_args()
    if args.call == 'lint':
        try:
            for path in args.files:
                for case in cases(load(path)):
                    print(case['case'])
                    for line in compile_case(case, '<run>')['lines']:
                        print(f'  {line}')
        except ScenarioError as e:
            print(e, file=sys.stderr)
            return 1
        return 0
    with open(os.path.join(args.run, 'scenario.json'), encoding='utf-8', newline='') as f:
        case = json.load(f)
    against = dict(item.split('=', 1) for item in args.against)
    findings = check(args.run, case, against, args.require)
    print('\n'.join(report(findings)))
    return 0 if findings['passed'] else 1


if __name__ == '__main__':
    sys.exit(main())
