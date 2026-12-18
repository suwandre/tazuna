"""pc_linux on a Linux machine (skipped elsewhere): python3 -m unittest bench/test_pc_linux.py"""
import os
import subprocess
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))


@unittest.skipUnless(sys.platform == 'linux', 'Linux only')
class LinuxTests(unittest.TestCase):
    def setUp(self):
        global L
        import pc_linux as L

    def test_clock_matches_process_time(self):
        L.check_clock()

    def test_tree_follows_children_and_counts_their_cpu(self):
        p = subprocess.Popen(['sh', '-c', 'sleep 2 & timeout 0.4 sh -c "while :; do :; done"; wait'])
        tree = L.Tree()
        try:
            time.sleep(.2)
            first = tree.sample(p.pid)
            self.assertGreaterEqual(first['processes'], 3)
            time.sleep(.4)
            later = tree.sample(p.pid)
            self.assertGreater(later['cpu_ms'], 250)  # the busy loop's CPU, kept after it exits
            self.assertGreater(later['rss_mib'], 0)
        finally:
            p.wait()
        self.assertEqual(tree.remaining(), 0)

    def test_both_ways_of_finding_children_agree(self):
        p = subprocess.Popen(['sh', '-c', 'sleep 1 & sleep 1 & wait'])
        try:
            time.sleep(.2)
            if L.CHILDREN_FILE:
                self.assertEqual(sorted(L.children(p.pid)), sorted(L.children(p.pid, L.parents())))
            self.assertEqual(len(L.children(p.pid, L.parents())), 2)
        finally:
            p.wait()

    def test_host_clock_and_pressure(self):
        import pc_preflight as pc
        ticks = L.host_clock()
        a = ticks()
        time.sleep(.3)
        busy = pc.busy_cores(a, ticks(), os.cpu_count())
        self.assertTrue(0 <= busy <= os.cpu_count())
        self.assertIn(L.pressure(), (1, 2, 4))
        self.assertIn(L.power_source(), ('AC Power', 'Battery Power'))

    def test_sandbox_prefix_is_three_words_and_a_no_op(self):
        import idle_footprint as idle
        self.assertEqual(len(idle.SANDBOX), 3)
        self.assertEqual(subprocess.run(idle.SANDBOX + ['true']).returncode, 0)


if __name__ == '__main__':
    unittest.main()
