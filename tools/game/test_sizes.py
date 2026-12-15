"""Tests of sizes.py's comparisons, on frames made here: no game runs.

uv run python -I -m unittest discover -s tools/game -p "test_*.py"
"""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sizes  # noqa: E402


def frame(width, height, colour):
    """A frame of `width` x `height` whose pixel `(x, y)` is `colour(x, y)`, as read_ppm returns one."""
    return width, height, bytes(c for y in range(height) for x in range(width) for c in colour(x, y))


def checker(x, y):
    """Squares of 8 pixels, dark and light: a shift or a scale shows."""
    return (200, 100, 50) if (x // 8 + y // 8) % 2 else (20, 40, 60)


class Run:
    """A run's size and dump, as sizes.Run holds them."""

    def __init__(self, size, dump):
        self.size, self.dump = size, dump


class Compare(unittest.TestCase):
    def test_a_ppm_reads_back(self):
        with tempfile.TemporaryDirectory() as scratch:
            path = os.path.join(scratch, 'a.ppm')
            with open(path, 'wb') as file:
                file.write(b'P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06')
            self.assertEqual(sizes.read_ppm(path), (2, 1, b'\x01\x02\x03\x04\x05\x06'))

    def test_twice_the_height_halved_matches(self):
        small = frame(64, 48, checker)
        large = frame(128, 96, lambda x, y: checker(x // 2, y // 2))
        self.assertEqual(sizes.compare(small, large, 2, (0, 0), []), (0.0, 16 * 12))
        wrong = frame(128, 96, lambda x, y: checker(x // 2 + 4, y // 2))
        self.assertGreater(sizes.compare(small, wrong, 2, (0, 0), [])[0], 0.4)

    def test_a_wider_frame_keeps_the_centre(self):
        base = frame(64, 32, checker)
        wide = frame(96, 32, lambda x, y: checker(x - 16, y) if 16 <= x < 80 else (255, 0, 255))
        self.assertEqual(sizes.compare(base, wide, 1, (16, 0), []), (0.0, 16 * 8))
        self.assertGreater(sizes.compare(base, wide, 1, (12, 0), [])[0], 0.4)

    def test_a_shift_compares_what_both_frames_hold(self):
        before = frame(64, 32, checker)
        after = frame(64, 32, lambda x, y: checker(x + 6, y + 3))
        share, compared = sizes.compare(before, after, 1, (-6, -3), [])
        self.assertEqual(share, 0.0)
        # The blocks whose shifted place lies outside the second frame are not compared.
        self.assertEqual(compared, 14 * 7)

    def test_the_interface_is_left_out(self):
        base = frame(64, 32, checker)
        other = frame(64, 32, lambda x, y: (0, 255, 0) if x < 20 and y < 10 else checker(x, y))
        self.assertGreater(sizes.compare(base, other, 1, (0, 0), [])[0], 0.0)
        share, compared = sizes.compare(base, other, 1, (0, 0), [[0, 0, 20, 10]])
        self.assertEqual(share, 0.0)
        self.assertLess(compared, 16 * 8)

    def test_a_node_over_the_whole_window_is_the_worlds(self):
        dump = [{'kind': 'material', 'level': 0, 'rect': [0.0, 0.0, 64.0, 32.0]},
                {'kind': 'image', 'level': 1, 'rect': [0.0, 0.0, 64.0, 32.0]},
                {'kind': 'text', 'level': 1, 'rect': [4.0, 4.0, 10.0, 6.0]},
                {'kind': 'node', 'level': 0, 'rect': [8.0, 8.0, 10.0, 10.0]}]
        self.assertEqual(sizes.drawn_rects(Run((64, 32), dump), 2, 1),
                         [[1.0, 0.0, 128.0, 64.0], [9.0, 8.0, 20.0, 12.0]])

    def test_the_differing_box_bounds_the_pixels_that_differ(self):
        a = frame(16, 8, checker)
        self.assertIsNone(sizes.differing_box(a, a))
        b = frame(16, 8, lambda x, y: (0, 0, 0) if (x, y) in ((3, 2), (9, 5)) else checker(x, y))
        self.assertEqual(sizes.differing_box(a, b), (3, 2, 9, 5))


class Dumps(unittest.TestCase):
    def node(self, rect, level=1, font=None):
        return {'window': 'W', 'name': 'N', 'alias': None, 'kind': 'text', 'level': level, 'rect': rect,
                'clip': None, 'area': None, 'font': font}

    def test_a_dump_at_twice_the_height_holds_within_the_rounding(self):
        first = [self.node([10.0, 20.0, 30.0, 40.0], font=12.0)]
        # The bound at level 1 and k 2: (1 + 3) / 2 * 3 = 6 pixels.
        second = [self.node([26.0, 40.0, 54.0, 80.0], font=24.0)]
        self.assertEqual(sizes.nodes_scale(first, second, 2), [])
        off = [self.node([27.0, 40.0, 54.0, 80.0], font=24.0)]
        self.assertEqual(len(sizes.nodes_scale(first, off, 2)), 1)
        font = [self.node([20.0, 40.0, 60.0, 80.0], font=25.0)]
        self.assertEqual(len(sizes.nodes_scale(first, font, 2)), 1)

    def test_dumps_of_other_nodes_differ(self):
        self.assertEqual(len(sizes.nodes_scale([self.node([0, 0, 1, 1])], [], 2)), 1)


if __name__ == '__main__':
    unittest.main()
